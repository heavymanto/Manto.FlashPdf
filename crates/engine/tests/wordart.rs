// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-WORDART (R-49, `sonda550.py`): the text of a WordArt is drawn with the
//! outlines of its glyphs, fitted to the box and bent by the preset.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// An A4 page with margins of 1000 tw; "h" is a bar of ink 100..400 x
/// 0..700 on an advance of 500, 1000 units per em.
fn compose(body: &str, header: Option<&str>) -> Composed {
    compose_with(body, header, None)
}

fn compose_with(body: &str, header: Option<&str>, footer: Option<&str>) -> Composed {
    let dir = TempDir::new("wordart");
    let face = FaceSpec::probe().with_ink('h', 100, 400, 0, 700);
    dir.write("Probe.ttf", &ttf(&face));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_extra_body(body)
        .with_sectpr(concat!(
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
        ));
    if let Some(header) = header {
        spec = spec.with_header(header);
    }
    if let Some(footer) = footer {
        spec = spec.with_footer(footer);
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

/// A box of 2000 x 1000 tw, 400 tw from the column, 200 from the paragraph.
fn wordart(warp: &str, turn: i32, lines: &[&str]) -> String {
    let paragraphs: String = lines
        .iter()
        .map(|text| {
            format!(
                concat!(
                    r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:color w:val="336699"/>"#,
                    r#"<w:sz w:val="40"/></w:rPr><w:t>{}</w:t></w:r></w:p>"#
                ),
                text
            )
        })
        .collect();
    format!(
        concat!(
            r#"<w:p><w:r><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
            r#"<mc:Choice xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" Requires="wps">"#,
            r#"<w:drawing><wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
            r#"distT="0" distB="0" distL="0" distR="0" behindDoc="0">"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>254000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>127000</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="635000"/><wp:wrapNone/><wp:docPr id="1" name="T"/>"#,
            r#"<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
            r#"<a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp>"#,
            r#"<wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm rot="{}"/><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr>"#,
            r#"<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx>"#,
            r#"<wps:bodyPr wrap="none"><a:prstTxWarp prst="{}"><a:avLst/></a:prstTxWarp><a:spAutoFit/></wps:bodyPr></wps:wsp>"#,
            r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice></mc:AlternateContent></w:r></w:p>"#
        ),
        turn * 60_000,
        paragraphs,
        warp
    )
}

/// The page box of each outline: left, right, top, bottom.
fn outlines(composed: &Composed) -> Vec<[i32; 4]> {
    let shapes = &composed.document.pages[0].freeforms;
    let paths = shapes
        .iter()
        .flat_map(|shape| shape.subpaths.iter().map(move |path| (shape, path)));
    paths
        .map(|(shape, path)| {
            let xs = || path.iter().map(|(x, _)| x.get() + shape.x_tw.get());
            let ys = || path.iter().map(|(_, y)| y.get() + shape.y_tw.get());
            [
                xs().min().unwrap(),
                xs().max().unwrap(),
                ys().min().unwrap(),
                ys().max().unwrap(),
            ]
        })
        .collect()
}

fn text_of(composed: &Composed) -> usize {
    let page = &composed.document.pages[0];
    page.textboxes
        .iter()
        .flat_map(|shape| &shape.lines)
        .flat_map(|line| &line.runs)
        .map(|run| run.glyphs.len())
        .sum()
}

#[test]
fn the_plain_warp_fills_the_box_with_the_ink() {
    let composed = compose(&wordart("textPlain", 0, &["hh"]), None);
    let found = outlines(&composed);
    assert_eq!(found.len(), 2, "{found:?}");
    // 800 units of ink over 2000 tw: bars of 750 at both ends.
    assert_eq!(found[1][1] - found[0][0], 2000);
    assert_eq!(found[0][1] - found[0][0], 750);
    assert_eq!(found[0][3] - found[0][2], 1000);
    assert_eq!(text_of(&composed), 0);
    let fill = composed.document.pages[0].freeforms[0]
        .fill
        .expect("the ink");
    assert_eq!((fill.r * 255.0).round() as i32, 0x33);
}

#[test]
fn the_lines_of_a_warp_stand_one_em_apart() {
    let composed = compose(&wordart("textPlain", 0, &["hh", "h"]), None);
    let found = outlines(&composed);
    assert_eq!(found.len(), 3, "{found:?}");
    // 700 and 1000 + 700 units: the first line takes 7/17 of the box.
    assert_eq!(found[0][3] - found[0][2], 412);
    assert_eq!(found[2][3] - found[0][2], 1000);
    // The short line is centred.
    assert_eq!(found[2][0] - found[0][0], found[1][1] - found[2][1]);
}

#[test]
fn the_box_turns_its_outlines() {
    let upright = outlines(&compose(&wordart("textPlain", 0, &["h"]), None))[0];
    let turned = outlines(&compose(&wordart("textPlain", 90, &["h"]), None))[0];
    assert_eq!(turned[1] - turned[0], 1000);
    assert_eq!(turned[3] - turned[2], 2000);
    assert_eq!(turned[0] + turned[1], upright[0] + upright[1]);
    assert_eq!(turned[2] + turned[3], upright[2] + upright[3]);
}

#[test]
fn the_presets_bend_the_outlines() {
    let of = |warp| outlines(&compose(&wordart(warp, 0, &["hhhhh"]), None));
    // Inflate: the middle is the tallest.
    let inflate = of("textInflate");
    assert!(inflate[0][3] - inflate[0][2] < inflate[2][3] - inflate[2][2]);
    // Wave: the left half stands above the right one.
    let wave = of("textWave1");
    assert!(wave[1][2] < wave[3][2] && wave[1][3] < wave[3][3]);
    // Arch: the ends hang below the middle and keep the size of the text.
    let arch = of("textArchUp");
    assert!(arch[2][2] < arch[0][2] && arch[2][2] < arch[4][2]);
    assert!((arch[2][3] - arch[2][2] - 280).abs() <= 8, "{arch:?}");
}

#[test]
fn an_unknown_preset_keeps_its_text_and_says_so() {
    let composed = compose(&wordart("textCircle", 0, &["hh"]), None);
    assert!(outlines(&composed).is_empty());
    assert_eq!(text_of(&composed), 2);
    let reasons = format!("{:?}", composed.decision);
    assert!(reasons.contains("prstTxWarp"), "{reasons}");
}

/// A header with a watermark of 200 x 50 pt, climbing between the margins.
fn watermark(vertical: &str) -> String {
    format!(
        concat!(
            r#"<w:hdr xmlns:w="{}" xmlns:v="urn:schemas-microsoft-com:vml" "#,
            r#"xmlns:o="urn:schemas-microsoft-com:office:office"><w:p><w:r><w:pict>"#,
            r##"<v:shape id="W" type="#_x0000_t136" style="position:absolute;margin-left:0;margin-top:0;"##,
            r#"width:200pt;height:50pt;rotation:315;z-index:-251657216;mso-position-horizontal:center;"#,
            r#"mso-position-horizontal-relative:margin;mso-position-vertical:{};"#,
            r##"mso-position-vertical-relative:margin" fillcolor="silver" stroked="f"><v:fill opacity=".5"/>"##,
            r#"<v:textpath style="font-family:&quot;Probe&quot;;font-size:1pt" string="hhh"/></v:shape>"#,
            r#"</w:pict></w:r></w:p></w:hdr>"#
        ),
        support::W_NS,
        vertical
    )
}

#[test]
fn the_watermark_of_a_header_stands_in_the_middle_of_the_margins() {
    let header = watermark("center");
    let composed = compose("<w:p><w:r><w:t>word</w:t></w:r></w:p>", Some(&header));
    let found = outlines(&composed);
    assert_eq!(found.len(), 3, "{found:?}");
    let shape = &composed.document.pages[0].freeforms[0];
    assert!(shape.behind_text && shape.stroke.is_none());
    // Silver at one half over the paper.
    let fill = shape.fill.expect("the ink");
    assert_eq!((fill.r * 255.0).round() as i32, 224);
    let middle = &found[1];
    let page = &composed.document.pages[0];
    let (width, height) = (page.width_tw.get(), page.height_tw.get());
    assert!(
        (middle[0] + middle[1] - width).abs() <= 2,
        "{middle:?} {width}"
    );
    assert!(
        (middle[2] + middle[3] - height).abs() <= 2,
        "{middle:?} {height}"
    );
    // The text climbs.
    assert!(found[0][2] > found[2][2]);
}

/// A VML text path of 200 x 50 pt in the body, "hhh" in the Probe face.
fn text_path(trim: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:pict xmlns:v="urn:schemas-microsoft-com:vml">"#,
            r##"<v:shape id="W" type="#_x0000_t136" style="position:absolute;margin-left:0;margin-top:0;"##,
            r#"width:200pt;height:50pt;z-index:1" fillcolor="silver" stroked="f">"#,
            r#"<v:textpath style="font-family:&quot;Probe&quot;" {} string="hhh"/></v:shape>"#,
            r#"</w:pict></w:r></w:p>"#
        ),
        trim
    )
}

#[test]
fn a_text_path_takes_its_height_from_the_line_unless_it_trims() {
    let height = |trim| {
        let found = outlines(&compose(&text_path(trim), None));
        assert_eq!(found[2][1] - found[0][0], 4000);
        found[0][3] - found[0][2]
    };
    assert_eq!(height(r#"trim="t""#), 1000);
    // A line of 1 em over an advance of 1.5 em.
    assert_eq!(height(""), 2667);
}

#[test]
fn the_space_before_the_host_stays_below_the_anchor() {
    let top = |before: i32| {
        let host = wordart("textPlain", 0, &["h"]).replacen(
            "<w:p>",
            &format!(r#"<w:p><w:pPr><w:spacing w:before="{before}"/></w:pPr>"#),
            1,
        );
        let body = "<w:p><w:r><w:t>word</w:t></w:r></w:p>".to_string() + &host;
        outlines(&compose(&body, None))[0][2]
    };
    assert_eq!(top(720), top(0));
}

#[test]
fn a_shape_laid_out_of_its_cell_keeps_its_offset() {
    let left = |layout: &str| {
        let host = wordart("textPlain", 0, &["h"])
            .replace(
                "behindDoc",
                &format!(r#"layoutInCell="{layout}" behindDoc"#),
            )
            .replace(r#"relativeFrom="column""#, r#"relativeFrom="margin""#);
        let table = format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="1500" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="1500"/></w:tblGrid>"#,
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="1500" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl><w:p/>"#
            ),
            host
        );
        outlines(&compose(&table, None))[0][0]
    };
    // Inside, the box of 2000 tw goes back to the room of the cell.
    assert!(left("0") > left("1"), "{} {}", left("0"), left("1"));
}

#[test]
fn a_tall_footer_lifts_the_watermark_with_the_text() {
    let line = "<w:p><w:r><w:t>word</w:t></w:r></w:p>";
    let footer = format!(
        r#"<w:ftr xmlns:w="{}">{}</w:ftr>"#,
        support::W_NS,
        line.repeat(12)
    );
    let bottom = |vertical, footer| {
        let composed = compose_with(line, Some(&watermark(vertical)), footer);
        outlines(&composed)[0][3]
    };
    let lift = |vertical| bottom(vertical, None) - bottom(vertical, Some(footer.as_str()));
    assert_eq!(lift("top"), 0);
    assert!(lift("bottom") > 1000, "{}", lift("bottom"));
    assert!((lift("bottom") - 2 * lift("center")).abs() <= 1);
}

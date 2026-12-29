// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program.
// <https://www.gnu.org/licenses/>.

//! L1 tests of the image-line metrics law (G3, law L-IMGLINE,
//! `TMP\g3\diag-geom\verbale.md` legge 3; black-box probes
//! `TMP\g3\renderlaws\` - no LibreOffice source read). The probe
//! numbers (imgline_probe.txt + the line-rule sweep):
//!
//! - the image line OWNS the box: the image height is pure ascent,
//!   the descent is ZERO under single and atLeast spacing - the
//!   paragraph mark, its `w:pPr/w:rPr` size and the trailing
//!   space-only runs never contribute (LO 168.75 unchanged across
//!   the p1/p2/p3 probes; we were +2.20/+14.85/+4.80);
//! - an AUTO multiple N > 240 leaves its excess BELOW the image:
//!   `(N/240 - 1) x single(mark)` twips (the sweep: TNR 10 pt at
//!   276/360/480 gains 34/115/231 tw against 0.15/0.5/1.0 x 230;
//!   the mkt-06 corpus golden: 39 tw = 0.15 x Cambria 11 pt single
//!   258 - the old "pilcrow descent" reading was a misattribution);
//! - the text that follows an image in the SAME paragraph joins the
//!   image's line: its baseline sits at `top + max(image, text
//!   ascent)` and its pen starts at the image's right edge (probe
//!   p4: LO text at the image bottom 148.50 and x 187.60 = the
//!   image's right edge; we were +12.45 with the text on its own
//!   line).
//!
//! Probe-face numbers (frozen by the T17/T19 fixtures): A = 176,
//! D = 44, single = 220 at 11 pt; A = 352, D = 88, single = 440 at
//! 22 pt; docDefaults `after = 200` and NO line rule (single), so
//! the body line anchors at 896 and the image line at
//! 896 + 44 + 1500 + 0 + 200 = 2640.

mod support;

use engine::{Composed, Engine, EngineOptions};
use mantoconvert_units::Twips;
use pdf_out::RenderImage;

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The corpus styles of the T19 fixtures minus the line rule: the
/// docDefaults carry `after = 200` only, so the paragraphs run at
/// single spacing (the law's zero-descent branch).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="200"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One inline drawing referencing `embed` (the campaign shape; the
/// extent is the campaign figure: 1905000 x 952500 EMU = 3000 x
/// 1500 twips, all wrap distances zero).
fn inline_drawing(embed: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Immagine 1"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="immagine.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{}"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r>"#,
        ),
        embed,
    )
}

/// The image paragraph with a configurable `w:pPr` (the law's
/// variants: the mark's rPr, the line rule) and optional trailing
/// runs after the drawing.
fn image_paragraph(ppr: &str, trailing: &str) -> String {
    format!(
        concat!(r#"<w:p><w:pPr>{}</w:pPr>{}{}"#, r#"</w:p>"#,),
        ppr,
        inline_drawing("rIdMedia1"),
        trailing,
    )
}

/// One plain run of Probe text at 11 pt.
fn text_run(text: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>{}</w:t></w:r>"#,
        ),
        text,
    )
}

/// The TARGET paragraph the boundary reads (11 pt, after 200).
fn target_paragraph(text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:after="200"/></w:pPr>{}</w:p>"#,
        text_run(text),
    )
}

/// One decimal list hanging by 720 twips.
fn numbering() -> String {
    format!(
        concat!(
            r#"<w:numbering xmlns:w="{}"><w:abstractNum w:abstractNumId="1">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

fn fixture(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let media = flat_png(6, 3, 2, 0x7B);
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(body)
                .with_styles(&styles())
                .with_numbering(&numbering())
                .with_media("word/media/image1.png", media),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The baselines of every line of page `index`.
fn baselines(composed: &Composed, index: usize) -> Vec<i32> {
    composed.document.pages[index]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn the_image_line_owns_the_box_mark_and_spaces_are_inert() {
    // The pin negativo of the probe (p1/p2/p3): the next paragraph's
    // baseline is 2640 + 0 + 176 + 0 + 200 = 3016 in ALL three
    // shapes - varying the mark's size (22 pt: A 352 < the 1500 tw
    // image) and trailing a space-only run moves NOTHING. The image
    // line contributes no descent under single spacing.
    let plain = image_paragraph(r#"<w:spacing w:after="200"/>"#, "");
    let mark44 = image_paragraph(
        concat!(
            r#"<w:spacing w:after="200"/>"#,
            r#"<w:rPr><w:sz w:val="44"/><w:szCs w:val="44"/></w:rPr>"#,
        ),
        "",
    );
    let spaces = image_paragraph(
        r#"<w:spacing w:after="200"/>"#,
        concat!(
            r#"<w:r><w:rPr><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve"> </w:t></w:r>"#,
        ),
    );
    for (name, image_p) in [
        ("plain", plain),
        ("mark sz44", mark44),
        ("trailing spaces", spaces),
    ] {
        let dir = TempDir::new("imgline-inert");
        let composed = fixture(
            &dir,
            &format!("{}{}", image_p, target_paragraph("TARGETONE")),
        );
        assert_eq!(
            baselines(&composed, 0),
            vec![896, 2640, 3016],
            "the image line owns the box: {name}"
        );
    }
}

#[test]
fn an_auto_multiple_leaves_its_excess_below_the_image() {
    // The sweep law: `w:line N auto` on the image paragraph adds
    // `(N/240 - 1) x single(style)` BELOW the image baseline - 33 tw
    // at 276 (0.15 x 220), 110 tw at 360. A 22 pt mark changes
    // nothing: the single is the paragraph STYLE's (R-43, probe 123;
    // the 66 tw pinned here before were never measured). The image itself never moves (its top
    // stays at the paragraph's content top in every probe).
    let cases = [
        (
            "auto 276",
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            3049,
        ),
        (
            "auto 360",
            r#"<w:spacing w:after="200" w:line="360" w:lineRule="auto"/>"#,
            3126,
        ),
        (
            "auto 276, mark 22 pt",
            concat!(
                r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
                r#"<w:rPr><w:sz w:val="44"/><w:szCs w:val="44"/></w:rPr>"#,
            ),
            3049,
        ),
    ];
    for (name, ppr, expected) in cases {
        let dir = TempDir::new("imgline-auto");
        let composed = fixture(
            &dir,
            &format!(
                "{}{}",
                image_paragraph(ppr, ""),
                target_paragraph("TARGETTWO")
            ),
        );
        assert_eq!(
            baselines(&composed, 0),
            vec![896, 2640, expected],
            "the auto excess lands below the image: {name}"
        );
        // The image itself never moves: its extent is the declared
        // 3000 x 1500 tw box in every variant (the ink position
        // rides the line baseline, y_tw unused for inline images).
        let image = &composed.document.pages[0].lines[1].images[0];
        assert_eq!(
            (image.width_tw.get(), image.height_tw.get()),
            (3000, 1500),
            "the image ink is fixed: {name}"
        );
    }
}

#[test]
fn text_after_an_image_joins_its_line() {
    // The probe p4 law: the text that follows an image in the SAME
    // paragraph rides the image's line - its baseline is the image
    // line's (2640: max(image 1500, text ascent 176)), its pen
    // starts at the image's right edge (720 + 3000 = 3720), and the
    // paragraph below reads the merged line's descent (the text's
    // 44): 2640 + 44 + 176 + 0 + 200 = 3060. Two lines for the
    // image paragraph, not three.
    let dir = TempDir::new("imgline-graft");
    let grafted = image_paragraph(r#"<w:spacing w:after="200"/>"#, &text_run("Grafted"));
    let composed = fixture(&dir, &format!("{}{}", grafted, target_paragraph("After")));
    assert_eq!(
        baselines(&composed, 0),
        vec![896, 2640, 3060],
        "the grafted text shares the image line's baseline"
    );
    let merged = &composed.document.pages[0].lines[1];
    assert_eq!(merged.images.len(), 1, "the image stays on the line");
    assert_eq!(
        merged.images,
        vec![RenderImage {
            image: 0,
            x_tw: Twips::new(720),
            y_tw: Twips::new(0),
            width_tw: Twips::new(3000),
            height_tw: Twips::new(1500),
            floating: false,
            behind_doc: false,
            crop: None,
        }],
        "the left-aligned figure at the box left"
    );
    assert!(
        !merged.runs.is_empty(),
        "the text merged onto the image line"
    );
    assert!(
        merged.runs.iter().any(|run| run.x_tw.get() == 3720),
        "the text pen starts at the image's right edge (720 + 3000), got {:?}",
        merged
            .runs
            .iter()
            .map(|run| run.x_tw.get())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        composed.document.images.len(),
        1,
        "the PNG bytes intern as one XObject"
    );
}

#[test]
fn the_label_of_a_list_stands_on_the_image_line() {
    // L-IMGLABEL (R-30, probe 491): the label counts as text beside the
    // image: 2640 + 44 + 200 + 176 = 3060, alone or before more text. Its
    // pen is 2 twips inside the hanging edge, but not on an anchored line.
    let ppr = concat!(
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#,
        r#"<w:spacing w:after="200"/>"#
    );
    for (trailing, pens) in [("", vec![722]), ("Grafted", vec![720, 4440])] {
        let dir = TempDir::new("imgline-label");
        let text = if trailing.is_empty() {
            String::new()
        } else {
            text_run(trailing)
        };
        let body = image_paragraph(ppr, &text) + &target_paragraph("After");
        let composed = fixture(&dir, &body);
        assert_eq!(baselines(&composed, 0), vec![896, 2640, 3060], "{trailing}");
        let line = &composed.document.pages[0].lines[1];
        assert_eq!(line.images[0].x_tw.get(), 1440);
        let mut found: Vec<i32> = line.runs.iter().map(|run| run.x_tw.get()).collect();
        found.sort_unstable();
        assert_eq!(found, pens, "{trailing}");
    }
}

/// The image paragraph with the drawing `height_tw` twips high.
fn short_image(height_tw: i32, ppr: &str, trailing: &str) -> String {
    image_paragraph(ppr, trailing).replace(
        r#"cy="952500""#,
        &format!(r#"cy="{}""#, i64::from(height_tw) * 635),
    )
}

#[test]
fn a_short_image_stays_on_top_of_a_line_as_tall_as_the_style() {
    // L-IMGSTRUT (R-43, probes 122 and 123). The content top is
    // 896 + 44 + 200 = 1140: the 100 tw image ends at 1240 and the
    // line is 220 tall, the single of the style - the 22 pt mark is
    // inert. The next baseline is 1140 + 220 + 200 + 176 = 1736.
    for ppr in [
        r#"<w:spacing w:after="200"/>"#,
        r#"<w:spacing w:after="200"/><w:rPr><w:sz w:val="44"/><w:szCs w:val="44"/></w:rPr>"#,
    ] {
        let dir = TempDir::new("imgline-strut");
        let body = short_image(100, ppr, "") + &target_paragraph("TARGETSIX");
        assert_eq!(baselines(&fixture(&dir, &body), 0), vec![896, 1240, 1736]);
    }
    // Text on the same line gives the height back to the text.
    let dir = TempDir::new("imgline-strut-text");
    let body = short_image(100, r#"<w:spacing w:after="200"/>"#, &text_run("x"))
        + &target_paragraph("TARGETSEVEN");
    assert_eq!(baselines(&fixture(&dir, &body), 0), vec![896, 1316, 1736]);
}

#[test]
fn a_tight_line_rule_shrinks_the_image_line_by_its_ratio() {
    // R-43 (probe 124): under `auto` below 240 the box is the ratio of
    // the image height, never zero. Half of 1500 is 750, and the next
    // baseline is 1140 + 750 + 200 + 176 = 2266.
    let dir = TempDir::new("imgline-tight");
    let body = image_paragraph(
        r#"<w:spacing w:after="200" w:line="120" w:lineRule="auto"/>"#,
        "",
    ) + &target_paragraph("TARGETEIGHT");
    assert_eq!(baselines(&fixture(&dir, &body), 0).last(), Some(&2266));
}

/// The steps between the lines of one paragraph: `parts` split by breaks.
fn steps(tag: &str, line: i32, rule: &str, parts: &[String]) -> Vec<i32> {
    let dir = TempDir::new(tag);
    let ppr = format!(r#"<w:spacing w:after="0" w:line="{line}" w:lineRule="{rule}"/>"#);
    let body = format!(
        "<w:p><w:pPr>{ppr}</w:pPr>{}</w:p><w:p><w:pPr>{ppr}</w:pPr>{}</w:p>",
        parts.join("<w:r><w:br/></w:r>"),
        text_run("END")
    );
    let got = baselines(&fixture(&dir, &body), 0);
    got[1..].windows(2).map(|pair| pair[1] - pair[0]).collect()
}

/// L-IMGNEXT (R-43): text under an image of its own paragraph has the
/// multiple's extra once, not below the image as well (`sonda425`,
/// `sonda427`: 40 of 70 and 32 of 56 cases before).
#[test]
fn a_multiple_counts_once_between_an_image_and_its_text() {
    let parts = [
        inline_drawing("rIdMedia1"),
        text_run("ONE"),
        text_run("TWO"),
    ];
    // Ascent 176 + the extra 220 of the double line; then 440 a line.
    assert_eq!(
        steps("imgnext-double", 480, "auto", &parts),
        [396, 440, 440]
    );
}

/// L-IMGNEXT: a line with an image and text ends at the descent of the
/// text, also as the last of its paragraph (`sonda428`).
#[test]
fn a_multiple_adds_nothing_below_text_beside_an_image() {
    let parts = [
        inline_drawing("rIdMedia1") + &text_run("ONE"),
        text_run("TWO"),
    ];
    // Descent 44 + ascent 176 + extra 220.
    assert_eq!(steps("imgnext-beside", 480, "auto", &parts), [440, 440]);
}

/// L-IMGNEXT: an image taller than the least height needs no more room
/// (`sonda428`: 20 pt too much between two images).
#[test]
fn an_image_counts_against_the_least_height() {
    let parts = [
        inline_drawing("rIdMedia1"),
        inline_drawing("rIdMedia1"),
        inline_drawing("rIdMedia1") + &text_run("ONE"),
    ];
    // The next paragraph sits at 44 + 176 + (400 - 220).
    assert_eq!(
        steps("imgnext-least", 400, "atLeast", &parts),
        [1500, 1500, 400]
    );
}

/// L-IMGNEXT: below the single a line with an image and text is as tall as
/// the ratio of its box, not of the text alone (`sonda425`: up to 74 pt
/// lost); after the first line only the font's line shrinks.
#[test]
fn a_tight_rule_reads_the_image_beside_text() {
    let mixed = inline_drawing("rIdMedia1") + &text_run("ONE");
    let first = steps(
        "imgnext-tight",
        120,
        "auto",
        &[mixed.clone(), text_run("TWO")],
    );
    // Boxes of (1500 + 44) / 2 = 772 and 110: 0.2 x 772 + 0.8 x 110.
    assert_eq!(first[0], 242);
    let after = steps("imgnext-tight2", 120, "auto", &[text_run("TWO"), mixed]);
    // The box is 1544 - 110 = 1434: 0.2 x 110 + 0.8 x 1434.
    assert_eq!(after[0], 1169);
}

#[test]
fn the_side_distances_take_no_room_beside_the_text() {
    // L-IMGDIST (R-30, probe 529): declared distances move neither the
    // image nor the text beside it, in the body and in a cell.
    let far = r#"distL="114300" distR="228600""#;
    for (jc, cell) in [("left", false), ("center", false), ("center", true)] {
        let ppr = format!(r#"<w:spacing w:after="200"/><w:jc w:val="{jc}"/>"#);
        let near = image_paragraph(&ppr, &text_run("Grafted"));
        let seats = |paragraph: &str| {
            let dir = TempDir::new("imgline-distances");
            let body = if cell {
                format!(
                    concat!(
                        r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/></w:tblPr>"#,
                        r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid><w:tr><w:tc>"#,
                        r#"<w:tcPr><w:tcW w:w="9000" w:type="dxa"/></w:tcPr>{}"#,
                        r#"</w:tc></w:tr></w:tbl><w:p/>"#
                    ),
                    paragraph
                )
            } else {
                paragraph.to_string()
            };
            let composed = fixture(&dir, &body);
            let line = &composed.document.pages[0].lines[1];
            (line.images[0].x_tw.get(), line.runs[0].x_tw.get())
        };
        let declared = near.replace(r#"distL="0" distR="0""#, far);
        assert_ne!(declared, near);
        assert_eq!(seats(&declared), seats(&near), "{jc}, in a cell: {cell}");
    }
}

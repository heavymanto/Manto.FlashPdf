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
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Law L-BOXALIGN (R-29): where an aligned text box stands on the page and
//! how far its text keeps from the aligned edge (`sonda509.py`,
//! `sonda519.py`, `sonda521.py`).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const PAGE: (i32, i32) = (11906, 16838);
const MARGIN: i32 = 1418;
const SIZE: (i32, i32) = (2000, 1000);
/// The room between the aligned edge and the text.
const GAP: i32 = 114;

struct Shape {
    part: &'static str,
    across: (&'static str, &'static str),
    down: (&'static str, &'static str),
    fits: bool,
}

/// The box on the page and the baseline of its text in the box.
fn place(shape: &Shape) -> (i32, i32, i32, i32) {
    let axis = |name: &str, (from, value): (&str, &str)| {
        let seat = match value.parse::<i32>() {
            Ok(offset) => format!("<wp:posOffset>{}</wp:posOffset>", offset * 635),
            Err(_) => format!("<wp:align>{value}</wp:align>"),
        };
        format!(r#"<wp:position{name} relativeFrom="{from}">{seat}</wp:position{name}>"#)
    };
    let text = r#"<w:txbxContent><w:p><w:r><w:t>mark</w:t></w:r></w:p></w:txbxContent>"#;
    // The twin repeats the offsets of the shape, never its alignments.
    let twin = if shape.down.1.parse::<i32>().is_ok() {
        "<mc:Fallback/>".to_owned()
    } else {
        format!(
            concat!(
                r#"<mc:Fallback><w:pict><v:shape style="position:absolute;"#,
                r#"margin-left:0;margin-top:0;width:100pt;height:50pt;"#,
                r#"mso-position-horizontal-relative:page;mso-position-vertical-relative:page">"#,
                r#"<v:textbox inset="0,0,0,0">{}</v:textbox></v:shape></w:pict></mc:Fallback>"#
            ),
            text
        )
    };
    let run = format!(
        concat!(
            r#"<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor"#,
            r#" distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1""#,
            r#" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>{}{}<wp:extent cx="{}" cy="{}"/><wp:wrapNone/>"#,
            r#"<wp:docPr id="1" name="b"/><a:graphic><a:graphicData"#,
            r#" uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp>"#,
            r#"<wps:cNvSpPr txBox="1"/><wps:spPr><a:prstGeom prst="rect"/></wps:spPr>"#,
            r#"<wps:txbx>{}</wps:txbx><wps:bodyPr lIns="0" tIns="0" rIns="0" bIns="0">{}"#,
            r#"</wps:bodyPr></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing>"#,
            r#"</mc:Choice>{}</mc:AlternateContent></w:r>"#
        ),
        axis("H", shape.across),
        axis("V", shape.down),
        SIZE.0 * 635,
        SIZE.1 * 635,
        text,
        if shape.fits { "<a:spAutoFit/>" } else { "" },
        twin
    );
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr>"#,
            r#"</w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let body = "<w:p><w:r><w:t>body</w:t></w:r></w:p>";
    let host = format!("<w:p>{run}<w:r><w:t>host</w:t></w:r></w:p>");
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles);
    let mut reference = "";
    if shape.part == "body" {
        spec = spec.with_extra_body(&host);
    } else {
        let xml = format!(
            concat!(
                r#"<w:ftr xmlns:w="{}" xmlns:v="urn:schemas-microsoft-com:vml""#,
                r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
                r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
                r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
                r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
                r#"{}</w:ftr>"#
            ),
            support::W_NS,
            host
        );
        spec = spec.with_extra_body(body).with_footer(&xml);
        reference = r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#;
    }
    let spec = spec.with_sectpr(&format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{m}" w:right="{m}""#,
            r#" w:bottom="{m}" w:left="{m}" w:header="709" w:footer="709"/></w:sectPr>"#
        ),
        reference,
        PAGE.0,
        PAGE.1,
        m = MARGIN
    ));
    let dir = TempDir::new("box-align");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let shape = &composed.document.pages[0].textboxes[0];
    let line = &shape.lines[0];
    (
        shape.x_tw.get(),
        shape.y_tw.get(),
        shape.height_tw.get(),
        line.baseline_tw.get(),
    )
}

const PARTS: [&str; 2] = ["body", "footer"];

#[test]
fn an_aligned_box_stands_in_the_page_or_in_its_margins() {
    for part in PARTS {
        let seat = |across, down| {
            let (x, y, ..) = place(&Shape {
                part,
                across,
                down,
                fits: false,
            });
            (x, y)
        };
        let (right, bottom) = (PAGE.0 - SIZE.0, PAGE.1 - SIZE.1);
        assert_eq!(seat(("page", "left"), ("page", "top")), (0, 0), "{part}");
        let centre = seat(("page", "center"), ("page", "center"));
        assert_eq!(centre, (right / 2, bottom / 2), "{part}");
        assert_eq!(
            seat(("page", "right"), ("page", "bottom")),
            (right, bottom),
            "{part}"
        );
        let corner = seat(("margin", "right"), ("margin", "bottom"));
        assert_eq!(corner, (right - MARGIN, bottom - MARGIN), "{part}");
        let centre = seat(("margin", "center"), ("margin", "center"));
        assert_eq!(centre, (right / 2, bottom / 2), "{part}");
        assert_eq!(
            seat(("page", "0"), ("margin", "300")),
            (0, MARGIN + 300),
            "{part}"
        );
    }
}

#[test]
fn the_text_keeps_clear_of_the_aligned_edge() {
    for (part, fits, gap) in [
        ("footer", false, GAP),
        ("footer", true, GAP),
        ("body", true, GAP),
        ("body", false, 0),
    ] {
        let inner = |value| {
            let (_, y, height, text) = place(&Shape {
                part,
                across: ("page", "left"),
                down: ("page", value),
                fits,
            });
            assert_eq!(height < SIZE.1, fits, "{part}: the box shrinks to its text");
            if value == "bottom" {
                assert_eq!(y + height, PAGE.1, "{part}");
            }
            text
        };
        let plain = inner("500");
        assert_eq!(inner("center"), plain, "{part}");
        assert_eq!(inner("top"), plain + gap, "{part} {fits}");
        assert_eq!(inner("bottom"), plain - gap, "{part} {fits}");
    }
}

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

//! L-TALLMARGIN (R-29): a shape seated on the margins follows the text
//! area that a tall header or footer leaves. LibreOffice probe
//! `TMP\\confronto\\sonde\\sonda604.py`.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const OFFSET: &str = "<wp:posOffset>1905000</wp:posOffset>";

/// The top of the box and the first baseline of the body, under a header
/// and over a footer of the given lines.
fn tops(vertical: &str, wrap: &str, in_cell: bool, header: usize, footer: usize) -> (i32, i32) {
    let run = format!(
        concat!(
            r#"<w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing><wp:anchor"#,
            r#" distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1""#,
            r#" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/><wp:positionH relativeFrom="margin">"#,
            r#"<wp:posOffset>0</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="margin">{}</wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="635000"/>{}"#,
            r#"<wp:docPr id="1" name="b"/><a:graphic><a:graphicData"#,
            r#" uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp>"#,
            r#"<wps:cNvSpPr txBox="1"/><wps:spPr><a:prstGeom prst="rect"/></wps:spPr>"#,
            r#"<wps:txbx><w:txbxContent><w:p><w:r><w:t>mark</w:t></w:r></w:p></w:txbxContent>"#,
            r#"</wps:txbx><wps:bodyPr lIns="0" tIns="0" rIns="0" bIns="0"/></wps:wsp>"#,
            r#"</a:graphicData></a:graphic></wp:anchor></w:drawing>"#,
            r#"</mc:Choice></mc:AlternateContent></w:r>"#
        ),
        vertical, wrap
    );
    let host = format!("<w:p>{run}<w:r><w:t>host</w:t></w:r></w:p>");
    let body = "<w:p><w:r><w:t>body</w:t></w:r></w:p>";
    let host = match in_cell {
        true => format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/></w:tblPr><w:tblGrid>"#,
                r#"<w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
                r#"<w:tcW w:w="6000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>{}"#
            ),
            host, body
        ),
        false => host,
    };
    let part = |tag: &str, count: usize| {
        let lines = "<w:p><w:r><w:t>part</w:t></w:r></w:p>".repeat(count);
        format!(r#"<w:{tag} xmlns:w="{}">{lines}</w:{tag}>"#, support::W_NS)
    };
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr>"#,
            r#"</w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_extra_body(&format!("{body}{host}"))
        .with_header(&part("hdr", header))
        .with_footer(&part("ftr", footer))
        .with_sectpr(concat!(
            r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>"#,
            r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#,
            r#"<w:pgSz w:w="12000" w:h="16000"/><w:pgMar w:top="1400" w:right="1600""#,
            r#" w:bottom="1200" w:left="1000" w:header="600" w:footer="600"/></w:sectPr>"#
        ));
    let dir = TempDir::new("tall-margin");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    let mut lines: Vec<i32> = page
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    lines.sort_unstable();
    // The lines of the header stand first.
    (page.textboxes[0].y_tw.get(), lines[header])
}

/// How far a tall header moves the body.
fn pushed() -> i32 {
    let none = "<wp:wrapNone/>";
    tops(OFFSET, none, false, 8, 1).1 - tops(OFFSET, none, false, 1, 1).1
}

#[test]
fn a_tall_header_moves_the_box_with_the_text() {
    let moved = pushed();
    assert!(moved > 300, "the header is tall: {moved}");
    for in_cell in [false, true] {
        let top = |header| tops(OFFSET, "<wp:wrapNone/>", in_cell, header, 1).0;
        assert_eq!(top(1), 1400 + 3000, "cell {in_cell}");
        assert_eq!(top(8) - top(1), moved, "cell {in_cell}");
    }
}

#[test]
fn an_aligned_box_stands_between_the_margins_that_are_left() {
    let moved = pushed();
    let top = |keyword: &str, header, footer| {
        let seat = format!("<wp:align>{keyword}</wp:align>");
        tops(&seat, "<wp:wrapNone/>", false, header, footer).0
    };
    assert_eq!(top("top", 8, 1) - top("top", 1, 1), moved);
    assert!((2 * (top("center", 8, 1) - top("center", 1, 1)) - moved).abs() <= 1);
    assert_eq!(top("bottom", 8, 1), top("bottom", 1, 1));

    let raised = top("bottom", 1, 1) - top("bottom", 1, 8);
    assert!(raised > 300, "the footer is tall: {raised}");
    assert!((2 * (top("center", 1, 1) - top("center", 1, 8)) - raised).abs() <= 1);
    assert_eq!(top("top", 1, 8), top("top", 1, 1));
}

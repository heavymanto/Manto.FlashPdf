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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-BOXTABLE (R-29): a table between two paragraphs of a text box keeps the
//! space after the first and the space before the second, and its borders and
//! fills are drawn. LibreOffice probe `sonda662.py`.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn paragraph(text: &str, before: i32, after: i32, line: i32) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="{}" w:after="{}" w:line="{}" w:lineRule="auto"/>"#,
            r#"</w:pPr><w:r><w:t>{}</w:t></w:r></w:p>"#
        ),
        before, after, line, text
    )
}

/// One cell 3000 twips wide with borders of 1 pt.
fn table(shade: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="3000" w:type="dxa"/><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="8" w:color="FF0000"/>"#,
            r#"<w:left w:val="single" w:sz="8" w:color="FF0000"/>"#,
            r#"<w:bottom w:val="single" w:sz="8" w:color="FF0000"/>"#,
            r#"<w:right w:val="single" w:sz="8" w:color="FF0000"/></w:tblBorders></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="3000" w:type="dxa"/>{}</w:tcPr>{}</w:tc></w:tr></w:tbl>"#
        ),
        shade,
        paragraph("cella", 0, 0, 240)
    )
}

/// The page and the reasons of a box at (1000, 500) twips of its margins,
/// with insets of 100 twips at the left and 60 at the top.
fn page(content: &str, fill: &str) -> (pdf_out::RenderPage, FallbackDecision) {
    let body = format!(
        concat!(
            r#"<w:p><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="page"><wp:posOffset>635000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="page"><wp:posOffset>317500</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="3810000" cy="2540000"/><wp:wrapNone/><wp:docPr id="2" name="B"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/"#,
            r#"wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:spPr><a:xfrm>"#,
            r#"<a:off x="0" y="0"/><a:ext cx="3810000" cy="2540000"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{}</wps:spPr>"#,
            r#"<wps:txbx><w:txbxContent>{}</w:txbxContent></wps:txbx>"#,
            r#"<wps:bodyPr lIns="63500" tIns="38100" rIns="0" bIns="0"/>"#,
            r#"</wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice>"#,
            r#"</mc:AlternateContent></w:r></w:p>"#
        ),
        fill, content
    );
    let dir = TempDir::new("box-table");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: body,
            styles_xml: Some(styles()),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    pdf_out::render(&composed.document).expect("the box renders");
    (composed.document.pages[0].clone(), composed.decision)
}

fn baselines(content: &str) -> Vec<i32> {
    let lines = &page(content, "").0.textboxes[0].lines;
    lines.iter().map(|line| line.baseline_tw.get()).collect()
}

#[test]
fn a_table_keeps_the_spaces_around_it() {
    let stack = |after, before, line| {
        baselines(&format!(
            "{}{}{}",
            paragraph("su", 0, after, line),
            table(""),
            paragraph("giu", before, 0, 240)
        ))
    };
    let plain = stack(0, 0, 240);
    assert_eq!(plain.len(), 3);
    let spaced = stack(160, 120, 240);
    assert_eq!(spaced[0], plain[0]);
    assert_eq!(spaced[1], plain[1] + 160, "the space after");
    assert_eq!(spaced[2], plain[2] + 160 + 120, "and the space before");
    let single = baselines(&format!(
        "{}{}",
        paragraph("su", 0, 0, 240),
        paragraph("giu", 0, 0, 240)
    ));
    let single = single[1] - single[0];
    assert_eq!(stack(0, 0, 480)[1], plain[1] + single, "and the leading");
}

#[test]
fn the_borders_and_the_fills_of_a_table_in_a_box_are_drawn() {
    let shade = r#"<w:shd w:val="clear" w:color="auto" w:fill="00CCFF"/>"#;
    let (page, decision) = page(&table(shade), "");
    assert_eq!(decision, FallbackDecision::Convert);
    assert_eq!(page.tables.len(), 1, "the table of the box");
    let ink = &page.tables[0];
    let top = ink.horizontals.iter().map(|line| line.top_tw.get()).min();
    assert_eq!(top, Some(500 + 60), "at the top inset of the box");
    assert_eq!(ink.fills.len(), 1);
    // The text of the cell stands one cell margin inside the box inset.
    let width = ink.fills[0].x1_tw.get() - ink.fills[0].x0_tw.get();
    assert!((2960..=3040).contains(&width), "{width}");
    let left = ink.fills[0].x0_tw.get();
    assert!((1000..=1140).contains(&left), "{left}");
}

#[test]
fn a_fill_under_a_filled_box_says_so() {
    let shade = r#"<w:shd w:val="clear" w:color="auto" w:fill="00CCFF"/>"#;
    let white = r#"<a:solidFill><a:srgbClr val="FFFFFF"/></a:solidFill>"#;
    assert_eq!(page(&table(""), white).1, FallbackDecision::Convert);
    assert_ne!(page(&table(shade), white).1, FallbackDecision::Convert);
}

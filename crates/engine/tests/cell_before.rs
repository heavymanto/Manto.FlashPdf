// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the leading `w:spacing w:before` of a cell's first
//! paragraph in the engine's cell height (task T28s-bis, I-08
//! amendment - ratifica differita alla revisione di serie). The
//! engine's `cell_height` is the declared duplication of the
//! paginator's placement law (T17c): the row's natural height
//! includes the leading before (T28s-bis law L-BEFORE 2, hermetic
//! probe `TMP\t28\t28s-bis\before-law.txt`), while a LATER
//! paragraph's before keeps riding the R-04 boundary
//! `max(after, before)` - only the leading one anchors flat.
//!
//! Probe face at 11 pt: A = 176 tw, D = 44 tw, auto-240 step =
//! 220 tw (the table_composition.rs arithmetic).
//!
//! RED stage: runtime - the current `cell_height` drops the
//! leading before (the paginator drops it too; the real DDS1 p1
//! decomposition attributes -32 tw of the -40 tw table-top
//! deficit to it).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of table_composition.rs (docDefaults Probe
/// 11 pt after=200 line=276, the Grigliatabella chain with
/// after=0 line=240 and the 108/0 cell margins).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Grigliatabella">"#,
            r#"<w:name w:val="Table Grid"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One probe run at 11 pt.
fn run(text: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r>"#,
        ),
        text
    )
}

/// One cell paragraph with a direct leading `w:before` (the full
/// spacing element: the style underlay keeps after=0 line=240).
fn para_before(text: &str, before: i32) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="{}" w:after="0""#,
            r#" w:line="240" w:lineRule="auto"/></w:pPr>{}</w:p>"#,
        ),
        before,
        run(text)
    )
}

fn cell(paragraphs: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"{}{}</w:tc>"#,
        ),
        "", paragraphs
    )
}

fn table(rows: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>{}</w:tbl>"#,
        ),
        rows
    )
}

fn fixture(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn leading_before_joins_the_row_natural_height() {
    // L-BEFORE 2: the single-line cell with a leading before of 50
    // stacks A(176) + D(44) + 50 = 270 - the row's natural height
    // includes the leading before (the hermetic probe: the
    // paragraph after the auto-height table moves by B).
    let dir = TempDir::new("cellbefore-flat");
    let body = table(&format!(
        "<w:tr>{}</w:tr>",
        cell(&para_before("beta", 50))
    ));
    let composed = fixture(&dir, &body);
    assert_eq!(composed.tables.len(), 1);
    assert_eq!(composed.tables[0].rows[0].height_tw, 270);
}

#[test]
fn later_before_keeps_the_boundary_law() {
    // Pin: only the LEADING before anchors flat - a later
    // paragraph's before rides the R-04 boundary max(after,
    // before). Two single-line paragraphs, the first carrying the
    // leading 50, the second a before of 70: 50 + 176 + (220 +
    // max(0, 70)) + 44 = 560.
    let dir = TempDir::new("cellbefore-later");
    let paras = format!(
        "{}{}",
        para_before("aaaa bbbb cccc dddd eeee ffff gggg", 50),
        para_before("aaaa bbbb cccc dddd eeee ffff gggg", 70)
    );
    let body = table(&format!("<w:tr>{}</w:tr>", cell(&paras)));
    let composed = fixture(&dir, &body);
    assert_eq!(composed.tables.len(), 1);
    assert_eq!(composed.tables[0].rows[0].height_tw, 560);
}

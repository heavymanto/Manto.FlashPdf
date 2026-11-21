// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the table block in the engine pipeline (task T17d,
//! campaign "50 uguali", I-06 amendment - ratifica differita alla
//! revisione di campagna): the composed tables (T17c) interleave into
//! the pagination, so the page counts and the body baselines move.
//! The render of the table geometry is T17e (in `table_render.rs`):
//! an in-vocabulary table now converts - the `Feature::Table`
//! fallback reason of the walk is discharged.
//!
//! Probe face at 11 pt: A = 176 tw, D = 44 tw, auto-240 step 220 tw;
//! the body docDefaults are after=200 line=276 (extra 33 on the 220
//! single), the Grigliatabella cell paragraphs after=0 line=240 and
//! the table border is 10 tw (single sz=4). A4 with 720 tw margins:
//! text top 720, bottom 16118; the short-page fixtures use a 3000 tw
//! tall page (text bottom 2280).
//!
//! The law numbers (I-06 amendment): the table enters at
//! 896 + 253 (boundary) + 200 (after) + 10 (border) = 1359; a
//! one-line row is 230 tall; the outgoing step to a paragraph is
//! 220 + 10 = 230; adjacent tables share one 10 tw stroke.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles: docDefaults (Probe 11 pt, after=200, line=276),
/// an empty default paragraph style and the table chain
/// `Grigliatabella` -> `Tabellanormale` (the T17c fixture, verbatim
/// from the campaign census).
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

/// One cell paragraph with the probe run.
fn para(text: &str) -> String {
    format!("<w:p>{}</w:p>", run(text))
}

/// One cell: `w:tcW` and its paragraph content.
fn cell(width: u32, paragraphs: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>"#,
            r#"</w:tcPr>{}</w:tc>"#,
        ),
        width, paragraphs
    )
}

/// One row of cells.
fn row(cells: &str) -> String {
    format!("<w:tr>{cells}</w:tr>")
}

/// One Grigliatabella table with a fixed layout and one 4000 tw
/// column.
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

/// One row of a single one-line cell.
fn text_row(label: &str) -> String {
    row(&cell(4000, &para(label)))
}

/// The paragraph that follows the tables in the body.
fn after_para() -> String {
    format!("<w:p>{}</w:p>", run("After text"))
}

/// Composes a document whose body carries one paragraph ("Body text",
/// body[0]) and the raw `body` XML (body[1] on) against the corpus
/// styles, on a page `page` tw tall.
fn fixture(dir: &TempDir, page: (i32, i32), body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page,
            paragraphs: vec!["Body text".to_string()],
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: Vec::new(),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The baselines of every line of every page, in order - body and
/// cell lines together (T17e: the cell text lands in `page.lines`
/// through the same placement).
fn body_baselines(composed: &Composed) -> Vec<Vec<i32>> {
    composed
        .document
        .pages
        .iter()
        .map(|page| {
            page.lines
                .iter()
                .map(|line| line.baseline_tw.get())
                .collect()
        })
        .collect()
}

#[test]
fn table_pushes_the_following_paragraph_down() {
    // The table enters the flow at 896 + 253 (the auto-276 boundary
    // with its 33 extra) + 200 (the paragraph's after) + 10 (the
    // border) = 1359, and the paragraph after it follows the outgoing
    // law: 1359 + 220 + 10 = 1589. Without the table the paragraph
    // would sit at 896 + 453 = 1349 - the interleaving is what the
    // assertion pins. T17e: the cell line itself lands at 1359.
    let dir = TempDir::new("table-push");
    let body = table(&text_row("alpha")) + &after_para();
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(body_baselines(&composed), vec![vec![896, 1359, 1589]]);
    // The perimeter closed at T17e: an in-vocabulary table renders,
    // the decision converts.
    assert_eq!(composed.decision, FallbackDecision::Convert);
}

#[test]
fn tall_table_splits_at_row_granularity() {
    // Short page (text bottom 2280): the rows anchor at
    // 1359 + 230k, so rows 0..3 fit (row 3 at 2049, bottom 2093) and
    // row 4 (2279 + 44 > 2280) moves whole to page 1, re-anchored at
    // 720 + 10 + 176 = 906. Two pages.
    let dir = TempDir::new("table-split-row");
    let rows: String = (0..5).map(|k| text_row(&format!("r{k}"))).collect();
    let body = table(&rows);
    let composed = fixture(&dir, (11906, 3000), &body);
    // T17e: the cell lines land with the body line. Rows 0..3 anchor
    // their lines at 1359 + 230k on page 0; row 4 re-anchors at
    // 720 + 10 + 176 = 906 on page 1.
    assert_eq!(
        body_baselines(&composed),
        vec![vec![896, 1359, 1589, 1819, 2049], vec![906]]
    );
    assert_eq!(composed.document.pages.len(), 2);
}

#[test]
fn row_splits_at_line_granularity() {
    // Short page: five one-line cell paragraphs step 220 from 1359 -
    // lines 0..3 fit (line 3 at 2019, bottom 2063) and line 4
    // (2239 + 44 > 2280) re-opens the row on page 1. No widow rules
    // inside cells: the first four lines stay behind.
    let dir = TempDir::new("table-split-line");
    let five = para("one") + &para("two") + &para("three") + &para("four") + &para("five");
    let body = table(&row(&cell(4000, &five)));
    let composed = fixture(&dir, (11906, 3000), &body);
    assert_eq!(composed.document.pages.len(), 2);
}

#[test]
fn adjacent_tables_share_one_border_stroke() {
    // Two one-row tables: the first anchors its line at 1359 (content
    // bottom 1403), the second shares the 10 tw stroke and anchors at
    // 1403 + 10 + 176 = 1589, and the paragraph after follows at
    // 1589 + 220 + 10 = 1819. T17e: both cell lines land in the page.
    let dir = TempDir::new("table-adjacent");
    let body = table(&text_row("a")) + &table(&text_row("b")) + &after_para();
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(body_baselines(&composed), vec![vec![896, 1359, 1589, 1819]]);
}

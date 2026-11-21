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

//! L1 tests of the multi-column sections through the engine (task
//! T22a, campaign "50 uguali", I-02/I-06/I-08 amendments - ratifica
//! differita alla revisione di campagna). Visible behavior only: the
//! composed pages, the placed run origins and the fallback decision -
//! never the walk internals. The column laws themselves have their
//! own hermetic suite in `layout` (tests/columns.rs); here only the
//! composition contract, end to end on the probe face.
//!
//! Probe face at 11 pt: A = 176, D = 44 twips, single-rule line 220;
//! first baseline = 720 + 176 = 896. The fixture section: A4 with
//! 720 tw margins, two columns with a 400 tw gap - filo 10466, col
//! width (10466 - 400)/2 = 5033, column 2 origin at
//! 720 + 5033 + 400 = 6153.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The two-column sectPr of every test: A4, 720 tw margins, 2 equal
/// columns with a 400 tw gap.
const TWO_COL_SECTPR: &str = concat!(
    r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
    r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
    r#" w:header="360" w:footer="360" w:gutter="0"/>"#,
    r#"<w:cols w:num="2" w:space="400"/></w:sectPr>"#,
);

/// One plain probe paragraph of `text` at 11 pt.
fn paragraph(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text,
    )
}

/// The fixture styles: empty docDefaults (no default spacing - the
/// plain paragraphs keep the raw probe rhythm), a default Normal and
/// the table chain `Grigliatabella` -> `Tabellanormale` exactly as
/// the campaign census dumped it (`TMP\t17\passo0\
/// census-table-styles.txt`).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>"#,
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

/// Composes a document whose body carries the given raw XML under a
/// two-column section.
fn compose_two_column(dir: &TempDir, body: &str) -> engine::Composed {
    write_probe_font(dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_sectpr(TWO_COL_SECTPR);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The (x, baseline) of every placed run of the document's pages.
fn run_origins(composed: &engine::Composed) -> Vec<(i32, i32)> {
    let mut origins = Vec::new();
    for page in &composed.document.pages {
        for line in &page.lines {
            for run in &line.runs {
                origins.push((run.x_tw.get(), line.baseline_tw.get()));
            }
        }
    }
    origins
}

/// The decision reasons as "Debug-of-feature@location" strings.
fn reasons(composed: &engine::Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

#[test]
fn two_columns_fill_one_page_side_by_side() {
    // 100 one-line paragraphs: a single column paginates them onto
    // two pages (70 lines fit the 15398 tw text area); two columns
    // hold 140 - one page. Both columns start at the first baseline
    // 896, and the second column's runs sit at the column-2 origin
    // 6153 and beyond (law L1: 720 + 5033 + 400).
    let dir = TempDir::new("cols-fill");
    let body: String = (0..100).map(|_| paragraph("Alpha beta")).collect();
    let composed = compose_two_column(&dir, &body);
    assert_eq!(
        composed.document.pages.len(),
        1,
        "100 lines must fit one 2-column page"
    );
    let origins = run_origins(&composed);
    assert!(
        origins.iter().all(|&(_, baseline)| baseline <= 16118),
        "every line must fit the text area"
    );
    // Both columns open at the first baseline.
    let at_first = origins
        .iter()
        .filter(|&&(_, baseline)| baseline == 896)
        .count();
    assert!(
        at_first >= 2,
        "both columns must start at the first baseline, found {at_first}"
    );
    // Some run sits at the column-2 origin or beyond.
    assert!(
        origins.iter().any(|&(x, _)| x >= 6153),
        "the second column must place runs at x >= 6153"
    );
}

#[test]
fn two_column_section_without_tables_converts() {
    // The equal-width grid is modeled end to end: no reason stands,
    // the decision is a plain Convert (the MultiColumn reason of the
    // pre-T22a parser is gone).
    let dir = TempDir::new("cols-convert");
    let body = paragraph("Alpha beta") + &paragraph("Gamma delta");
    let composed = compose_two_column(&dir, &body);
    assert_eq!(composed.decision, FallbackDecision::Convert);
}

#[test]
fn table_in_multicolumn_section_reports_the_reason() {
    // The declared degradation: a table in a multi-column section
    // flows at the column-one origin, and the engine owns the honest
    // reason at the table's body location (the parser is silent on
    // the equal grid now).
    let dir = TempDir::new("cols-table");
    let body = paragraph("Alpha beta") + support::GRID_TABLE_BODY;
    let composed = compose_two_column(&dir, &body);
    assert_eq!(
        reasons(&composed),
        vec!["MultiColumn@body[1]".to_string()],
        "the table in a multi-column section must report its degradation"
    );
}

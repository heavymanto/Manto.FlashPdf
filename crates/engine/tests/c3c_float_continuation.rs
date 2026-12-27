// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, law L-TFPUSH, `TMP\g3\verbale-c3c-passo0.md`): the
//! flow after a TOP-LEVEL floating table.
//!
//! The two measured goldens:
//! - **L2-035** (the non-degenerate case): the float fills the
//!   page; the trailing TEXT (the legend) lands BELOW the float's
//!   footprint - it never climbs over the table (it opens page 2
//!   when it does not fit).
//! - **013749590** (the degenerate pin): the EMPTY paragraphs
//!   after the float flow at their natural position UNDER the
//!   overlay; the first paragraph WITH CONTENT anchors at
//!   max(natural, footprint).
//!
//! The law (the T28o M3c mirror at the top level): the first
//! content paragraph after a top-level float pushes below the
//! float's exit; empty paragraphs pass.
//!
//! Narrowed by R-21 (27 December 2026, `sonda379.py`): a table that leaves
//! room beside it takes the text there, and one as wide as the column sends
//! the empty paragraphs below it too.

mod support;

use engine::{Engine, EngineOptions};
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
            r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    )
}

fn row_para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// The empty paragraph (no runs).
fn empty_para() -> String {
    r#"<w:p/>"#.to_string()
}

/// One floating top-level table of `rows` single-line rows, as wide as
/// the column: no text fits beside it.
fn float_table(rows: usize) -> String {
    float_table_of(rows, 10_400)
}

fn float_table_of(rows: usize, width: i32) -> String {
    let mut trs = String::new();
    for index in 0..rows {
        trs.push_str(&format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>"#,
                r#"{}</w:tc></w:tr>"#
            ),
            width,
            row_para(&format!("riga {:03}", index))
        ));
    }
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>"#,
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="0" w:tblpY="45"/>"#,
            r#"<w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid>{}"#,
            r#"</w:tbl>"#
        ),
        width, width, trs,
    )
}

fn compose_body(tag: &str, body: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    // The digits are part of the row markers: map them (a digit
    // off the cmap reads .notdef, whose ToUnicode cannot tell the
    // rows apart).
    let mut face = FaceSpec::probe();
    for digit in "0123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    dir.write("Probe.ttf", &ttf(&face));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The text of one rendered line (the runs' glyphs through the
/// merged font's ToUnicode map) and its baseline.
fn line_texts(composed: &engine::Composed, page: usize) -> Vec<(String, i32, usize)> {
    let fonts = &composed.document.fonts;
    composed.document.pages[page]
        .lines
        .iter()
        .map(|line| {
            let mut text = String::new();
            for run in &line.runs {
                for glyph in &run.glyphs {
                    text.push_str(
                        &fonts[run.font]
                            .to_unicode
                            .get(&glyph.id)
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
            }
            (text, line.baseline_tw.get(), line.runs.len())
        })
        .collect()
}

#[test]
fn the_text_after_a_float_lands_below_its_footprint() {
    // L2-035: a 30-row float (about 6600 tw) and a trailing text
    // paragraph. The text anchors BELOW the float's exit - never
    // over the table.
    let composed = compose_body(
        "c3c-push",
        &format!("{}{}", float_table(30), row_para("coda dopo la tabella")),
    );
    let lines = line_texts(&composed, 0);
    let last_row = lines
        .iter()
        .find(|(text, _, _)| text.contains("riga029") || text.contains("riga 029"))
        .expect("the last table row renders");
    let coda = lines
        .iter()
        .find(|(text, _, _)| text.contains("coda"))
        .expect("the trailing paragraph renders");
    assert!(
        coda.1 > last_row.1,
        "the text after the float lands below the footprint (L2-035): \
         coda at {}, last row at {}",
        coda.1,
        last_row.1
    );
}

#[test]
fn the_text_after_a_narrower_float_starts_beside_it() {
    // L-FLOATMARGIN (R-21, `sonda379.py`): 2466 twips stay free at the
    // right of the table, and LibreOffice puts the text there.
    let composed = compose_body(
        "c3c-beside",
        &format!(
            "{}{}",
            float_table_of(30, 8_000),
            row_para("coda dopo la tabella")
        ),
    );
    let lines = line_texts(&composed, 0);
    let find = |mark: &str| {
        let found = lines.iter().find(|(text, _, _)| text.contains(mark));
        found.expect("the line renders").1
    };
    assert!(find("coda") < find("001"), "beside the first row");
}

#[test]
fn empty_paragraphs_take_their_lines_where_the_text_goes() {
    // R-21, `sonda379.py`: beside a narrower table the empty paragraphs
    // stay at the top with the text behind them; at a table as wide as the
    // column all of them go below it.
    for (width, beside) in [(8_000, true), (10_400, false)] {
        let composed = compose_body(
            "c3c-empties",
            &format!(
                "{}{}{}{}",
                float_table_of(30, width),
                empty_para(),
                empty_para(),
                row_para("coda dopo la tabella"),
            ),
        );
        let lines = line_texts(&composed, 0);
        let empties: Vec<i32> = lines
            .iter()
            .filter(|(_, _, runs)| *runs == 0)
            .map(|(_, baseline, _)| *baseline)
            .collect();
        assert_eq!(empties.len(), 2, "the empty paragraphs render: {lines:?}");
        let find = |mark: &str| {
            let found = lines.iter().find(|(text, _, _)| text.contains(mark));
            found.expect("the line renders").1
        };
        let (last_row, coda) = (find("029"), find("coda"));
        assert!(empties[0] < empties[1] && empties[1] < coda, "in order");
        for baseline in [empties[0], empties[1], coda] {
            assert_eq!(baseline < last_row, beside, "width {width}: {baseline}");
        }
    }
}

#[test]
fn a_page_overflowing_float_keeps_every_row() {
    // The plain continuation pin: 90 rows overflow the page, every
    // row renders somewhere (the pages open as needed).
    let composed = compose_body(
        "c3c-overflow",
        &format!("{}{}", float_table(90), row_para("coda dopo la tabella")),
    );
    let fonts = &composed.document.fonts;
    let mut all = String::new();
    for page in &composed.document.pages {
        for line in &page.lines {
            for run in &line.runs {
                for glyph in &run.glyphs {
                    all.push_str(
                        &fonts[run.font]
                            .to_unicode
                            .get(&glyph.id)
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
            }
        }
    }
    assert!(
        composed.document.pages.len() >= 2,
        "the overflowing float opens a continuation page: {} pages",
        composed.document.pages.len()
    );
    let missing: Vec<String> = (0..90)
        .filter(|index| {
            !all.contains(&format!("riga{:03}", index))
                && !all.contains(&format!("riga {:03}", index))
        })
        .map(|index| format!("riga {index:03}"))
        .collect();
    assert!(
        missing.is_empty(),
        "every row renders somewhere: missing {missing:?}"
    );
}

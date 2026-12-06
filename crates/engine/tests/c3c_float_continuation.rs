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

/// One floating top-level table of `rows` single-line rows.
fn float_table(rows: usize) -> String {
    let mut trs = String::new();
    for index in 0..rows {
        trs.push_str(&format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="8000" w:type="dxa"/></w:tcPr>"#,
                r#"{}</w:tc></w:tr>"#
            ),
            row_para(&format!("riga {:03}", index))
        ));
    }
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>"#,
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="0" w:tblpY="45"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid>{}"#,
            r#"</w:tbl>"#
        ),
        trs,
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
fn empty_paragraphs_flow_under_the_float_overlay() {
    // 013749590 (the degenerate pin): the EMPTY paragraphs after
    // the float keep their natural position - they flow under the
    // overlay, never pushed - while the first paragraph WITH
    // CONTENT still lands below the footprint.
    let composed = compose_body(
        "c3c-empties",
        &format!(
            "{}{}{}{}",
            float_table(30),
            empty_para(),
            empty_para(),
            row_para("coda dopo la tabella"),
        ),
    );
    let lines = line_texts(&composed, 0);
    // The empty paragraphs render as run-less lines at the
    // natural position (the top of the page, above the table's
    // deepest row).
    let empties: Vec<(String, i32, usize)> = lines
        .iter()
        .filter(|(_, _, runs)| *runs == 0)
        .cloned()
        .collect();
    assert_eq!(
        empties.len(),
        2,
        "the two empty paragraphs render as run-less lines: {empties:?}"
    );
    let last_row = lines
        .iter()
        .find(|(text, _, _)| text.contains("riga029") || text.contains("riga 029"))
        .expect("the last table row renders");
    for empty in &empties {
        assert!(
            empty.1 < last_row.1,
            "the empty paragraph stays at its natural position (013749590): \
             {} at {}, last row at {}",
            empty.0,
            empty.1,
            last_row.1
        );
    }
    let coda = lines
        .iter()
        .find(|(text, _, _)| text.contains("coda"))
        .expect("the trailing paragraph renders");
    assert!(
        coda.1 > last_row.1,
        "the first CONTENT paragraph pushes below the footprint: \
         coda at {}, last row at {}",
        coda.1,
        last_row.1
    );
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

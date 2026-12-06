// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, `TMP\g3\verbale-c3c-passo0.md`, the L2-035 law): a
//! TOP-LEVEL floating table taller than the page keeps rendering -
//! the rows that do not fit open the next page, nothing
//! disappears. The L2-035 carrier (a 26-row float on a landscape
//! page) loses its last 5 rows: the overflow rows never open the
//! continuation page, and the flow after the float climbs over
//! the table on page one (674 words fused).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The measured shape: one page of body, a floating table taller
/// than the page area, a trailing paragraph.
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

/// One floating top-level table of `rows` single-line rows (each
/// ~276 tw tall - 60 rows overflow the A4 text area of 15398 tw).
fn float_table(rows: usize) -> String {
    let mut trs = String::new();
    for index in 0..rows {
        trs.push_str(&format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="8000" w:type="dxa"/></w:tcPr>"#,
                r#"{}</w:tc></w:tr>"#
            ),
            row_para(&format!("riga {index:03}"))
        ));
    }
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>"#,
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="0" w:tblpY="45"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid>{}{}"#,
            r#"</w:tbl>"#
        ),
        trs,
        ""
    )
}

fn compose_fixture(tag: &str, rows: usize) -> engine::Composed {
    let dir = TempDir::new(tag);
    // The probe face with the ten digits mapped: the row markers
    // are numeric (a digit off the cmap reads .notdef, whose
    // ToUnicode cannot tell the rows apart).
    let mut face = FaceSpec::probe();
    for digit in "0123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    dir.write("Probe.ttf", &ttf(&face));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&format!(
            "{}{}",
            float_table(rows),
            row_para("coda dopo la tabella"),
        ))
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// All the text the document renders, page by page (the text
/// channel: the runs' glyphs through the merged font's
/// ToUnicode map).
fn page_texts(composed: &engine::Composed) -> Vec<String> {
    let fonts = &composed.document.fonts;
    composed
        .document
        .pages
        .iter()
        .map(|page| {
            let mut text = String::new();
            for line in &page.lines {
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
            }
            text
        })
        .collect()
}

/// The spaceless marker of one row (the page text concatenates
/// glyphs without separators).
fn row_marker(index: usize) -> String {
    format!("riga{:03}", index)
}

#[test]
fn a_page_overflowing_float_keeps_every_row() {
    // 60 rows x ~276 tw = 16560 tw > the 15398 tw area: the float
    // overflows the page. Every row must render somewhere.
    let composed = compose_fixture("c3c-float-overflow", 90);
    let texts = page_texts(&composed);
    assert!(
        composed.document.pages.len() >= 2,
        "the overflowing float opens a continuation page: {} pages",
        composed.document.pages.len()
    );
    let all = texts.concat();
    let missing: Vec<String> = (0..90)
        .filter(|index| !all.contains(&format!("riga {:03}", index)))
        .map(|index| format!("riga {index:03}"))
        .collect();
    assert!(
        missing.is_empty(),
        "every row renders somewhere (the L2-035 law: the last 5 \
         rows of the carrier disappear): missing {missing:?}"
    );
}

#[test]
fn probe_the_overflow_state() {
    // TEMPORARY PROBE (removed at GREEN): what does the walker do
    // with the 60-row float - how many rows place, where?
    for (tag, floating, rows) in [
        ("inflow-90", false, 90),
        ("float-90", true, 90),
        ("float-10", true, 10),
    ] {
        let dir = TempDir::new(tag);
        let mut face = FaceSpec::probe();
        for digit in "0123456789".chars() {
            face = face.with_glyph(digit, 500);
        }
        dir.write("Probe.ttf", &ttf(&face));
        let table = if floating {
            float_table(rows)
        } else {
            float_table(rows).replacen(
                r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="0" w:tblpY="45"/>"#,
                "",
                1,
            )
        };
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&format!("{}{}", table, row_para("coda dopo la tabella")))
            .with_styles(&styles());
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        let composed = engine.compose(&docx).expect("composes");
        let texts = page_texts(&composed);
        let all = texts.concat();
        let present = (0..rows)
            .filter(|index| all.contains(&format!("riga {index:03}")))
            .count();
        println!(
            "{tag}: pages {} - rows {present}/{rows} - coda {}",
            composed.document.pages.len(),
            all.contains("coda"),
        );
        if tag == "inflow-60" {
            println!("  page0 text head: {:?}", &texts[0][..all.len().min(200)]);
            println!("  page0 lines: {}", composed.document.pages[0].lines.len());
        }
    }
    assert!(true);
}

#[test]
fn the_flow_after_the_overflowing_float_renders() {
    let composed = compose_fixture("c3c-float-coda", 90);
    let texts = page_texts(&composed);
    let all = texts.concat();
    assert!(
        all.contains("coda"),
        "the trailing paragraph renders (not swallowed by the float)"
    );
}

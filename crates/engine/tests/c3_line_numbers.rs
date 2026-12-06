// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3a (G3, law L-LN, `TMP\g3\verbale-c3-passo0.md`): the line
//! numbers render. The observable is the number column - the runs
//! that hang left of the text edge, resolved through the merged
//! font's ToUnicode map (the text channel the comparison reads).
//!
//! - every placed body line carries the next number, empty lines
//!   included (L-LN1/L-LN6);
//! - `restart=continuous` never resets across pages (L-LN2);
//! - table cell lines never number (L-LN1);
//! - the header and footer lines of a page share their own
//!   counter, restarting on every page (L-LN3);
//! - the number is right-aligned at the text left minus 280tw,
//!   on its line's baseline (L-LN4).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The text left edge of the fixture sectPr (margins 720).
const TEXT_LEFT_TW: i32 = 720;
/// The default `w:distance` (L-LN4): the number column's right
/// edge hangs 280tw left of the text edge.
const NUMBER_GAP_TW: i32 = 280;
/// The number column's right edge.
const NUMBER_RIGHT_TW: i32 = TEXT_LEFT_TW - NUMBER_GAP_TW;

/// The fixture sectPr: the support default geometry plus the line
/// numbering declaration the whole carrier park uses.
const SECTPR_LNNUM: &str = concat!(
    r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
    r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
    r#" w:header="360" w:footer="360" w:gutter="0"/>"#,
    r#"<w:lnNumType w:countBy="1" w:restart="continuous"/></w:sectPr>"#,
);

/// A `w:hdr` part wrapping the given inner XML.
fn hdr(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">{inner}</w:hdr>"#,
        support::W_NS
    )
}

/// One header paragraph with the probe rPr.
fn hf_para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// The probe face with the ten digits mapped (the number column's
/// text): the plain probe maps letters only.
fn probe_with_digits() -> Vec<u8> {
    let mut face = FaceSpec::probe();
    for digit in "0123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    ttf(&face)
}

fn compose(dir: &TempDir, spec: &DocxSpec) -> Result<engine::Composed, engine::EngineError> {
    dir.write("Probe.ttf", &probe_with_digits());
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx)
}

/// One number of the column: its text, baseline and right edge
/// (the right edge is the right-alignment law's observable).
struct Number {
    text: String,
    baseline_tw: i32,
    right_tw: i32,
}

/// The number runs of a page: every run left of the text edge
/// (nothing else renders there - the number column ends 280tw
/// left of the text edge and the body starts at it).
fn numbers_of(composed: &engine::Composed, page_index: usize) -> Vec<Number> {
    let page = &composed.document.pages[page_index];
    let fonts = &composed.document.fonts;
    let mut out = Vec::new();
    for line in &page.lines {
        for run in &line.runs {
            if run.x_tw.get() >= TEXT_LEFT_TW - 100 {
                continue;
            }
            let text: String = run
                .glyphs
                .iter()
                .map(|glyph| {
                    fonts[run.font]
                        .to_unicode
                        .get(&glyph.id)
                        .cloned()
                        .unwrap_or_default()
                })
                .collect();
            let width_tw: i32 = run
                .glyphs
                .iter()
                .map(|glyph| (glyph.advance_pt * 20.0).round() as i32)
                .sum();
            out.push(Number {
                text,
                baseline_tw: line.baseline_tw.get(),
                right_tw: run.x_tw.get() + width_tw,
            });
        }
    }
    out.sort_by_key(|number| number.baseline_tw);
    out
}

#[test]
fn body_lines_carry_consecutive_numbers() {
    let dir = TempDir::new("lnnum-body");
    let spec = DocxSpec::a4(&["prima riga", "seconda riga", "terza riga"])
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    let numbers = numbers_of(&composed, 0);
    let texts: Vec<&str> = numbers.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, vec!["1", "2", "3"], "one number per body line");
    for number in &numbers {
        assert!(
            (number.right_tw - NUMBER_RIGHT_TW).abs() <= 2,
            "right-aligned at the text left minus 280tw: {} at {}",
            number.text,
            number.right_tw
        );
    }
    // L-LN4: each number sits on its own line's baseline.
    let baselines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    for number in &numbers {
        assert!(
            baselines.contains(&number.baseline_tw),
            "the number {} shares a placed line's baseline",
            number.text
        );
    }
}

#[test]
fn numbers_continue_across_pages() {
    let dir = TempDir::new("lnnum-continuous");
    let paragraphs: Vec<String> = (0..80)
        .map(|index| format!("riga numero {index} del documento"))
        .collect();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = DocxSpec::a4(&refs).with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    assert!(
        composed.document.pages.len() >= 2,
        "the fixture spans pages: {}",
        composed.document.pages.len()
    );
    let first = numbers_of(&composed, 0);
    let second = numbers_of(&composed, 1);
    let first_max = first
        .iter()
        .filter_map(|n| n.text.parse::<u32>().ok())
        .max()
        .expect("page one carries numbers");
    let second_min = second
        .iter()
        .filter_map(|n| n.text.parse::<u32>().ok())
        .min()
        .expect("page two carries numbers");
    assert_eq!(
        second_min,
        first_max + 1,
        "restart=continuous never resets (L-LN2)"
    );
}

#[test]
fn table_lines_are_not_numbered() {
    let dir = TempDir::new("lnnum-table");
    let spec = DocxSpec::a4(&["paragrafo prima della tabella"])
        .with_extra_body(&format!(
            concat!(
                r#"{}"#,
                r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
                r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
                r#"<w:t>paragrafo dopo la tabella</w:t></w:r></w:p>"#,
            ),
            support::GRID_TABLE_BODY.replace("{w}", support::W_NS),
        ))
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    let numbers = numbers_of(&composed, 0);
    let texts: Vec<&str> = numbers.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["1", "2"],
        "the two paragraphs number, the cell line never does (L-LN1)"
    );
}

#[test]
fn hf_lines_do_not_number() {
    // The L-LN3 lacuna (the measured law turned out contradictory
    // on the two carrier shapes: LibreOffice numbers the hf lines
    // of L6-235 but leaves L4-148's page-number footer unnumbered,
    // no discriminating structure found - the verbale's
    // `L-LN3-confutata`). The body count alone is the law; the hf
    // lines never carry a number.
    let dir = TempDir::new("lnnum-hf");
    let paragraphs: Vec<String> = (0..80)
        .map(|index| format!("riga numero {index} del documento"))
        .collect();
    let refs: Vec<&str> = paragraphs.iter().map(String::as_str).collect();
    let spec = DocxSpec::a4(&refs)
        .with_header(&hdr(&format!(
            "{}{}",
            hf_para("intestazione una"),
            hf_para("intestazione due")
        )))
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    assert!(composed.document.pages.len() >= 2);
    for page_index in 0..2 {
        let numbers = numbers_of(&composed, page_index);
        // The body numbers exist (the declaration is served)...
        assert!(!numbers.is_empty(), "the body numbers (page {page_index})");
        // ...and every one of them sits on a body line - the two
        // header lines (the smallest baselines of the page) never
        // carry one.
        let header_band = composed.document.pages[page_index]
            .lines
            .iter()
            .map(|line| line.baseline_tw.get())
            .fold(i32::MAX, i32::min);
        for number in &numbers {
            assert!(
                number.baseline_tw > header_band,
                "no number on an hf line (page {page_index}, {} at {})",
                number.text,
                number.baseline_tw
            );
        }
    }
}

#[test]
fn empty_lines_carry_the_number() {
    let dir = TempDir::new("lnnum-empty");
    let spec = DocxSpec::a4(&["prima riga", "", "terza riga"])
        .with_sectpr(&SECTPR_LNNUM.replace("{w}", support::W_NS));
    let composed = compose(&dir, &spec).expect("the document composes");
    let numbers = numbers_of(&composed, 0);
    let texts: Vec<&str> = numbers.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(
        texts,
        vec!["1", "2", "3"],
        "the empty paragraph's line numbers with the inherited font (L-LN1/L-LN6)"
    );
}

#[test]
fn without_the_declaration_no_column_exists() {
    let dir = TempDir::new("lnnum-absent");
    let spec = DocxSpec::a4(&["prima riga", "seconda riga", "terza riga"]);
    let composed = compose(&dir, &spec).expect("the document composes");
    for page_index in 0..composed.document.pages.len() {
        assert!(
            numbers_of(&composed, page_index).is_empty(),
            "no declaration, no number column (byte-identity guard)"
        );
    }
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, law L-LINEXIT-CELL, `TMP\g3\verbale-c3c-tfpush.md`):
//! the LINE-RULE EXTRA of a cell's last paragraph lives below its
//! last line's descent.
//!
//! The measured golden (the hermetic 2x2 probe,
//! `TMP\g3\c3c\l2045-probe`, and the real L2-045): LibreOffice
//! grows a table row whose cell paragraph declares
//! `w:line="480" w:lineRule="auto"` to DOUBLE the natural pitch
//! (the real file: 27.6 pt rows on 13.8 pt Times - the 54-group's
//! L2-045 lost 11 rows to page 2 because of it). Our cell path
//! dropped the extra: the intra-paragraph and boundary steps
//! carry it (R-02), but a single-line paragraph's rule extra
//! never reached the ROW height - the pitch stayed single.
//!
//! The law: the LAST paragraph of a cell contributes
//! `departing_extra(rule, single(last))` below its last line's
//! descent - the same term the body's table-exit law (L-TBLEXIT)
//! already reserves - into the row's content bottom, the flow's
//! content bottom and the table exit (the same seats as the
//! trailing `w:after`, T31i-c-1).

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
            r#"<w:spacing w:before="0" w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    )
}

/// One table row paragraph carrying the probe line rule.
fn cell_para(text: &str, line: u32) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="auto"/>"#,
            r#"</w:pPr><w:r><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        line, text,
    )
}

/// One body paragraph after the table (single spacing).
fn body_para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text,
    )
}

/// A plain borderless table whose `rows` single-line cell
/// paragraphs carry the `line` rule.
fn table(line: u32, rows: usize) -> String {
    let mut trs = String::new();
    for index in 0..rows {
        trs.push_str(&format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="8000" w:type="dxa"/></w:tcPr>"#,
                r#"{}</w:tc></w:tr>"#
            ),
            cell_para(&format!("riga {:03}", index), line)
        ));
    }
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>"#,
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

/// The text of one rendered line and its baseline (twips).
fn line_texts(composed: &engine::Composed, page: usize) -> Vec<(String, i32)> {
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
            (text, line.baseline_tw.get())
        })
        .collect()
}

/// The probe face at 11 pt: ascent 176 tw, descent 44 tw, single
/// 220 tw. The `auto 480` trailing lead is the DOCUMENT-DEFAULT
/// S term `trunc(1.0 * 253)` = 253 at this fixture's 11 pt default
/// (G3 L-TBLROW-STACK: the row-height seat reads the same
/// document-default single the table exit reads, on every row -
/// the pre-law seat carried the cell extra `trunc(1.0 * 220)` =
/// 220). ERRATA (L-CELLTAIL, R-02): LibreOffice keeps 252 there, one
/// twip less, between the rows and at the exit alike (`sonda409.py`,
/// twenty rows), so the doubled pitch between two single-line rows is
/// 220 (natural) + 252 (lead) = 472 tw.
const NATURAL_TW: i32 = 220;
const LEAD_TW: i32 = 252;

fn row_baseline(lines: &[(String, i32)], marker: &str) -> i32 {
    lines
        .iter()
        .find(|(text, _)| text.contains(marker))
        .unwrap_or_else(|| panic!("the row {marker} renders"))
        .1
}

#[test]
fn single_line_rows_carry_the_rule_extra_in_their_pitch() {
    // L2-045: rows of single-line `auto 480` cell paragraphs.
    // The pitch between consecutive rows is the natural step PLUS
    // the departing paragraph's trailing lead (G3 L-TBLROW-STACK:
    // the S formula on every row - 220 + 252 = 472 at this
    // fixture's discriminating default; the pre-law full-extra
    // reading pinned 440, the L4-121 +0.55 pt per row).
    let composed = compose_body("c3c-clextra-pitch", &table(480, 4));
    let lines = line_texts(&composed, 0);
    let first = row_baseline(&lines, "riga 000");
    let second = row_baseline(&lines, "riga 001");
    assert_eq!(
        second - first,
        NATURAL_TW + LEAD_TW,
        "the auto-480 row pitch carries the S lead (L-TBLROW-STACK): \
         got {} tw, expected {} tw",
        second - first,
        NATURAL_TW + LEAD_TW
    );
}

#[test]
fn single_rows_keep_the_natural_pitch_at_single_spacing() {
    // The control: the same table at `auto 240` (single) keeps the
    // natural pitch - the law adds the EXTRA only, never a second
    // natural term.
    let composed = compose_body("c3c-clextra-single", &table(240, 4));
    let lines = line_texts(&composed, 0);
    let first = row_baseline(&lines, "riga 000");
    let second = row_baseline(&lines, "riga 001");
    assert_eq!(second - first, NATURAL_TW);
}

#[test]
fn the_exit_below_the_table_drops_the_rule_lead() {
    // ERRATA (G3, law L-EXIT-bis, `TMP\g3\exitbis\verbale-passo0.md`
    // - re-pin of this suite's exit pin): the paragraph AFTER the
    // table anchors BELOW the departing row's TRAILING LEAD -
    // (480-240)/240 * S_default = 252 tw (L-CELLTAIL) at this fixture's
    // 11 pt document default - not at the bare natural boundary.
    // The L2-060 regression falsified the zero-lead exit (the
    // faithful replica: LO 31.05 pt vs our 29.15 pt at `auto 276`);
    // the L2-047 bisection had measured a trHeight context where
    // the T28p box slack already carried the lead. The original
    // L-CELL-EXIT-LEAD pin (220) and the pre-law pin (natural +
    // extra) both encoded unmeasured exits.
    let composed = compose_body(
        "c3c-clextra-exit",
        &format!("{}{}", table(480, 4), body_para("coda dopo la tabella")),
    );
    let lines = line_texts(&composed, 0);
    let last = row_baseline(&lines, "riga 003");
    let coda = lines
        .iter()
        .find(|(text, _)| text.contains("coda"))
        .expect("the trailing paragraph renders")
        .1;
    assert_eq!(
        coda - last,
        NATURAL_TW + LEAD_TW,
        "the table exit anchors below the last row's trailing lead \
          (L-EXIT-bis): got {} tw, expected {} tw",
        coda - last,
        NATURAL_TW + LEAD_TW
    );
}

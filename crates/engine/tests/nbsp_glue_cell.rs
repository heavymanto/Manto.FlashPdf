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

//! L1 tests of the NBSP glue law inside a table cell (L-NBSPGLUE, G3
//! batch 12; ratifica differita).
//!
//! The portator's shape (verbale `TMP\g3\nbspglue\verbale.md`
//! sections 3 and 6, probe6 A): the law is identical in the body and
//! in table cells - the real in-table carriers are the L4-121
//! supply-table codes ("CCATACATCT\u{a0} ",
//! "GGATTGAA\u{a0}\u{a0}  ", "CTGACCC\u{a0}\u{a0}\u{a0}\u{a0} "),
//! mono-word break shapes whose ghost line adds one pitch to the
//! cell stack. The hermetic fixture below uses the multi-word break
//! shape ("The quick brown fox.\u{a0} ") so both effects - the
//! structural break and the ghost - land in one cell.
//!
//! Census: certified-128 ZERO NBSP - the byte gate is immune by
//! construction.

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
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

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

fn para(text: &str) -> String {
    format!("<w:p>{}</w:p>", run(text))
}

fn cell(width: u32, paragraphs: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>"#,
            r#"<w:vAlign w:val="center"/></w:tcPr>{}</w:tc>"#,
        ),
        width, paragraphs
    )
}

fn table(grid: &[i32], rows: &str) -> String {
    let cols: String = grid
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid>{}</w:tblGrid>{}</w:tbl>"#,
        ),
        cols, rows
    )
}

fn fixture(dir: &TempDir, body: &str) -> engine::Composed {
    // The probe face plus the NBSP at the space's advance (the
    // formcheck convention) and the period (the probe face maps
    // letters and space only - an unmapped glyph advances 0): 11 pt
    // letters at 110 tw, spaces and NBSPs at 55 tw.
    dir.write(
        "Probe.ttf",
        &ttf(&FaceSpec::probe()
            .with_glyph('\u{a0}', 250)
            .with_glyph('.', 500)),
    );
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

/// The break shape in a cell, hermetic: a 2400 tw column (box 2400 -
/// 216 = 2184 tw = 109.2 pt after the cell margins), the probe face
/// at 11 pt (letter 110 tw, space and NBSP 55 tw), "The quick brown
/// fox.\u{a0} " (104.5 pt - it fits the box whole, so today the cell
/// renders ONE line). The law breaks before "fox." and ghosts the
/// trailing space: THREE lines, the stack one pitch taller.
#[test]
fn a_cell_nbsp_tail_breaks_and_ghosts_the_golden_lines() {
    let dir = TempDir::new("nbspglue-cell");
    let carrier = cell(2400, &para("The quick brown fox.\u{a0} "));
    // The same row's benign cell: the pin - a tail closing with NBSP
    // must not move.
    let pin = cell(2400, &para("The quick brown fox.\u{a0}"));
    let body = table(&[2400, 2400], &format!("<w:tr>{}{}</w:tr>", carrier, pin));
    let composed = fixture(&dir, &body);
    assert_eq!(composed.tables.len(), 1);
    let table = &composed.tables[0];

    // The carrier cell: "The quick brown" / "fox.\u{a0}" / the ghost
    // space - three lines (today: one, everything inline).
    let carrier = &table.rows[0].cells[0].paragraphs[0];
    assert_eq!(carrier.flow_lines.len(), 3, "break + ghost line");
    assert_eq!(carrier.lines.len(), 3);
    assert_eq!(
        carrier.lines[0].glyphs.len(),
        15,
        "\"The quick brown\" (the two inner spaces stay, the breaking one hangs)"
    );
    assert!(
        (carrier.lines[0].width_pt - 77.0).abs() < 1e-9,
        "13 letters at 5.5 pt, got {}",
        carrier.lines[0].width_pt
    );
    assert_eq!(
        carrier.lines[1].glyphs.len(),
        5,
        "\"fox.\" plus the glued NBSP"
    );
    assert!(
        (carrier.lines[1].width_pt - 24.75).abs() < 1e-9,
        "4 letters plus the NBSP at 2.75 pt, got {}",
        carrier.lines[1].width_pt
    );
    assert_eq!(carrier.lines[2].glyphs.len(), 1, "the ghost space");
    assert!(
        (carrier.lines[2].width_pt - 2.75).abs() < 1e-9,
        "the ghost carries the space advance, got {}",
        carrier.lines[2].width_pt
    );

    // The stack: A 176 + step 220 x 2 + D 44 = 660 tw (today 220 -
    // one line; the L4-121 supply rows grew exactly this pitch).
    assert_eq!(table.rows[0].height_tw, 660);

    // The pin cell: the NBSP-closing tail stays inline - one line,
    // the ordinary stack.
    let pin = &table.rows[0].cells[1].paragraphs[0];
    assert_eq!(pin.flow_lines.len(), 1);
    assert_eq!(
        pin.lines[0].glyphs.len(),
        21,
        "everything inline, NBSP kept"
    );
    assert!((pin.lines[0].width_pt - 104.5).abs() < 1e-9);
}

/// The mono-word ghost shape in a cell (the L4-121 supply codes): no
/// opportunity before the word, so only the ghost line is added -
/// two lines, one pitch taller than today.
#[test]
fn a_cell_mono_word_nbsp_tail_ghosts_without_break() {
    let dir = TempDir::new("nbspglue-cell-mono");
    let body = table(
        &[2400],
        &format!("<w:tr>{}</w:tr>", cell(2400, &para("CCATACATCT\u{a0} "))),
    );
    let composed = fixture(&dir, &body);
    let table = &composed.tables[0];
    let paragraph = &table.rows[0].cells[0].paragraphs[0];
    assert_eq!(
        paragraph.flow_lines.len(),
        2,
        "the word line plus the ghost"
    );
    assert_eq!(
        paragraph.lines[0].glyphs.len(),
        11,
        "the code plus the glued NBSP"
    );
    assert_eq!(paragraph.lines[1].glyphs.len(), 1, "the ghost space");
    assert_eq!(table.rows[0].height_tw, 440, "A 176 + step 220 + D 44");
}

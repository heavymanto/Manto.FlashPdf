// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the space-run hang law inside a table cell (G3 causa
//! L4-145; ratifica differita).
//!
//! The portator's shape (verbale `TMP\g3\hdranchor\verbale-passo0.md`
//! section 2): the multi-line header row of L4-145 p1 carries cells
//! whose single paragraph ends a wrap inside a manual Word space run
//! ("Group size<15 spaces>(mean or range)"). The phantom space-only
//! line the engine emitted inflated the cell stack by one line
//! pitch: the row grew 11 pt, every vAlign-center cell of the row
//! slid 5.5 pt (half the growth, the T28f arithmetic - correct) and
//! the vAlign-bottom cell plus the whole table below cascaded +11.
//! The line the run closed also packed the run's fitting spaces
//! into its width, shifting the centered lines left (the measured
//! dx -9.10 pt of "structure," and "size").
//!
//! Census of immunity (`census_spacerun.txt`): zero mid or leading
//! space runs across the certified 128 - the byte gate is immune by
//! construction. The trailing-run facet (paragraph end) is deferred
//! (f-03 carries the one certified trailing paragraph; a deliberate
//! re-freeze the brief forbids).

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

/// The header-cell wrap of the portator, hermetic: a 1000 tw column
/// (box 1784 - 1000 = 784 tw after the 216 tw cell margins), the
/// probe face at 11 pt (letter 110 tw, space 55 tw), "aa" + 12
/// spaces + "bb cc". The run's fitting prefix ("aa" + 10 spaces =
/// 770 tw) enters the box but the run with "bb" (825 tw) does not:
/// the break lands on the run and the whole run hangs.
#[test]
fn a_header_cell_run_break_composes_the_golden_lines() {
    let dir = TempDir::new("spacerun-header");
    let header = cell(1000, &para(&format!("aa{}bb cc", " ".repeat(12))));
    // The same row's no-run cell: the pin - an ordinary single-space
    // wrap whose lines must not move with the fix.
    let plain = cell(1000, &para("aa bb cc dd"));
    let body = table(&[1000, 1000], &format!("<w:tr>{}{}</w:tr>", header, plain));
    let composed = fixture(&dir, &body);
    assert_eq!(composed.tables.len(), 1);
    let table = &composed.tables[0];

    // The header cell: "aa" then "bb cc" - the run consumed, no
    // phantom space-only line (today: "aa"+10 spaces / one-space
    // phantom / "bb cc", three lines).
    let header = &table.rows[0].cells[0].paragraphs[0];
    assert_eq!(header.flow_lines.len(), 2, "no phantom line");
    assert_eq!(header.lines.len(), 2);
    assert_eq!(header.lines[0].glyphs.len(), 2, "the line is just \"aa\"");
    assert!(
        (header.lines[0].width_pt - 11.0).abs() < 1e-9,
        "the run's spaces stay out of the width, got {}",
        header.lines[0].width_pt
    );
    assert_eq!(header.lines[1].glyphs.len(), 5, "\"bb cc\" with its space");

    // The row height: two lines, A 176 + step 220 + D 44 = 440 tw
    // (today 660 - the phantom's extra pitch, the portator's +11).
    assert_eq!(table.rows[0].height_tw, 440);

    // The pin cell: the ordinary wrap is untouched - "aa bb cc"
    // (770 tw) then "dd".
    let plain = &table.rows[0].cells[1].paragraphs[0];
    assert_eq!(plain.flow_lines.len(), 2);
    assert_eq!(plain.lines[0].glyphs.len(), 8, "\"aa bb cc\"");
    assert!(
        (plain.lines[0].width_pt - 38.5).abs() < 1e-9,
        "6 letters + 2 spaces at 5.5/2.75 pt, got {}",
        plain.lines[0].width_pt
    );
    assert_eq!(plain.lines[1].glyphs.len(), 2, "\"dd\"");
}

/// The single-run degenerate pin: one space at the cell's break -
/// the R-03 "breaking space excluded" wrap must not move.
#[test]
fn a_cell_single_space_break_stays_ordinary() {
    let dir = TempDir::new("spacerun-ordinary");
    let body = table(
        &[1000],
        &format!("<w:tr>{}</w:tr>", cell(1000, &para("aa bb cc dd"))),
    );
    let composed = fixture(&dir, &body);
    let table = &composed.tables[0];
    let paragraph = &table.rows[0].cells[0].paragraphs[0];
    assert_eq!(paragraph.flow_lines.len(), 2);
    assert_eq!(paragraph.lines[0].glyphs.len(), 8);
    assert!((paragraph.lines[0].width_pt - 38.5).abs() < 1e-9);
    assert_eq!(table.rows[0].height_tw, 440);
}

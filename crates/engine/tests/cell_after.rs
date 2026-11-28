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

//! L1 tests of the cell's trailing `spacing_after` (T31i-c-1, law
//! L-CELL-AFTER; ratifica differita): the natural row height of a
//! table cell includes the LAST paragraph's `w:spacing w:after`,
//! like its leading `before` (the T28s-bis law L-BEFORE 2 twin).
//! The black-box evidence is the transition table of the real
//! 2608.30231v1 (the paper of the ADV1 series): the Compact style
//! carries before/after 36 tw each and LibreOffice renders the
//! data rows at an 18.1 pt pitch = 1.8 + 13.8 (the math zone room)
//! + 1.8 (the after) + 0.7 (the fallback-face room, a separate
//! law), while the engine dropped the after and rendered 15.6 pt
//! (`TMP\t31\t31i\verbale-t31ib.md`, the compact0/compact200 probes
//! isolated the components: pitch = room + before + after).
//!
//! Census of immunity: zero cell paragraphs with a nonzero after
//! across the 38 table-bearing corpus documents
//! (`census_cell_after.py`) - the byte gate is immune by
//! construction.
//!
//! RED stage: runtime - the current `cell_height` returns
//! ascent + before + ... + descent with no trailing after.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the images suite (Probe 11 pt: A = 176,
/// D = 44, single = 220 tw).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    )
}

/// One one-cell table whose cell carries the given paragraph XML.
fn one_cell_table(paragraph_xml: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        paragraph_xml
    )
}

/// One text run at the default face.
fn run(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

fn fixture(dir: &TempDir, table: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(table)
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
fn the_row_height_includes_the_trailing_after() {
    // One paragraph, before 100, after 200: the natural row height
    // is A 176 + before 100 + D 44 + after 200 = 520 tw.
    let dir = TempDir::new("cell-after-1");
    let paragraph = format!(
        r#"<w:p><w:pPr><w:spacing w:before="100" w:after="200"/></w:pPr>{}</w:p>"#,
        run("cell")
    );
    let composed = fixture(&dir, &one_cell_table(&paragraph));
    assert_eq!(composed.tables.len(), 1);
    assert_eq!(
        composed.tables[0].rows[0].height_tw,
        520,
        "A 176 + before 100 + D 44 + after 200"
    );
}

#[test]
fn multi_paragraph_cell_counts_only_the_last_after() {
    // Two paragraphs: P1 after 50, P2 after 250. The mid boundary
    // already collapses (max(50, 0)); the LAST after lands in the
    // height: A 176 + (D 44 + A 176 + max(50, 0)) + D 44 + 250
    // = 740 tw.
    let dir = TempDir::new("cell-after-2");
    let paragraph1 = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="50"/></w:pPr>{}</w:p>"#,
        run("one")
    );
    let paragraph2 = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="250"/></w:pPr>{}</w:p>"#,
        run("two")
    );
    let composed = fixture(
        &dir,
        &one_cell_table(&(paragraph1.clone() + &paragraph2)),
    );
    assert_eq!(
        composed.tables[0].rows[0].height_tw,
        740,
        "A 176 + boundary (44 + 176 + 50) + D 44 + the last after 250"
    );
}

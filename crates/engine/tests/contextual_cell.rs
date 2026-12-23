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

//! L1 tests of the contextualSpacing law inside table cells (law
//! L-CELL-CONTEXT, slot8 verbale `WT\slot8\verbale-blank-page.md`): the
//! T16a boundary rule (the `after` of a same-style paragraph carrying
//! `w:contextualSpacing` dies at the boundary) holds in the body and
//! must hold in a cell. The cell walk (`cell_height`) joins the
//! paragraph boundary with `max(after, before)` and never reads the
//! flag, so the row keeps a term LibreOffice drops: on the L5-209
//! golden the three same-style boundaries of the "Explications" cell
//! each carry the 120-twip `after` of TableContentsSmall (+6.0 pt).
//!
//! Fixture arithmetic (probe face 11 pt: A = 176, D = 44, single 220):
//! two paragraphs in one cell, first after 40. Without suppression the
//! boundary is D 44 + A 176 + 40 = 260 after the first line; with the
//! flag on both paragraphs the after dies: 44 + 176 = 220.
//! Row height = A 176 + 44 + 176 + boundary + D 44 + trailing after 0.
//! Expected 440 with the law, 480 today.
//!
//! RED stage: runtime - the cell boundary keeps the 40-twip after.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the cell suites with the T16a flag on the
/// `Ctx` style and none on `Other`.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Ctx">"#,
            r#"<w:name w:val="Ctx"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:contextualSpacing/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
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
fn same_style_contextual_boundary_drops_the_cell_after() {
    // Two Ctx paragraphs, first after 40: the flag kills the boundary
    // after, so the row is 176 + 44 + 176 + 44 = 440 tw, not 480.
    let dir = TempDir::new("cell-contextual-1");
    let first = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Ctx"/><w:spacing w:after="40"/></w:pPr>{}</w:p>"#,
        run("one")
    );
    let second = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Ctx"/><w:spacing w:after="0"/></w:pPr>{}</w:p>"#,
        run("two")
    );
    let composed = fixture(&dir, &one_cell_table(&(first + &second)));
    assert_eq!(composed.tables.len(), 1);
    assert_eq!(
        composed.tables[0].rows[0].height_tw, 440,
        "A 176 + D 44 + A 176 + D 44; the same-style contextual boundary drops the after 40"
    );
}

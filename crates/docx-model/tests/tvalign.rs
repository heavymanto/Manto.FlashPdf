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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the cell vertical alignment in the parser (task T28f,
//! campaign DOCK-ADV/T28 = G3 real/, I-02 amendment - ratifica
//! differita alla revisione di serie). The laws come from the T28f
//! passo 0 black-box probes on the golden master
//! (`TMP\t28\t28f\passo0\verbale-passo0.md`):
//!
//! - **VF4**: `w:vAlign w:val="center"/"bottom"` enters the
//!   vocabulary (DOCK-ADV: 112 cells, all `center`; corpus and
//!   campaign carry zero - the certified gates are immune by
//!   construction); an explicit `top` is a no-op (the default);
//!   an unknown value keeps the honest `Feature::Table` reason and
//!   behaves as Top.
//!
//! RED stage: compile-time - the `VAlign` type and the
//! `TableCell.v_align` field do not exist yet (the parser's
//! `w:tcPr` fall-through notes `Feature::Table` for `w:vAlign`).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Feature, VAlign};
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full single-section
/// document.
fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The unsupported features, for assertions.
fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

/// The first body block as a table, or panic.
fn first_table(document: &Document) -> &docx_model::Table {
    let Block::Table(table) = &document.sections[0].body[0] else {
        panic!("the first body block is not a table");
    };
    table
}

/// The measured vocabulary table prologue (the tables.rs fixture).
const TABLE_PR: &str = r#"<w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr>"#;

/// A two-column grid, as the laundered corpus writes it.
const TABLE_GRID: &str = r#"<w:tblGrid><w:gridCol w:w="4675"/><w:gridCol w:w="4675"/></w:tblGrid>"#;

/// One cell carrying a `w:vAlign` of the given value.
fn valign_cell(val: &str) -> String {
    format!(r#"<w:tc><w:tcPr><w:vAlign w:val="{val}"/></w:tcPr><w:p/></w:tc>"#)
}

/// One plain cell (no `w:tcPr`).
fn plain_cell() -> &'static str {
    r#"<w:tc><w:p/></w:tc>"#
}

#[test]
fn valign_parses_center_and_bottom() {
    // VF4: the measured values enter the typed vocabulary.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr>{}{}</w:tr></w:tbl>"#,
        valign_cell("center"),
        valign_cell("bottom")
    ));
    let table = first_table(&document);
    assert_eq!(table.rows[0].cells[0].v_align, VAlign::Center);
    assert_eq!(table.rows[0].cells[1].v_align, VAlign::Bottom);
}

#[test]
fn valign_default_is_top_and_an_explicit_top_is_a_noop() {
    // VF4: Top is the default; declaring it explicitly changes
    // nothing.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr>{}{}</w:tr></w:tbl>"#,
        plain_cell(),
        valign_cell("top")
    ));
    let table = first_table(&document);
    assert_eq!(table.rows[0].cells[0].v_align, VAlign::Top);
    assert_eq!(table.rows[0].cells[1].v_align, VAlign::Top);
}

#[test]
fn valign_is_inside_the_vocabulary() {
    // VF4: a `w:vAlign` cell notes NOTHING - the honest gate the
    // parser kept until T28f discharges here (the DOCK-ADV acts
    // carry 112 such cells).
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr>{}{}</w:tr></w:tbl>"#,
        valign_cell("center"),
        plain_cell()
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "a vAlign cell is inside the vocabulary, got {:?}",
        features(&document)
    );
}

#[test]
fn unknown_valign_value_stays_honest() {
    // VF4: an unknown value keeps the honest reason and behaves as
    // Top (the structure still parses).
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr>{}{}</w:tr></w:tbl>"#,
        valign_cell("middle"),
        plain_cell()
    ));
    assert!(
        features(&document).contains(&&Feature::Table),
        "an unknown vAlign value stays honest"
    );
    let table = first_table(&document);
    assert_eq!(table.rows[0].cells[0].v_align, VAlign::Top);
}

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

//! L1 tests of the cell-level borders and margins (task T28k,
//! DOCK-ADV series, I-02 amendment - ratifica differita alla
//! revisione di serie): `w:tcBorders` (four sides) and `w:tcMar`
//! (per side) enter the cell vocabulary. The laws come from the
//! T28k passo 0 probes (`TMP\t28\t28k\passo0\verbale-passo0.md`),
//! black-box on the golden master.
//!
//! RED stage: compile-time - the `TableCell.borders` and
//! `TableCell.cell_margins` fields do not exist yet.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{BorderStyle, Document, Feature};
use mantoconvert_units::Twips;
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

/// The first cell of the first table.
fn first_cell(document: &Document) -> &docx_model::TableCell {
    let docx_model::Block::Table(table) = &document.sections[0].body[0] else {
        panic!("the first body block is not a table");
    };
    &table.rows[0].cells[0]
}

/// A one-cell fixed-layout table whose cell carries the raw `tcPr`
/// properties under test.
fn tbl(tcpr: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4675"/><w:gridCol w:w="4675"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/>{}</w:tcPr><w:p/></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#,
        ),
        tcpr
    )
}

/// The four measured sides, as DOCK-ADV writes them (single sz=4).
fn tcborders_full() -> &'static str {
    concat!(
        r#"<w:tcBorders>"#,
        r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
        r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
        r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
        r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
        r#"</w:tcBorders>"#,
    )
}

#[test]
fn tcborders_populate_the_cell() {
    // Law L1: the declared sides fill the cell verbatim and the
    // tcPr note is gone (the ATT2 floating shape carries exactly
    // this set).
    let document = parse_body(&tbl(tcborders_full()));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "the cell borders are inside the vocabulary, got {:?}",
        features(&document)
    );
    let cell = first_cell(&document);
    for side in [
        &cell.borders.top,
        &cell.borders.left,
        &cell.borders.bottom,
        &cell.borders.right,
    ] {
        let border = side.as_ref().expect("the side is declared");
        assert_eq!(border.style, BorderStyle::Single);
        assert_eq!(border.size_eighths, 4);
        assert_eq!(border.color, Some(docx_model::Color { r: 0, g: 0, b: 0 }));
    }
}

#[test]
fn tcborders_nil_is_a_value() {
    // Law L2: a declared `nil` is a value (it suppresses at
    // resolution time), not an absence.
    let document = parse_body(&tbl(
        r#"<w:tcBorders><w:top w:val="nil" w:space="0" w:color="auto"/></w:tcBorders>"#,
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "nil borders are inside the vocabulary, got {:?}",
        features(&document)
    );
    let cell = first_cell(&document);
    let top = cell.borders.top.as_ref().expect("the side is declared");
    assert_eq!(top.style, BorderStyle::Nil);
    assert!(cell.borders.left.is_none());
    assert!(cell.borders.bottom.is_none());
    assert!(cell.borders.right.is_none());
}

#[test]
fn tcborders_sides_are_independent() {
    // Law L1: only the declared sides appear (the REN3 shape:
    // left only).
    let document = parse_body(&tbl(
        r#"<w:tcBorders><w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders>"#,
    ));
    let cell = first_cell(&document);
    assert!(cell.borders.left.is_some());
    assert!(cell.borders.top.is_none());
    assert!(cell.borders.bottom.is_none());
    assert!(cell.borders.right.is_none());
}

#[test]
fn tcborders_diagonal_and_inside_stay_out() {
    // The measured vocabulary carries the four orthogonal sides
    // only: `insideH`/`tl2br` keep the honest reason (census:
    // zero instances).
    let document = parse_body(&tbl(
        r#"<w:tcBorders><w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/><w:tl2br w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders>"#,
    ));
    assert!(features(&document).contains(&&Feature::Table));
}

#[test]
fn tcmar_parses_per_side() {
    // Law L5: the declared margins land per side (the DDS1 shape:
    // right 57).
    let document = parse_body(&tbl(
        r#"<w:tcMar><w:right w:w="57" w:type="dxa"/></w:tcMar>"#,
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "a direct tcMar is inside the vocabulary, got {:?}",
        features(&document)
    );
    let cell = first_cell(&document);
    assert_eq!(cell.cell_margins.right, Some(Twips::new(57)));
    assert_eq!(cell.cell_margins.top, None);
    assert_eq!(cell.cell_margins.left, None);
    assert_eq!(cell.cell_margins.bottom, None);
}

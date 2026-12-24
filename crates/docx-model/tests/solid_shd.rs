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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the solid cell shading (G3 batch 1, law L-SOLIDSHD of
//! `TMP\g3\diag-render\verbale.md` §L4): `w:shd w:val="solid"` in
//! `w:tcPr` paints a full rectangle of the `w:color` color (`auto`
//! -> BLACK); the `w:fill` attribute does not participate;
//! `val="clear"` keeps the measured law L6 of T17e (the hex fill).
//!
//! Measured ground (the verbale, L2-025 - the only carrier of the
//! corpus): LibreOffice draws the black bar `re(32.9; 763.0;
//! 537.0 x 46.5)` behind the white-on-black title; we draw nothing
//! (band SSIM 0.037, ink 0.140 vs LO 0.845). The `solid -> clear`
//! mutant makes the bar disappear in LO - the fill attribute never
//! paints under `solid`.
//!
//! RED stage: compile-time E0609 - the `TableCell::solid_shd` field
//! does not exist yet (I-02 amendment); today the parser also keeps
//! the honest `Feature::Table` reason on every non-clear val.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Block, Color, Document, Feature};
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

/// The measured vocabulary table prologue of `tables.rs`.
const TABLE_PR: &str = r#"<w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr>"#;

/// A two-column grid, as the laundered corpus writes it.
const TABLE_GRID: &str = r#"<w:tblGrid><w:gridCol w:w="4675"/><w:gridCol w:w="4675"/></w:tblGrid>"#;

const BLACK: Color = Color { r: 0, g: 0, b: 0 };
const RED: Color = Color {
    r: 0xFF,
    g: 0x00,
    b: 0x00,
};
const YELLOW: Color = Color {
    r: 0xFF,
    g: 0xFF,
    b: 0x00,
};

#[test]
fn solid_shd_reads_the_color_and_ignores_the_fill() {
    // Law L-SOLIDSHD: `val="solid"` paints the `w:color` color -
    // `auto` is BLACK (the L2-025 bar behind the white title) - and
    // the `w:fill` attribute never participates (the `solid ->
    // clear` mutant keeps only the yellow fills in LO). The honest
    // `Feature::Table` reason of the non-clear val discharges.
    let document = parse_body(&format!(
        concat!(
            r#"<w:tbl>{}{}"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/>"#,
            r#"<w:shd w:val="solid" w:color="auto" w:fill="FFFF00"/>"#,
            r#"</w:tcPr><w:p><w:r><w:t>Cella uno</w:t></w:r></w:p></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:t>Cella due</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        ),
        TABLE_PR, TABLE_GRID,
    ));

    let table = first_table(&document);
    let cells = &table.rows[0].cells;
    assert_eq!(
        cells[0].solid_shd,
        Some(BLACK),
        "solid + auto color paints black (the L2-025 law)"
    );
    assert_eq!(
        cells[0].shd, None,
        "the w:fill attribute does not participate under solid"
    );
    assert_eq!(cells[1].solid_shd, None);
    assert_eq!(cells[1].shd, None);
    assert!(
        features(&document).is_empty(),
        "the solid shading is in the vocabulary: no honest reason"
    );
}

#[test]
fn explicit_solid_color_parses_and_clear_keeps_the_fill_law() {
    // An explicit `w:color` paints that color; `val="clear"` keeps
    // the measured law L6 of T17e unchanged (the hex fill renders,
    // no solid fill) - the regression pin for the existing behavior.
    let document = parse_body(&format!(
        concat!(
            r#"<w:tbl>{}{}"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/>"#,
            r#"<w:shd w:val="solid" w:color="FF0000" w:fill="FFFF00"/>"#,
            r#"</w:tcPr><w:p><w:r><w:t>Cella uno</w:t></w:r></w:p></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="FFFF00"/>"#,
            r#"</w:tcPr><w:p><w:r><w:t>Cella due</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        ),
        TABLE_PR, TABLE_GRID,
    ));

    let table = first_table(&document);
    let cells = &table.rows[0].cells;
    assert_eq!(
        cells[0].solid_shd,
        Some(RED),
        "the explicit w:color paints red, not the yellow fill"
    );
    assert_eq!(cells[0].shd, None);
    assert_eq!(
        cells[1].solid_shd, None,
        "clear never produces a solid fill"
    );
    assert_eq!(
        cells[1].shd,
        Some(YELLOW),
        "clear + hex fill keeps the law L6 fill (T17e pin)"
    );
    assert!(
        features(&document).is_empty(),
        "both vals are in the vocabulary: no honest reason"
    );
}

/// The background of a cell with the given `w:shd` attributes.
fn shaded(attributes: &str) -> Option<Color> {
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:tcPr><w:shd {attributes}/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        features(&document).is_empty(),
        "{attributes} is in the vocabulary"
    );
    first_table(&document).rows[0].cells[0].shd
}

#[test]
fn a_shading_pattern_blends_its_color_with_the_fill() {
    // Law L-SHDPCT (R-35): the pattern becomes a flat color. `auto` is
    // black for the pattern and white for the fill.
    let blend = |r: u8, g: u8, b: u8| Some(Color { r, g, b });
    for (val, color, fill, expected) in [
        ("pct10", "auto", "FFFFFF", blend(0xE5, 0xE5, 0xE5)),
        ("pct10", "auto", "auto", blend(0xE5, 0xE5, 0xE5)),
        ("pct12", "auto", "auto", blend(0xDF, 0xDF, 0xDF)),
        ("pct25", "000080", "FFFF00", blend(0xBF, 0xBF, 0x20)),
        ("pct37", "auto", "auto", blend(0x9F, 0x9F, 0x9F)),
        ("pct62", "auto", "auto", blend(0x5F, 0x5F, 0x5F)),
        ("pct87", "C0C0C0", "auto", blend(0xC7, 0xC7, 0xC7)),
        ("horzStripe", "auto", "auto", blend(0xAA, 0xAA, 0xAA)),
        ("diagCross", "C0C0C0", "auto", blend(0xEA, 0xEA, 0xEA)),
    ] {
        let attributes = format!(r#"w:val="{val}" w:color="{color}" w:fill="{fill}""#);
        assert_eq!(shaded(&attributes), expected, "{attributes}");
    }
}

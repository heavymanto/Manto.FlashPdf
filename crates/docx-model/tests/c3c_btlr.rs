// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, law L-BTLR, stage 1 - the parser, `TMP\g3\verbale-
//! c3c-l5219.md`): the cell's `w:textDirection` enters the
//! vocabulary.
//!
//! The measured golden (L5-219 and the 6-doc family, 158
//! instances - all `btLr`): LibreOffice renders the cell's text
//! ROTATED 90 degrees counterclockwise (the baseline running
//! bottom-to-top, the line advance left-to-right, one Tm `[0 1
//! -1 0 e f]` per glyph - the probe `c3c_btlr_probe.py`). Corpus
//! and campaign carry zero instances: the certified gates are
//! immune by construction.
//!
//! - **L-BTLR (parse)**: `w:textDirection w:val="btLr"` enters
//!   the vocabulary (`BottomToTop`); `lrTb` is the plain default
//!   (None); every other value keeps the honest `Feature::Table`
//!   reason and reads as none.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Feature, TextDirection};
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

/// One one-cell table whose tcPr carries the given
/// `w:textDirection` value.
fn cell_table(direction: &str) -> Document {
    parse_body(&format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
            r#"<w:textDirection w:val="{}"/></w:tcPr>"#,
            r#"<w:p/></w:tc></w:tr></w:tbl>"#,
        ),
        direction,
    ))
}

#[test]
fn btlr_enters_the_cell_vocabulary() {
    // L-BTLR: the vertical header cell of L5-219 declares
    // `btLr` - the vocabulary carries it.
    let document = cell_table("btLr");
    let table = first_table(&document);
    assert_eq!(
        table.rows[0].cells[0].text_direction,
        Some(TextDirection::BottomToTop),
        "the btLr declaration enters the vocabulary"
    );
    assert!(
        !features(&document).contains(&&Feature::Table),
        "btLr is no honest reason"
    );
}

#[test]
fn lrtb_is_the_plain_default() {
    // `lrTb` is the normal flow - no direction to carry.
    let document = cell_table("lrTb");
    let table = first_table(&document);
    assert_eq!(table.rows[0].cells[0].text_direction, None);
    assert!(
        !features(&document).contains(&&Feature::Table),
        "lrTb is the default, never a reason"
    );
}

#[test]
fn tbrl_enters_the_cell_vocabulary() {
    // L-TBRL (R-18): the engine turns the text clockwise.
    let document = cell_table("tbRl");
    let table = first_table(&document);
    assert!(table.rows[0].cells[0].text_direction.is_some());
    assert!(!features(&document).contains(&&Feature::Table));
}

#[test]
fn unknown_directions_keep_the_honest_reason() {
    // `tbRlV` and friends stay outside the measured subset - the
    // honest `Feature::Table` reason, reading as none.
    let document = cell_table("tbRlV");
    let table = first_table(&document);
    assert_eq!(table.rows[0].cells[0].text_direction, None);
    assert!(
        features(&document).contains(&&Feature::Table),
        "the unmeasured direction keeps the honest reason"
    );
}

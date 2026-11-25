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

//! L1 tests of the percentage table width (task T28n, DOCK-ADV
//! series - ratifica differita alla revisione di serie). The laws
//! come from the T28n passo 0 probes
//! (`TMP\t28\t28n-passo0\verbale-passo0.md`, black-box on the golden
//! master): the top-level `w:tblW w:type="pct"` is vocabulary - the
//! engine scales the grid to the quantized percentage of the text
//! column (laws W1-W3); a `w:tcW` percentage is INERT under fixed
//! layout (law W4: the grid distributes, like a dxa tcW); a pct
//! width on a NESTED table keeps the honest `Feature::Table` reason
//! (the measured law is top-level only).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Feature, TableWidth};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn first_table(document: &Document) -> &docx_model::Table {
    let Block::Table(table) = &document.sections[0].body[0] else {
        panic!("block 0 is not a table");
    };
    table
}

fn has_table_feature(document: &Document) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|feature| matches!(feature.feature, Feature::Table))
}

#[test]
fn a_top_level_pct_tblw_parses_without_reason() {
    // W1/W2 feed off the raw 50ths value: 4929 crosses the parser
    // verbatim (the quantization belongs to the engine's geometry).
    // The shape is vocabulary at the top level: no honest reason.
    let document = parse_body(
        r#"<w:tbl><w:tblPr><w:tblW w:w="4929" w:type="pct"/><w:tblLayout w:type="fixed"/><w:tblInd w:w="150" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
    );
    assert_eq!(
        first_table(&document).props.width,
        TableWidth::Percent(4929)
    );
    assert!(
        !has_table_feature(&document),
        "a top-level pct tblW is vocabulary, got {:?}",
        document.unsupported_features()
    );
}

#[test]
fn a_pct_tcw_is_inert_vocabulary() {
    // W4: under fixed layout the grid distributes - a percentage
    // cell width crosses like a dxa one (parsed, never a reason).
    let document = parse_body(
        r#"<w:tbl><w:tblPr><w:tblW w:w="10000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="2500" w:type="pct"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcW w:w="2500" w:type="pct"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#,
    );
    let cells = &first_table(&document).rows[0].cells;
    assert_eq!(cells[0].width, TableWidth::Percent(2500));
    assert_eq!(cells[1].width, TableWidth::Percent(2500));
    assert!(
        !has_table_feature(&document),
        "a pct tcW is inert vocabulary, got {:?}",
        document.unsupported_features()
    );
}

#[test]
fn a_nested_pct_tblw_keeps_the_honest_reason() {
    // The measured law is TOP-LEVEL only: a pct width on a table
    // nested inside a cell keeps the honest `Feature::Table` (the
    // nested table composes on its declared grid).
    let document = parse_body(
        r#"<w:tbl><w:tblPr><w:tblW w:w="10000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc><w:tbl><w:tblPr><w:tblW w:w="2500" w:type="pct"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
    );
    let outer = first_table(&document);
    assert_eq!(
        outer.props.width,
        TableWidth::Fixed(mantoconvert_units::Twips::new(10000))
    );
    assert!(
        has_table_feature(&document),
        "a nested pct tblW keeps the honest reason"
    );
}

#[test]
fn a_pct_tblw_without_value_declares_nothing() {
    // A `w:tblW w:type="pct"` without `w:w` declares nothing: Auto,
    // no reason (the value-less shape is inert).
    let document = parse_body(
        r#"<w:tbl><w:tblPr><w:tblW w:type="pct"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
    );
    assert_eq!(first_table(&document).props.width, TableWidth::Auto);
    assert!(!has_table_feature(&document));
}

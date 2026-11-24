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

//! L1 tests of the direct table properties in `w:tblPr` (task T28j,
//! DOCK-ADV series, I-02 amendment - ratifica differita alla
//! revisione di serie): `w:tblBorders`, `w:tblInd` and `w:tblCellMar`
//! enter the vocabulary, `w:tblCaption` is benign. The laws come
//! from the T28j passo 0 probes (`TMP\t28\t28j\passo0\
//! verbale-passo0.md`), black-box on the golden master.
//!
//! RED stage: compile-time - the `TableProps.indent` and
//! `TableProps.cell_margins` fields do not exist yet.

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

/// The first body block as a table, or panic.
fn first_table(document: &Document) -> &docx_model::Table {
    let docx_model::Block::Table(table) = &document.sections[0].body[0] else {
        panic!("the first body block is not a table");
    };
    table
}

/// A one-cell fixed-layout table whose `w:tblPr` carries the raw
/// `extra` properties under test.
fn tbl(extra: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/>{}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4675"/><w:gridCol w:w="4675"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
        ),
        extra
    )
}

/// The six `single sz=6 color=000000` sides, as DOCK-ADV writes
/// them on its data tables.
fn borders_sz6() -> String {
    concat!(
        r#"<w:tblBorders>"#,
        r#"<w:top w:val="single" w:sz="6" w:space="0" w:color="000000"/>"#,
        r#"<w:left w:val="single" w:sz="6" w:space="0" w:color="000000"/>"#,
        r#"<w:bottom w:val="single" w:sz="6" w:space="0" w:color="000000"/>"#,
        r#"<w:right w:val="single" w:sz="6" w:space="0" w:color="000000"/>"#,
        r#"<w:insideH w:val="single" w:sz="6" w:space="0" w:color="000000"/>"#,
        r#"<w:insideV w:val="single" w:sz="6" w:space="0" w:color="000000"/>"#,
        r#"</w:tblBorders>"#,
    )
    .to_string()
}

/// The six `none` sides, as the TableGrid-with-none tables write
/// them.
fn borders_none() -> String {
    concat!(
        r#"<w:tblBorders>"#,
        r#"<w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
        r#"<w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
        r#"<w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
        r#"<w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
        r#"<w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
        r#"<w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
        r#"</w:tblBorders>"#,
    )
    .to_string()
}

#[test]
fn direct_tblborders_populate_the_props() {
    // Law L1 (T28j passo 0): the six declared sides fill
    // `TableProps.borders` verbatim - style, eighths and the
    // explicit hex color - and the tblPr note is gone (the DOCK-ADV
    // data tables carry exactly this set).
    let document = parse_body(&tbl(&borders_sz6()));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "the direct borders are inside the vocabulary, got {:?}",
        features(&document)
    );
    let table = first_table(&document);
    for side in [
        &table.props.borders.top,
        &table.props.borders.bottom,
        &table.props.borders.left,
        &table.props.borders.right,
        &table.props.borders.inside_h,
        &table.props.borders.inside_v,
    ] {
        let border = side.as_ref().expect("the side is declared");
        assert_eq!(border.style, BorderStyle::Single);
        assert_eq!(border.size_eighths, 6);
        assert_eq!(border.color, Some(docx_model::Color { r: 0, g: 0, b: 0 }));
    }
}

#[test]
fn direct_none_borders_parse_as_nil() {
    // Law L1: a declared `none` is a value, not an absence - the
    // side carries `BorderStyle::Nil` and suppresses the chain at
    // resolution time (docx-styles).
    let document = parse_body(&tbl(&borders_none()));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "none borders are inside the vocabulary, got {:?}",
        features(&document)
    );
    let table = first_table(&document);
    for side in [
        &table.props.borders.top,
        &table.props.borders.bottom,
        &table.props.borders.left,
        &table.props.borders.right,
        &table.props.borders.inside_h,
        &table.props.borders.inside_v,
    ] {
        let border = side.as_ref().expect("the side is declared");
        assert_eq!(border.style, BorderStyle::Nil);
    }
}

#[test]
fn direct_borders_sides_are_independent() {
    // Law L1 per-side: only the declared sides appear, the others
    // stay `None` (the chain fills them at resolution time).
    let document = parse_body(&tbl(
        r#"<w:tblBorders><w:top w:val="single" w:sz="12" w:space="0" w:color="auto"/></w:tblBorders>"#,
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "a partial border set is inside the vocabulary, got {:?}",
        features(&document)
    );
    let table = first_table(&document);
    let top = table.props.borders.top.as_ref().expect("top is declared");
    assert_eq!(top.style, BorderStyle::Single);
    assert_eq!(top.size_eighths, 12);
    assert!(table.props.borders.bottom.is_none());
    assert!(table.props.borders.left.is_none());
    assert!(table.props.borders.right.is_none());
    assert!(table.props.borders.inside_h.is_none());
    assert!(table.props.borders.inside_v.is_none());
}

#[test]
fn direct_tbl_ind_parses() {
    // Law L4: the declared indent, dxa, lands in the props for the
    // resolver to fuse (direct wins, wholesale).
    let document = parse_body(&tbl(r#"<w:tblInd w:w="170" w:type="dxa"/>"#));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "a direct dxa tblInd is inside the vocabulary, got {:?}",
        features(&document)
    );
    let table = first_table(&document);
    assert_eq!(table.props.indent, Some(Twips::new(170)));
}

#[test]
fn direct_tbl_cellmar_parses_per_side() {
    // Law L5: the declared cell margins land per side - partial
    // declarations survive (the REN3 shape: left 28, right 57).
    let document = parse_body(&tbl(
        concat!(
            r#"<w:tblCellMar>"#,
            r#"<w:left w:w="28" w:type="dxa"/>"#,
            r#"<w:right w:w="57" w:type="dxa"/>"#,
            r#"</w:tblCellMar>"#,
        ),
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "a direct tblCellMar is inside the vocabulary, got {:?}",
        features(&document)
    );
    let table = first_table(&document);
    assert_eq!(table.props.cell_margins.left, Some(Twips::new(28)));
    assert_eq!(table.props.cell_margins.right, Some(Twips::new(57)));
    assert_eq!(table.props.cell_margins.top, None);
    assert_eq!(table.props.cell_margins.bottom, None);
}

#[test]
fn direct_tbl_caption_is_benign() {
    // Law L6: the caption is inert - counted as skipped, never a
    // reason (the `w:tblLook` pattern).
    let document = parse_body(&tbl(r#"<w:tblCaption w:val="RP_TASSI"/>"#));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "the caption is benign, got {:?}",
        features(&document)
    );
}

#[test]
fn unknown_tblpr_children_keep_the_feature() {
    // The vocabulary gate stays honest: an unmodeled tblPr child
    // (here `w:tblCellSpacing`) still notes `Feature::Table`.
    let document = parse_body(&tbl(r#"<w:tblCellSpacing w:w="20" w:type="dxa"/>"#));
    assert!(features(&document).contains(&&Feature::Table));
}

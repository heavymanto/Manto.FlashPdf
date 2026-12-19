// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3 for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! T28h law L1 (parse): `w:tblpPr` of the nested floating tables
//! (DOCK-ADV series, ratifica differita alla revisione di serie).
//! The measured vocabulary: `vertAnchor` text/paragraph/margin
//! (equivalent on the real documents), `horzAnchor` margin,
//! `tblpY` dxa, the two `fromText` clearances. Everything else -
//! an active `textWrapping` - keeps the honest `Feature::Table`
//! reason (zero instances in the perimeter).
//! T28x-f: an explicit `tblpX` joins the vocabulary - the TOP-LEVEL
//! law shifts the border by it; the NESTED law keeps ignoring it.
//! G3 L-PGFLOAT (8 Dec 2026, diag-geom verbale LEGGE 5): the PAGE
//! anchors join the vocabulary at the BODY TOP LEVEL (measured on
//! the L2-042/L2-052 goldens, `horzAnchor="page"` + `tblpX`, and
//! the L4-141/L4-137/L6-235/L6-242 shapes, `vertAnchor="page"` +
//! `horzAnchor="margin"`); a page anchor NESTED in a cell, in a
//! part, or qualified by `tblpXSpec` stays honest.
//!
//! RED stage: compile-time - the `TableProps.floating` field, the
//! `FloatingTableProps`/`VertAnchor`/`HorzAnchor` vocabulary types
//! do not exist yet.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Document, Feature, HorzAnchor, VertAnchor};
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

/// A one-cell fixed-layout table whose `w:tblPr` carries the
/// given `w:tblpPr`.
fn tbl(tblppr: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/>{}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/>"#,
        ),
        tblppr
    )
}

const DOCK_ADV_TBLPPR: &str = concat!(
    r#"<w:tblpPr w:leftFromText="180" w:rightFromText="180" "#,
    r#"w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="53"/>"#
);

#[test]
fn tblppr_parses_the_measured_vocabulary() {
    let doc = parse_body(&tbl(DOCK_ADV_TBLPPR));
    let floating = first_table(&doc)
        .props
        .floating
        .as_ref()
        .expect("floating props");
    assert_eq!(floating.vert_anchor, VertAnchor::Text);
    assert_eq!(floating.horz_anchor, HorzAnchor::Margin);
    assert_eq!(floating.tblp_x, None);
    assert_eq!(floating.tblp_y, Twips::new(53));
    assert_eq!(floating.left_from_text, Some(Twips::new(180)));
    assert_eq!(floating.right_from_text, Some(Twips::new(180)));
    assert!(features(&doc).is_empty());
}

#[test]
fn tblppr_defaults_when_attributes_are_absent() {
    let doc = parse_body(&tbl(
        r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin"/>"#,
    ));
    let floating = first_table(&doc).props.floating.as_ref().expect("floating");
    assert_eq!(floating.tblp_y, Twips::new(0));
    assert_eq!(floating.left_from_text, None);
    assert_eq!(floating.right_from_text, None);
    assert!(features(&doc).is_empty());
}

#[test]
fn tblppr_without_horz_anchor_floats_at_the_margin() {
    // L-FIX-173-C: an absent `w:horzAnchor` on a body top-level table
    // defaults to the margin (ECMA), so the table floats - the L5-173
    // golden draws its title bar at the margin with the successor's
    // width (474,9 pt), which the parser used to drop into flow.
    let doc = parse_body(&tbl(
        r#"<w:tblpPr w:leftFromText="180" w:rightFromText="180" w:vertAnchor="text" w:tblpX="-289" w:tblpY="-449"/>"#,
    ));
    let floating = first_table(&doc)
        .props
        .floating
        .as_ref()
        .expect("a body tblpPr with no horzAnchor floats");
    assert_eq!(floating.vert_anchor, VertAnchor::Text);
    assert_eq!(floating.horz_anchor, HorzAnchor::Margin);
    assert_eq!(floating.tblp_x, Some(Twips::new(-289)));
    assert_eq!(floating.tblp_y, Twips::new(-449));
    assert!(features(&doc).is_empty(), "no honest reason");
}

#[test]
fn tblppr_paragraph_and_margin_vert_anchors_are_vocabulary() {
    for anchor in ["paragraph", "margin"] {
        let doc = parse_body(&tbl(&format!(
            r#"<w:tblpPr w:vertAnchor="{anchor}" w:horzAnchor="margin" w:tblpY="210"/>"#
        )));
        let floating = first_table(&doc).props.floating.as_ref().expect("floating");
        assert_eq!(floating.tblp_y, Twips::new(210));
        assert!(features(&doc).is_empty());
    }
}

#[test]
fn tblppr_page_anchors_join_the_top_level_vocabulary() {
    // G3 L-PGFLOAT: the page anchors parse at the BODY TOP LEVEL -
    // the L2-042 shape (`vertAnchor="page" horzAnchor="page"` with
    // an explicit `tblpX`, measured on the golden: the border at
    // `tblpX - cellMar` from the PAGE EDGE, the opening at
    // `tblpY` from the PAGE TOP) and the L4-141 shape
    // (`vertAnchor="page" horzAnchor="margin"`, the X keeping the
    // ordinary margin law).
    let doc = parse_body(&tbl(
        r#"<w:tblpPr w:vertAnchor="page" w:horzAnchor="page" w:tblpX="829" w:tblpY="3421"/>"#,
    ));
    let floating = first_table(&doc)
        .props
        .floating
        .as_ref()
        .expect("the page/page anchor floats");
    assert_eq!(floating.vert_anchor, VertAnchor::Page);
    assert_eq!(floating.horz_anchor, HorzAnchor::Page);
    assert_eq!(floating.tblp_x, Some(Twips::new(829)));
    assert_eq!(floating.tblp_y, Twips::new(3421));
    assert!(features(&doc).is_empty(), "no honest reason");

    // The L4-141 shape: the vertical page anchor with the ordinary
    // margin horz anchor.
    let doc = parse_body(&tbl(
        r#"<w:tblpPr w:vertAnchor="page" w:horzAnchor="margin" w:tblpY="1659"/>"#,
    ));
    let floating = first_table(&doc)
        .props
        .floating
        .as_ref()
        .expect("the page/margin anchor floats");
    assert_eq!(floating.vert_anchor, VertAnchor::Page);
    assert_eq!(floating.horz_anchor, HorzAnchor::Margin);
    assert!(features(&doc).is_empty(), "no honest reason");
}

/// The inner table of a one-cell outer table (the nested honesty
/// fixture of L-PGFLOAT).
fn nested_first_table(document: &Document) -> &docx_model::Table {
    let docx_model::Block::Table(outer) = &document.sections[0].body[0] else {
        panic!("the first body block is not a table");
    };
    let docx_model::Block::Table(inner) = &outer.rows[0].cells[0].content[0] else {
        panic!("the first cell block is not a table");
    };
    inner
}

#[test]
fn tblppr_page_anchor_nested_in_a_cell_stays_honest() {
    // G3 L-PGFLOAT: the page anchors are vocabulary at the BODY
    // TOP LEVEL only - a page-anchored table NESTED in a cell keeps
    // the honest `Feature::Table` reason and stays in flow (the
    // T28h nested law was measured on text/paragraph/margin
    // anchors; zero nested page instances in the park).
    let inner =
        tbl(r#"<w:tblpPr w:vertAnchor="page" w:horzAnchor="page" w:tblpX="829" w:tblpY="3421"/>"#);
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>"#,
            r#"{}<w:p/></w:tc></w:tr></w:tbl><w:p/>"#,
        ),
        inner
    );
    let doc = parse_body(&body);
    assert!(nested_first_table(&doc).props.floating.is_none());
    assert!(features(&doc).iter().any(|f| **f == Feature::Table));
}

#[test]
fn tblppr_page_horizontal_anchor_stays_honest() {
    // ERRATA (G3 L-PGFLOAT): the page HORZ anchor without an
    // explicit numeric `tblpX` stays honest - the measured law
    // reads the page-edge origin through `tblpX` only (the L4-142
    // carrier's `tblpXSpec="center"` tables keep the reason).
    let doc = parse_body(&tbl(
        r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="page" w:tblpY="53"/>"#,
    ));
    assert!(first_table(&doc).props.floating.is_none());
    assert!(features(&doc).iter().any(|f| **f == Feature::Table));

    // The `tblpXSpec` qualification stays honest in every shape.
    let doc = parse_body(&tbl(
        r#"<w:tblpPr w:vertAnchor="page" w:horzAnchor="page" w:tblpXSpec="center" w:tblpY="198"/>"#,
    ));
    assert!(first_table(&doc).props.floating.is_none());
    assert!(features(&doc).iter().any(|f| **f == Feature::Table));
}

#[test]
fn tblppr_explicit_tblpx_is_vocabulary() {
    // T28x-f: an explicit `w:tblpX` joins the vocabulary - the
    // TOP-LEVEL law shifts the border left by it (the letter
    // 013749590 probe); the NESTED law keeps ignoring it (T28h).
    let doc = parse_body(&tbl(
        r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="500" w:tblpY="53"/>"#,
    ));
    let floating = first_table(&doc).props.floating.as_ref().expect("floating");
    assert_eq!(floating.tblp_x, Some(Twips::new(500)));
    assert_eq!(floating.tblp_y, Twips::new(53));
    assert!(features(&doc).is_empty());
}

#[test]
fn tblppr_text_wrapping_stays_honest() {
    let doc = parse_body(&tbl(
        r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="53" w:textWrapping="around"/>"#,
    ));
    assert!(first_table(&doc).props.floating.is_none());
    assert!(features(&doc).iter().any(|f| **f == Feature::Table));
}

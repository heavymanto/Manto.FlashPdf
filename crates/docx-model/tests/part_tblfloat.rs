// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the part floating-table law (DOCX-NEW campaign, causa
//! 16 HF-PAGE-TBL, law L-PARTTBLFLOAT): a `w:tblpPr` WITHOUT
//! `w:horzAnchor` whose `w:vertAnchor` is `text` FLOATS inside a
//! header/footer part - it escapes the part's text stack with the
//! measured anchor-text geometry (the engine places its TOP at the
//! anchor paragraph's line top plus `tblpY`, its BORDER at the anchor
//! text left minus the first cell margin plus `tblpX`). The measured
//! probe (`TMP\docx-new\probe_c16_law*.py`, the L3-27 footer): the
//! golden anchors the bar below the footer paragraph while the
//! paragraph itself bottom-anchors alone (the L-FOOTER-AFTER law of
//! causa 15), v7/v11 pin the top (the rows grow below it), v13 the
//! linear `tblpX`, v14 the in-flow contrast (the border at the filo).
//! Without an anchor paragraph the float renders nothing (probe v4).
//!
//! The BODY keeps the causa-16 L-TBLPPR-NOHORZ law (in flow, zero
//! instances); a part `vertAnchor` other than `text` stays in flow
//! (unmeasured, declared lacuna).

mod common;

use common::{W_NS, docx_with_parts, wrap_body};
use docx_model::{Feature, HorzAnchor, VertAnchor, parse};
use ooxml_pkg::Package;

fn parse_part(root: &str, inner: &str) -> docx_model::Document {
    let body = concat!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p>"#,
        r#"<w:sectPr><w:footerReference w:type="default" r:id="rId7"/>"#,
        r#"<w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    );
    let rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId7" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/></Relationships>"#;
    let part = format!(r#"<?xml version="1.0"?><w:{root} xmlns:w="{W_NS}">{inner}</w:{root}>"#);
    let package = Package::from_bytes(&docx_with_parts(
        &wrap_body(body),
        rels,
        &[("word/footer1.xml", &part)],
    ))
    .expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// One fixture table carrying the given `w:tblpPr`.
fn tblp_table(tblppr: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{tblppr}<w:tblW w:w="5000" w:type="pct"/>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="4309"/><w:gridCol w:w="4309"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="2250" w:type="pct"/></w:tcPr>"#,
            r#"<w:p><w:r><w:t>uno</w:t></w:r></w:p></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="2250" w:type="pct"/></w:tcPr>"#,
            r#"<w:p><w:r><w:t>due</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
            r#"<w:p><w:r><w:t>coda</w:t></w:r></w:p>"#,
        ),
        tblppr = tblppr,
    )
}

fn first_table(document: &docx_model::Document) -> &docx_model::Table {
    let part = document
        .header_footer_parts
        .get("word/footer1.xml")
        .expect("the part is parsed");
    part.blocks
        .iter()
        .find_map(|block| match block {
            docx_model::Block::Table(table) => Some(table),
            _ => None,
        })
        .expect("the part carries the table")
}

fn table_reasons(document: &docx_model::Document) -> Vec<&str> {
    document
        .unsupported_features()
        .iter()
        .filter(|found| matches!(found.feature, Feature::Table))
        .map(|found| found.location.as_str())
        .collect()
}

#[test]
fn part_tblppr_without_horzanchor_floats_on_the_text_base() {
    // The L3-27 shape verbatim: vertAnchor="text", tblpY=1, no
    // horzAnchor (the ECMA column default). In a PART the table
    // floats with the anchor-text horizontal base.
    let document = parse_part(
        "ftr",
        &tblp_table(r#"<w:tblpPr w:vertAnchor="text" w:tblpY="1"/>"#),
    );
    let floating = first_table(&document)
        .props
        .floating
        .as_ref()
        .expect("the part table floats");
    assert_eq!(floating.vert_anchor, VertAnchor::Text);
    assert_eq!(floating.horz_anchor, HorzAnchor::AnchorText);
    assert_eq!(floating.tblp_x, None);
    assert_eq!(floating.tblp_y.get(), 1);
    assert!(table_reasons(&document).is_empty(), "no honest reason");
}

#[test]
fn part_tblppr_carries_the_explicit_offsets() {
    // The L4-95 shape (header1): tblpY=-27; a declared tblpX rides
    // along (v13: the border shifts by exactly tblpX).
    let document = parse_part(
        "hdr",
        &tblp_table(r#"<w:tblpPr w:vertAnchor="text" w:tblpX="-176" w:tblpY="-27"/>"#),
    );
    let floating = first_table(&document)
        .props
        .floating
        .as_ref()
        .expect("the part table floats");
    assert_eq!(floating.horz_anchor, HorzAnchor::AnchorText);
    assert_eq!(floating.tblp_x.map(|tw| tw.get()), Some(-176));
    assert_eq!(floating.tblp_y.get(), -27);
}

#[test]
fn part_tblppr_with_a_margin_horzanchor_stays_in_flow() {
    // A declared `horzAnchor="margin"` without a valid vertAnchor is
    // not the part law: the old vocabulary requires both anchors, so
    // the table stays in flow (the honest reason of the pre-16 law
    // when the vertical frame is missing).
    let document = parse_part(
        "ftr",
        &tblp_table(r#"<w:tblpPr w:horzAnchor="margin" w:tblpY="1"/>"#),
    );
    assert!(
        first_table(&document).props.floating.is_none(),
        "a horzAnchor without vertAnchor does not float"
    );
}

#[test]
fn part_tblppr_with_a_non_text_vert_anchor_stays_in_flow() {
    // The measured law covers `vertAnchor="text"` only: the other
    // frames in a part keep the in-flow treatment (declared lacuna,
    // zero instances in the census).
    let document = parse_part(
        "ftr",
        &tblp_table(r#"<w:tblpPr w:vertAnchor="margin" w:tblpY="1"/>"#),
    );
    assert!(
        first_table(&document).props.floating.is_none(),
        "a margin vertAnchor without horzAnchor stays in flow"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the anchor wrap parse law (campaign DOCX-NEW2, cause
//! N2-1 stage A; laws L-W1..L-W6 in
//! `TMP\docx-new2\verbale-n2-1.md`, black-box evidence on the
//! sample-files.com image-document and the synthetic probes
//! S1-S11, no LibreOffice source read):
//!
//! - the four wrap distances live on `wp:anchor` (`distT/B/L/R`,
//!   EMU verbatim - the sample carries distL=114300 = 9 pt on the
//!   right-floated square, distR=114300 on the left-floated
//!   tight, distT/B=72000 on the topAndBottom) and parse into
//!   `AnchorPosition` (L-W1);
//! - `wp:wrapTopAndBottom` parses as data `AnchorWrap::TopAndBottom`
//!   (L-W5: a full-width barrier, not an honest reason at parse);
//! - `wp:wrapTight` with a `wp:wrapPolygon` child parses as
//!   `Tight { polygon: true }` (L-W4: the full-rect polygon wraps
//!   like square on the image rect); without the polygon the wrap
//!   never engages (the probe S3 text runs through) - the flag
//!   carries the distinction;
//! - `wp:wrapThrough` and a `wrapSquare` with a `wrapText` other
//!   than `bothSides` stay honest `AnchorWrap::Other` (declared
//!   out of scope: 3 + 1 instances in the censused corpus).
//!
//! RED stage: compile-time - `AnchorWrap::TopAndBottom`,
//! `AnchorWrap::Tight` and the `AnchorPosition` distance fields do
//! not exist in the vocabulary yet (E0432/E0599).

mod common;

use common::{CONTENT_TYPES, PACKAGE_RELS, wrap_body, zip_bytes};
use docx_model::parse;
use docx_model::{AnchorWrap, RunContent, WrapKind};
use mantoconvert_units::Emu;
use ooxml_pkg::Package;

const WP_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PIC_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";

const IMAGE_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId8" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/></Relationships>"#;

/// One anchored drawing with a caller-chosen wrap element and
/// `wp:anchor` distance attributes (the S2/S9/S10 probe shapes:
/// margin-relative H align, paragraph-relative V offset 0).
fn anchor_with_wrap(wrap_element: &str, dists: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor xmlns:wp="{WP_NS}" behindDoc="0" {dists} simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="margin"><wp:align>right</wp:align></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="1270000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="2" name="Img 2"/>"#,
            r#"{wrap_element}"#,
            r#"<a:graphic xmlns:a="{A_NS}"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic xmlns:pic="{PIC_NS}">"#,
            r#"<pic:nvPicPr><pic:cNvPr id="2" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rId8"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:anchor></w:drawing></w:r>"#,
        ),
        WP_NS = WP_NS,
        A_NS = A_NS,
        PIC_NS = PIC_NS,
        dists = dists,
        wrap_element = wrap_element,
    )
}

fn parse_anchor(inner_run: &str) -> docx_model::Document {
    let types = CONTENT_TYPES.replace(
        "</Types>",
        r#"<Default Extension="png" ContentType="image/png"/></Types>"#,
    );
    let body = wrap_body(&format!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{inner_run}</w:p>"#
    ));
    let package = Package::from_bytes(&zip_bytes(&[
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/_rels/document.xml.rels", IMAGE_RELS.as_bytes()),
        ("word/media/image1.png", b"\x89PNG\r\n\x1a\n-fixture-"),
        ("word/document.xml", body.as_bytes()),
    ]))
    .expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The position of the first run's floating image.
fn floating_position(document: &docx_model::Document) -> &docx_model::AnchorPosition {
    let docx_model::Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    let RunContent::Image(img) = &paragraph.runs[0].content[0] else {
        panic!("expected RunContent::Image");
    };
    let WrapKind::Floating(pos) = &img.wrap else {
        panic!("expected WrapKind::Floating, got {:?}", img.wrap);
    };
    pos
}

#[test]
fn anchor_wrap_distances_parse_verbatim() {
    // L-W1: the four distances live on wp:anchor, EMU verbatim -
    // the sample's square carries distL=114300 (9 pt), the probe
    // S2 shape. The absent attribute is 0 (ECMA default).
    let document = parse_anchor(&anchor_with_wrap(
        r#"<wp:wrapSquare wrapText="bothSides"/>"#,
        r#"distT="72000" distB="72000" distL="114300" distR="0""#,
    ));
    let pos = floating_position(&document);
    assert_eq!(pos.dist_top, Emu::new(72_000));
    assert_eq!(pos.dist_bottom, Emu::new(72_000));
    assert_eq!(pos.dist_left, Emu::new(114_300));
    assert_eq!(pos.dist_right, Emu::new(0));
}

#[test]
fn absent_wrap_distances_default_to_zero() {
    // L-W1: an anchor without the dist attributes (the probe S1)
    // carries zeros - the region is the bare image rect.
    let document = parse_anchor(&anchor_with_wrap(
        r#"<wp:wrapSquare wrapText="bothSides"/>"#,
        r#"distT="0" distB="0" distL="0" distR="0""#,
    ));
    let pos = floating_position(&document);
    assert_eq!(pos.dist_top, Emu::new(0));
    assert_eq!(pos.dist_bottom, Emu::new(0));
    assert_eq!(pos.dist_left, Emu::new(0));
    assert_eq!(pos.dist_right, Emu::new(0));
}

#[test]
fn wrap_top_and_bottom_parses_as_data() {
    // L-W5: wrapTopAndBottom is a barrier the layout will honor
    // (stage C) - the parse carries it as typed data, not as the
    // generic Other.
    let document = parse_anchor(&anchor_with_wrap(
        r#"<wp:wrapTopAndBottom/>"#,
        r#"distT="72000" distB="72000" distL="0" distR="0""#,
    ));
    let pos = floating_position(&document);
    assert_eq!(pos.wrap, AnchorWrap::TopAndBottom);
}

#[test]
fn wrap_tight_with_polygon_parses_wrapping() {
    // L-W4: the sample's tight carries a full-rect wrapPolygon -
    // the wrap engages on the image rect (like square).
    let document = parse_anchor(&anchor_with_wrap(
        concat!(
            r#"<wp:wrapTight wrapText="bothSides"><wp:wrapPolygon edited="0">"#,
            r#"<wp:start x="0" y="0"/><wp:lineTo x="0" y="21600"/>"#,
            r#"<wp:lineTo x="21600" y="21600"/><wp:lineTo x="21600" y="0"/>"#,
            r#"<wp:lineTo x="0" y="0"/></wp:wrapPolygon></wp:wrapTight>"#,
        ),
        r#"distT="0" distB="0" distL="0" distR="114300""#,
    ));
    let pos = floating_position(&document);
    assert_eq!(pos.wrap, AnchorWrap::Tight { polygon: true });
    assert_eq!(pos.dist_right, Emu::new(114_300));
}

#[test]
fn wrap_tight_without_polygon_parses_bare() {
    // L-W4 (probe S3): a tight with no polygon never engages in
    // LibreOffice (the text runs through) - the flag carries the
    // distinction so the composition can skip the wrap.
    let document = parse_anchor(&anchor_with_wrap(
        r#"<wp:wrapTight wrapText="bothSides"/>"#,
        r#"distT="0" distB="0" distL="0" distR="114300""#,
    ));
    let pos = floating_position(&document);
    assert_eq!(pos.wrap, AnchorWrap::Tight { polygon: false });
}

#[test]
fn wrap_through_with_polygon_wraps_like_a_tight_one() {
    // L-WRAPTHROUGH (R-29, `sonda340.py`).
    let document = parse_anchor(&anchor_with_wrap(
        concat!(
            r#"<wp:wrapThrough wrapText="bothSides"><wp:wrapPolygon edited="0">"#,
            r#"<wp:start x="0" y="0"/><wp:lineTo x="0" y="21600"/>"#,
            r#"<wp:lineTo x="21600" y="21600"/><wp:lineTo x="21600" y="0"/>"#,
            r#"<wp:lineTo x="0" y="0"/></wp:wrapPolygon></wp:wrapThrough>"#,
        ),
        r#"distT="0" distB="0" distL="0" distR="114300""#,
    ));
    let pos = floating_position(&document);
    assert_eq!(pos.wrap, AnchorWrap::Tight { polygon: true });
}

#[test]
fn wrap_through_without_polygon_stays_other() {
    // Not measured: the generic Other carrying the raw name.
    let document = parse_anchor(&anchor_with_wrap(
        r#"<wp:wrapThrough wrapText="bothSides"/>"#,
        r#"distT="0" distB="0" distL="0" distR="0""#,
    ));
    let pos = floating_position(&document);
    assert_eq!(pos.wrap, AnchorWrap::Other("wp:wrapThrough".to_string()));
}

#[test]
fn square_with_rare_wraptext_stays_other() {
    // wrapText="largest" (1 instance in the corpus) is out of the
    // measured law (bothSides only): the parse keeps the honest
    // generic Other carrying the element name.
    let document = parse_anchor(&anchor_with_wrap(
        r#"<wp:wrapSquare wrapText="largest"/>"#,
        r#"distT="0" distB="0" distL="0" distR="0""#,
    ));
    let pos = floating_position(&document);
    assert_eq!(pos.wrap, AnchorWrap::Other("wp:wrapSquare".to_string()));
}

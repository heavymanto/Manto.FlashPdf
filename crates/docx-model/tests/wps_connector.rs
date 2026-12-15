// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-CONNECTOR-MAP2 (round 2): a `wps:wsp` connector (preset
//! `straightConnector1`, no `txbxContent`) is a SERVED primitive. The
//! measured law (verbale `TMP\l-connector-map2\verbale.md`, raster
//! 150/300/600 dpi): the ink is the accent1 solid colour
//! (79,129,189), the body is 2.56 pt wide, the triangle head 5.9 pt.
//! The vocabulary carries the segment geometry, the paint and the
//! head; the engine owns the drawing.

mod common;

use common::docx_bytes;
use docx_model::parse;
use docx_model::{Connector, Document, RunContent};
use ooxml_pkg::Package;

const CONNECTOR_WSP: &str = concat!(
    r#"<mc:AlternateContent><mc:Choice Requires="wps"><w:drawing>"#,
    r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
    r#"<wp:simplePos x="0" y="0"/>"#,
    r#"<wp:positionH relativeFrom="column"><wp:posOffset>1000000</wp:posOffset></wp:positionH>"#,
    r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>2000000</wp:posOffset></wp:positionV>"#,
    r#"<wp:extent cx="0" cy="317500"/><wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapNone/>"#,
    r#"<wp:docPr id="1" name="Straight Arrow Connector 1"/><wp:cNvGraphicFramePr/>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
    r#"<wps:wsp><wps:cNvCnPr/>"#,
    r#"<wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="317500"/></a:xfrm>"#,
    r#"<a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom>"#,
    r#"<a:ln w="32512"><a:solidFill><a:srgbClr val="4F81BD"/></a:solidFill>"#,
    r#"<a:tailEnd type="triangle"/></a:ln></wps:spPr><wps:bodyPr/></wps:wsp>"#,
    r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice></mc:AlternateContent>"#,
);

fn document_with(shape: &str) -> Document {
    let xml = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="{}""#,
            r#" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
            r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
            r#"<w:body><w:p><w:r>{}</w:r></w:p>"#,
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
            r#"</w:body></w:document>"#,
        ),
        common::W_NS,
        common::R_NS,
        shape
    );
    let package = Package::from_bytes(&docx_bytes(&xml)).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn first_connector(document: &Document) -> Option<&Connector> {
    document.sections[0].body.iter().find_map(|block| {
        let docx_model::Block::Paragraph(paragraph) = block else {
            return None;
        };
        paragraph.runs.iter().find_map(|run| {
            run.content.iter().find_map(|content| match content {
                RunContent::Connector(connector) => Some(connector),
                _ => None,
            })
        })
    })
}

#[test]
fn a_textless_connector_parses_as_a_served_primitive() {
    let document = document_with(CONNECTOR_WSP);
    let connector = first_connector(&document).expect("the connector is a served primitive");
    assert_eq!(connector.position.left_tw, 1000000 / 635, "positionH posOffset in twips");
    assert_eq!(connector.position.height_tw, 317500 / 635, "wp:extent cy in twips");
    assert_eq!(connector.stroke_width_tw, 32512 / 635, "a:ln/@w in twips");
    assert_eq!(connector.stroke_hex.as_deref(), Some("4F81BD"), "accent1 solid ink");
    assert!(connector.head_triangle, "a:tailEnd triangle draws the head");
}

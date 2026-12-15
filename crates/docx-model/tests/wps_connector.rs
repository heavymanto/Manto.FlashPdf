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
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:v="urn:schemas-microsoft-com:vml""#,
            r#" xmlns:o="urn:schemas-microsoft-com:office:office">"#,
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

/// The connector's VML fallback twin (the L5-201 carrier form,
/// `TMP\l-connector-map2\verbale.md`): a `v:shapetype` t32 plus the
/// anchored `v:shape` carrying the stroke paint and the block
/// arrowhead. The REAL twin declares `strokecolor="#4f81bd [3204]"`
/// - the theme suffix parses no stroke today, so the twin is dead
/// ink (our page: 2 m-ops against the golden's 47). The fixture
/// uses the PLAIN hex form on purpose: the twin must be a LIVE
/// outline, so the law has to kill a paintable twin, not just a
/// dead one.
const FALLBACK_TWIN: &str = concat!(
    r#"<mc:Fallback><w:pict>"#,
    r#"<v:shapetype id="_x0000_t32" coordsize="21600,21600" o:spt="32" o:oned="t" path="m,l21600,21622e" filled="f"/>"#,
    r##"<v:shape id="Straight Arrow Connector 32" type="#_x0000_t32""##,
    r##" style="position:absolute;margin-left:78.25pt;margin-top:245.5pt;width:.8pt;height:28.9pt""##,
    r##" strokecolor="#4F81BD" strokeweight="2pt">"##,
    r#"<v:stroke endarrow="block"/>"#,
    r#"</v:shape></w:pict></mc:Fallback>"#,
);

/// The run contents of the first body paragraph, for assertions.
fn first_paragraph_contents(document: &Document) -> Vec<&RunContent> {
    document.sections[0]
        .body
        .iter()
        .find_map(|block| {
            let docx_model::Block::Paragraph(paragraph) = block else {
                return None;
            };
            Some(
                paragraph
                    .runs
                    .iter()
                    .flat_map(|run| run.content.iter())
                    .collect::<Vec<_>>(),
            )
        })
        .expect("a body paragraph")
}

#[test]
fn a_connector_choice_wins_over_the_vml_fallback_twin() {
    // G3 (law L-CONNECTOR-AC): the golden draws the CHOICE half of a
    // connector AlternateContent - the ink sits at the Choice's XML
    // positions (the cross-correlation probe, 8/8 connectors) - so
    // the VML twin is a stale geometry copy. Today the fallback wins
    // the resolution and the connector vanishes (the dead-ink
    // diagnostic); the law flips the decision for a textless
    // straight-connector Choice.
    let shape = CONNECTOR_WSP.replace(
        "</mc:AlternateContent>",
        &format!("{FALLBACK_TWIN}</mc:AlternateContent>"),
    );
    let document = document_with(&shape);
    let connector =
        first_connector(&document).expect("the connector Choice wins over the VML twin");
    assert_eq!(
        connector.position.left_tw,
        1000000 / 635,
        "positionH posOffset in twips"
    );
    assert_eq!(
        connector.position.height_tw,
        317500 / 635,
        "wp:extent cy in twips"
    );
    assert_eq!(connector.stroke_width_tw, 32512 / 635, "a:ln/@w in twips");
    assert_eq!(
        connector.stroke_hex.as_deref(),
        Some("4F81BD"),
        "accent1 solid ink"
    );
    assert!(connector.head_triangle, "a:tailEnd triangle draws the head");
    // The twin is dead markup: the run carries the connector alone.
    let contents = first_paragraph_contents(&document);
    assert_eq!(
        contents.len(),
        1,
        "the fallback twin renders nothing: {contents:?}"
    );
}

#[test]
fn a_rect_textless_choice_still_loses_to_the_fallback_twin() {
    // The causa-3c law stays armed: a NON-connector textless Choice
    // (no wrap, not inline) keeps losing to the fallback - the twin
    // renders its painted outline and no Connector is served.
    let rect_choice = CONNECTOR_WSP.replace(
        r#"<a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#,
    );
    let shape = rect_choice.replace(
        "</mc:AlternateContent>",
        &format!("{FALLBACK_TWIN}</mc:AlternateContent>"),
    );
    let document = document_with(&shape);
    let contents = first_paragraph_contents(&document);
    assert!(
        contents
            .iter()
            .all(|content| !matches!(content, RunContent::Connector(_))),
        "a rect Choice serves no connector: {contents:?}"
    );
    assert!(
        contents
            .iter()
            .any(|content| matches!(content, RunContent::Textbox(_))),
        "the fallback twin still renders (the causa-3c law): {contents:?}"
    );
}

#[test]
fn a_connector_style_scheme_is_captured_from_the_lnref() {
    // G3 (law L-CONNECTOR-INK): the REAL carriers' `a:ln` is BARE
    // (no `w`, no solidFill) - the paint lives in the `wps:style`
    // `a:lnRef` theme reference (10/10 connectors of L5-201:
    // idx="2" schemeClr="accent1"). The vocabulary captures the
    // scheme NAME (`accent1`, the only slot the law consults - the
    // theme resolves it downstream); the explicit `a:ln` paint,
    // when present, keeps winning (the CONNECTOR_WSP form).
    let shape = CONNECTOR_WSP.replace(
        concat!(
            r#"<a:ln w="32512"><a:solidFill><a:srgbClr val="4F81BD"/></a:solidFill>"#,
            r#"<a:tailEnd type="triangle"/></a:ln></wps:spPr><wps:bodyPr/>"#,
        ),
        concat!(
            r#"<a:ln><a:tailEnd type="triangle"/></a:ln></wps:spPr>"#,
            r#"<wps:style><a:lnRef idx="2"><a:schemeClr val="accent1"/></a:lnRef>"#,
            r#"<a:fillRef idx="0"><a:schemeClr val="accent1"/></a:fillRef>"#,
            r#"</wps:style><wps:bodyPr/>"#,
        ),
    );
    let document = document_with(&shape);
    let connector = first_connector(&document).expect("the connector serves");
    assert_eq!(
        connector.style_scheme.as_deref(),
        Some("accent1"),
        "the lnRef scheme name feeds the vocabulary"
    );
    assert_eq!(
        connector.stroke_hex.as_deref(),
        None,
        "the bare a:ln declares no ink"
    );
    assert_eq!(
        connector.stroke_width_tw, 0,
        "the bare a:ln declares no width (the lnRef lane owns it)"
    );
    assert!(connector.head_triangle, "a:tailEnd survives the style");
}

#[test]
fn a_textless_connector_parses_as_a_served_primitive() {
    let document = document_with(CONNECTOR_WSP);
    let connector = first_connector(&document).expect("the connector is a served primitive");
    assert_eq!(
        connector.position.left_tw,
        1000000 / 635,
        "positionH posOffset in twips"
    );
    assert_eq!(
        connector.position.height_tw,
        317500 / 635,
        "wp:extent cy in twips"
    );
    assert_eq!(connector.stroke_width_tw, 32512 / 635, "a:ln/@w in twips");
    assert_eq!(
        connector.stroke_hex.as_deref(),
        Some("4F81BD"),
        "accent1 solid ink"
    );
    assert!(connector.head_triangle, "a:tailEnd triangle draws the head");
}

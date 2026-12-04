// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! N2-5 stage A (laws L-WPS1, `TMP\docx-new2\verbale-n2-5.md`, probes
//! `gen_probe_wps_*` on the LO golden): the DrawingML half of
//! `mc:AlternateContent` - the `wps` choice modern Word writes for
//! its textboxes - parses as a `RunContent::Textbox` when the
//! document carries no VML fallback (the causa-3c law keeps the
//! fallback winning when it exists). The DrawingML geometry maps
//! straight: `wp:extent` and `wp:posOffset` are EMU (twips = EMU /
//! 635), `relativeFrom` picks the origin. Stage B (law L-WPS3):
//! the wrap element and the `wp:anchor` distances parse as DATA -
//! the image law L-HFANCHOR mirror, the consumers decide; the
//! engine owns the honest reasons for the wraps it cannot serve.

mod common;

use common::docx_bytes;
use docx_model::parse;
use docx_model::{Document, Feature, RunContent, TextboxRelative};
use ooxml_pkg::Package;

/// One DrawingML-only AlternateContent: the wps choice with an
/// anchor (extent 1270000x635000 EMU = 2000x1000 tw, position
/// 635000/190500 EMU = 1000/300 tw from the paragraph) and one text
/// paragraph inside the shape.
fn wps_choice(wrap: &str) -> String {
    wps_choice_at(wrap, r#"distT="0" distB="0" distL="0" distR="0""#)
}

/// The same shape with caller-chosen `wp:anchor` distances.
fn wps_choice_at(wrap: &str, dists: &str) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor {dists} simplePos="0""#,
            r#" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="paragraph"><wp:posOffset>635000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>190500</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="635000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"{wrap}"#,
            r#"<wp:docPr id="1" name="Shape1"/>"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"<wps:txbx><w:txbxContent>"#,
            r#"<w:p><w:r><w:t xml:space="preserve">Nella shape</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></wps:txbx>"#,
            r#"</wps:wsp></wp:anchor></w:drawing></mc:Choice>"#,
            r#"</mc:AlternateContent>"#,
        ),
        dists = dists,
        wrap = wrap
    )
}

fn document_with(shape: &str) -> Document {
    let xml = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="{}""#,
            r#" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
            r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#,
            r#" xmlns:v="urn:schemas-microsoft-com:vml">"#,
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

/// The first body textbox, if any.
fn first_textbox(document: &Document) -> Option<&docx_model::Textbox> {
    document.sections[0].body.iter().find_map(|block| {
        let docx_model::Block::Paragraph(paragraph) = block else {
            return None;
        };
        paragraph.runs.iter().find_map(|run| {
            run.content.iter().find_map(|content| match content {
                RunContent::Textbox(textbox) => Some(textbox),
                _ => None,
            })
        })
    })
}

fn has_reason(document: &Document, name: &str) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(&found.feature, Feature::Other(other) if other == name))
}

#[test]
fn a_wps_choice_without_fallback_parses_as_a_textbox() {
    // L-WPS1: the DrawingML half carries the same vocabulary as the
    // VML one - a textbox with the anchor geometry (EMU -> twips)
    // and the real paragraphs inside.
    let document = document_with(&wps_choice("<wp:wrapNone/>"));
    let textbox = first_textbox(&document).expect("the wps shape parses as a textbox");
    let position = &textbox.position;
    assert_eq!(position.width_tw, 2000, "wp:extent cx in twips");
    assert_eq!(position.height_tw, 1000, "wp:extent cy in twips");
    assert_eq!(position.left_tw, 1000, "positionH posOffset in twips");
    assert_eq!(position.top_tw, 300, "positionV posOffset in twips");
    assert_eq!(position.h_relative, TextboxRelative::Text);
    assert_eq!(position.v_relative, TextboxRelative::Text);
    assert_eq!(textbox.paragraphs.len(), 1, "the shape's paragraph");
}

#[test]
fn a_wps_wrap_parses_as_data() {
    // L-WPS3 (stage B): the wrap element and the anchor distances
    // parse as DATA - the image law L-HFANCHOR mirror. The served
    // wraps (square, topAndBottom) carry no parse-level reason:
    // the engine owns the honest reasons for the axes it cannot
    // serve.
    let document = document_with(&wps_choice_at(
        r#"<wp:wrapTopAndBottom/>"#,
        r#"distT="114300" distB="63500" distL="0" distR="190500""#,
    ));
    let textbox = first_textbox(&document).expect("the wps shape parses as a textbox");
    assert_eq!(
        textbox.position.wrap,
        docx_model::AnchorWrap::TopAndBottom,
        "the wrap element parses as data"
    );
    assert_eq!(textbox.position.dist_top.get(), 114300, "distT in EMU");
    assert_eq!(textbox.position.dist_bottom.get(), 63500, "distB in EMU");
    assert_eq!(textbox.position.dist_left.get(), 0, "distL in EMU");
    assert_eq!(textbox.position.dist_right.get(), 190500, "distR in EMU");
    assert!(
        !has_reason(&document, "mc:AlternateContent"),
        "a served wrap carries no parse-level reason"
    );

    let document = document_with(&wps_choice(r#"<wp:wrapSquare wrapText="bothSides"/>"#));
    let textbox = first_textbox(&document).expect("the wps shape parses as a textbox");
    assert_eq!(
        textbox.position.wrap,
        docx_model::AnchorWrap::Square,
        "the square wrap parses as data"
    );
    assert!(
        !has_reason(&document, "mc:AlternateContent"),
        "the square wrap carries no parse-level reason"
    );
}

#[test]
fn a_wps_shape_with_an_unserved_wrap_parses_the_wrap_as_data() {
    // A wrap outside the served vocabulary (`wp:wrapThrough`)
    // parses as `Other` data - the honest reason is the engine's
    // (it knows the shape renders and only the wrap is missing).
    let document = document_with(&wps_choice(r#"<wp:wrapThrough wrappingType="bothSides"/>"#));
    let textbox = first_textbox(&document).expect("the wps shape parses as a textbox");
    assert_eq!(
        textbox.position.wrap,
        docx_model::AnchorWrap::Other("wp:wrapThrough".to_string()),
        "the unserved wrap parses as Other data"
    );
}

#[test]
fn a_wps_choice_with_a_wrap_beats_the_vml_fallback() {
    // Errata of the causa-3c law (N2-5 stage B): the fallback wins
    // for the wrap-less shapes (the measured law - the two halves
    // carry the same geometry on every measured document); a Choice
    // carrying a wrap WINS - the VML vocabulary cannot express the
    // wrap and LibreOffice renders the Choice half (the S1/S2
    // probes). The geometry and the wrap come from the Choice.
    let shape = format!(
        concat!(
            r#"<mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="paragraph"><wp:posOffset>635000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>190500</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="635000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:wrapTopAndBottom/>"#,
            r#"<wp:docPr id="1" name="Shape1"/>"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"<wps:txbx><w:txbxContent>"#,
            r#"<w:p><w:r><w:t xml:space="preserve">Choice</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></wps:txbx></wps:wsp>"#,
            r#"</wp:anchor></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict><v:shape style="{}">"#,
            r#"<v:textbox><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>VML perde</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
        ),
        "position:absolute;margin-left:50pt;margin-top:10pt;width:60pt;height:30pt"
    );
    let document = document_with(&shape);
    let textbox = first_textbox(&document).expect("the wps shape parses as a textbox");
    assert_eq!(
        textbox.position.wrap,
        docx_model::AnchorWrap::TopAndBottom,
        "the Choice carries the wrap"
    );
    assert_eq!(
        textbox.position.width_tw, 2000,
        "the Choice geometry wins (the VML twin said 1200)"
    );
    assert!(
        !has_reason(&document, "mc:AlternateContent"),
        "the wrapping choice serves the shape, no reason"
    );
}

#[test]
fn a_wps_choice_with_a_fallback_lets_the_fallback_win() {
    // The causa-3c pin: when the VML fallback exists, its geometry
    // stays the measured vocabulary (the DrawingML half skips).
    let shape = format!(
        concat!(
            r#"<mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing/></mc:Choice>"#,
            r#"<mc:Fallback><w:pict><v:shape style="{}">"#,
            r#"<v:textbox><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>VML vince</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
        ),
        "position:absolute;margin-left:50pt;margin-top:10pt;width:60pt;height:30pt"
    );
    let document = document_with(&shape);
    let textbox = first_textbox(&document).expect("the fallback pict parses");
    assert_eq!(textbox.position.width_tw, 1200, "the VML geometry wins");
    assert!(!has_reason(&document, "mc:AlternateContent"));
}

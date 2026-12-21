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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! INLINE-WPS (G3, lotto 32, verbale `TMP\g3\wt-inlinewps\verbale.md`):
//! the `mc:Choice` half of an AlternateContent whose drawing is a
//! `wp:inline` + `wps:wsp` shape - the "Tekstvak 1" family, 18
//! instances on 10 G3 carriers - parses as an INLINE textbox.
//!
//! The measured law (stage 1, the parse half):
//!
//! 1. ERRATA CAUSA-3C: an INLINE wps choice WINS over the VML
//!    fallback - LibreOffice renders the Choice half (the CTRL of
//!    method: the fixture extent beats the stale fallback twin) and
//!    the `w:pict` is dead markup that must never render twice. The
//!    anchored choice keeps the measured causa-3c law: the fallback
//!    wins there (the two halves carry the same geometry on every
//!    measured document).
//! 2. The vocabulary: `wp:extent` (EMU -> twips), the `wps:bodyPr`
//!    insets (EMU -> twips, the Word defaults 144/72 when absent),
//!    the `a:xfrm/@rot` rotation verbatim (60,000ths of a degree) and
//!    the `wps:spPr` paint (the `a:solidFill` fill, the `a:ln` stroke
//!    width and color) - all as DATA, the consumers decide.
//! 3. An EMPTY inline shape (no `w:txbxContent`) still serves the
//!    line-box: the 9 decorative carriers of the census consume flow
//!    through the shape line.

mod common;

use common::docx_bytes;
use docx_model::parse;
use docx_model::{Document, RunContent, Textbox};
use ooxml_pkg::Package;

const WPS_URI: &str = "http://schemas.microsoft.com/office/word/2010/wordprocessingShape";

/// One inline-wps AlternateContent: the Choice half mirrors the real
/// Tekstvak 1 stamp (extent, spPr paint, txbxContent, bodyPr), the
/// Fallback half carries a VML twin with DIFFERENT text so the two
/// channels cannot be confused.
fn inline_wps(rot: &str, body: &str, fallback_text: &str) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="1270000" cy="635000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Box1"/>"#,
            r#"<a:graphic><a:graphicData uri="{uri}">"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"<wps:spPr>"#,
            r#"<a:xfrm rot="{rot}"><a:off x="0" y="0"/><a:ext cx="1270000" cy="635000"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom>"#,
            r#"<a:solidFill><a:schemeClr val="lt1"/></a:solidFill>"#,
            r#"<a:ln w="6350"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln>"#,
            r#"</wps:spPr>"#,
            r#"{body}"#,
            r#"<wps:bodyPr rot="0" vert="horz" wrap="square" lIns="91440" tIns="45720""#,
            r#" rIns="91440" bIns="45720" anchor="t"/>"#,
            r#"</wps:wsp></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict>"#,
            r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202""#,
            r#" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/>"#,
            r#"<v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#,
            r##"<v:shape id="twin" type="#_x0000_t202" style="width:100pt;height:50pt;""##,
            r#" filled="f" stroked="f">"#,
            r#"<v:textbox inset="7.2pt,3.6pt,7.2pt,3.6pt"><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>{fallback}</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
        ),
        rot = rot,
        uri = WPS_URI,
        body = body,
        fallback = fallback_text,
    )
}

/// The shape body: a real `wps:txbx` with one text paragraph.
const TXBX: &str = concat!(
    r#"<wps:txbx><w:txbxContent>"#,
    r#"<w:p><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t>CHOICE TEXT</w:t></w:r></w:p>"#,
    r#"</w:txbxContent></wps:txbx>"#,
);

fn document_with(run_xml: &str) -> Document {
    let xml = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
            r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#,
            r#" xmlns:v="urn:schemas-microsoft-com:vml""#,
            r#" xmlns:o="urn:schemas-microsoft-com:office:office">"#,
            r#"<w:body><w:p><w:r>{}</w:r></w:p>"#,
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
            r#"</w:body></w:document>"#,
        ),
        common::W_NS,
        run_xml
    );
    let package = Package::from_bytes(&docx_bytes(&xml)).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// Every body textbox of the document, in walk order.
fn body_textboxes(document: &Document) -> Vec<&Textbox> {
    let mut found = Vec::new();
    for block in &document.sections[0].body {
        let docx_model::Block::Paragraph(paragraph) = block else {
            continue;
        };
        for run in &paragraph.runs {
            for content in &run.content {
                if let RunContent::Textbox(textbox) = content {
                    found.push(textbox);
                }
            }
        }
    }
    found
}

fn textbox_text(textbox: &Textbox) -> String {
    textbox
        .paragraphs
        .iter()
        .flat_map(|paragraph| &paragraph.runs)
        .flat_map(|run| &run.content)
        .filter_map(|content| match content {
            RunContent::Text(text) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn an_inline_wps_choice_parses_with_the_line_box_vocabulary() {
    // The parse half of the law: the Choice's inline shape serves a
    // Textbox marked inline with the extent, the bodyPr insets, the
    // xfrm rotation and the spPr paint - all the line-box law reads.
    let document = document_with(&inline_wps("0", TXBX, "FALLBACK TEXT"));
    let textboxes = body_textboxes(&document);
    assert_eq!(
        textboxes.len(),
        1,
        "exactly one textbox - the Choice half, never a double render"
    );
    let textbox = textboxes[0];
    assert_eq!(textbox_text(textbox), "CHOICE TEXT", "the Choice's content");
    let position = &textbox.position;
    assert!(position.inline, "wp:inline marks the as-character object");
    assert_eq!(position.width_tw, 2000, "wp:extent cx in twips");
    assert_eq!(position.height_tw, 1000, "wp:extent cy in twips");
    assert_eq!(position.inset_left_tw, 144, "bodyPr lIns 91440 EMU");
    assert_eq!(position.inset_top_tw, 72, "bodyPr tIns 45720 EMU");
    assert_eq!(position.inset_right_tw, 144, "bodyPr rIns 91440 EMU");
    assert_eq!(position.inset_bottom_tw, 72, "bodyPr bIns 45720 EMU");
    assert_eq!(position.rotation_60000, 0, "a:xfrm rot verbatim");
    assert_eq!(
        textbox.fill,
        Some(docx_model::Color {
            r: 255,
            g: 255,
            b: 255
        }),
        "a:solidFill schemeClr lt1 is white"
    );
    assert_eq!(
        textbox.stroke,
        Some(docx_model::Color { r: 0, g: 0, b: 0 }),
        "a:ln solidFill prstClr black"
    );
    assert_eq!(textbox.stroke_width_tw, 10, "a:ln w 6350 EMU = 10 tw");
}

#[test]
fn the_rotation_parses_verbatim_for_the_swapped_line_box() {
    // L5-211's shape: rot="16200000" (270 degrees) - the consumer
    // swaps the extent for the line-box; the parse carries the raw
    // attribute so the law stays data-driven.
    let document = document_with(&inline_wps("16200000", TXBX, "FALLBACK TEXT"));
    let textboxes = body_textboxes(&document);
    assert_eq!(textboxes.len(), 1);
    assert_eq!(
        textboxes[0].position.rotation_60000, 16200000,
        "a:xfrm rot in 60,000ths of a degree"
    );
}

#[test]
fn an_empty_inline_shape_still_serves_the_line_box() {
    // The 9 decorative carriers of the census (L5-177 x6, L5-227 x2,
    // L5-187): a shape with NO txbxContent still consumes flow through
    // the shape line - the choice serves an empty inline textbox.
    let document = document_with(&inline_wps("0", "", "FALLBACK TEXT"));
    let textboxes = body_textboxes(&document);
    assert_eq!(
        textboxes.len(),
        1,
        "the empty shape serves one inline textbox"
    );
    assert!(textboxes[0].position.inline);
    assert_eq!(
        textboxes[0].paragraphs.len(),
        0,
        "no content paragraphs in the empty shape"
    );
    assert_ne!(
        textbox_text(textboxes[0]),
        "FALLBACK TEXT",
        "the dead VML twin never renders"
    );
}

#[test]
fn an_ln_nofill_kills_the_border() {
    // The L5-177 decorative carriers: an explicit `a:ln > a:noFill`
    // draws NO border - the black default would paint phantom rects
    // the golden never draws (the delivery measure caught it, ssim
    // -0.034 on the carrier).
    let shape = inline_wps("0", TXBX, "FALLBACK TEXT").replace(
        r#"<a:ln w="6350"><a:solidFill><a:prstClr val="black"/></a:solidFill></a:ln>"#,
        r#"<a:ln w="12700"><a:noFill/></a:ln>"#,
    );
    let document = document_with(&shape);
    let textboxes = body_textboxes(&document);
    assert_eq!(textboxes.len(), 1);
    assert_eq!(
        textboxes[0].stroke, None,
        "an explicit a:noFill border draws nothing"
    );
    assert_eq!(
        textboxes[0].stroke_width_tw, 20,
        "the declared width still parses (a:ln w 12700 EMU)"
    );
}

#[test]
fn an_anchored_wps_choice_with_fallback_stays_vml() {
    // PIN (the measured causa-3c law, N2-5): an ANCHORED choice loses
    // to the VML fallback - only the INLINE choice wins. The anchored
    // twin must keep today's behavior byte-for-byte.
    let anchored = format!(
        concat!(
            r#"<mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" behindDoc="0">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="paragraph"><wp:posOffset>635000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>190500</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="635000"/>"#,
            r#"<wp:docPr id="1" name="Shape1"/>"#,
            r#"<a:graphic><a:graphicData uri="{uri}">"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"{body}"#,
            r#"</wps:wsp></a:graphicData></a:graphic>"#,
            r#"</wp:anchor></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict>"#,
            r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202""#,
            r#" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/>"#,
            r#"<v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#,
            r##"<v:shape id="twin" type="#_x0000_t202" style="position:absolute;margin-left:31.5pt;"##,
            r##"margin-top:15pt;width:100pt;height:50pt;""##,
            r#" stroked="f"><v:textbox inset="7.2pt,3.6pt,7.2pt,3.6pt"><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>FALLBACK TEXT</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
        ),
        uri = WPS_URI,
        body = TXBX,
    );
    let document = document_with(&anchored);
    let textboxes = body_textboxes(&document);
    assert_eq!(textboxes.len(), 1, "one textbox serves the wrapper");
    assert!(
        !textboxes[0].position.inline,
        "the anchored choice never marks inline"
    );
    assert_eq!(
        textbox_text(textboxes[0]),
        "FALLBACK TEXT",
        "the VML fallback wins for the anchored shape (causa-3c)"
    );
}

#[test]
fn a_top_anchored_wps_choice_hands_its_top_inset_to_the_vml_twin() {
    // RED (L-YOFFSET): the Choice bodyPr tIns is the measured top inset
    // of the anchored box. The merge copies it only for bottom-anchored
    // shapes, so a top-anchored box silently keeps the VML default (72).
    let anchored = format!(
        concat!(
            r#"<mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" behindDoc="0">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="paragraph"><wp:posOffset>635000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>190500</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="635000"/>"#,
            r#"<wp:docPr id="1" name="Shape1"/>"#,
            r#"<a:graphic><a:graphicData uri="{uri}">"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"{body}"#,
            r#"<wps:bodyPr rot="0" vert="horz" wrap="square" lIns="91440" tIns="0""#,
            r#" rIns="91440" bIns="45720" anchor="t"/>"#,
            r#"</wps:wsp></a:graphicData></a:graphic>"#,
            r#"</wp:anchor></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict>"#,
            r#"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202""#,
            r#" path="m,l,21600r21600,l21600,xe"><v:stroke joinstyle="miter"/>"#,
            r#"<v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"#,
            r##"<v:shape id="twin" type="#_x0000_t202" style="position:absolute;margin-left:31.5pt;"##,
            r##"margin-top:15pt;width:100pt;height:50pt;""##,
            r#" stroked="f"><v:textbox><w:txbxContent>"#,
            r#"<w:p><w:r><w:t>FALLBACK TEXT</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
        ),
        uri = WPS_URI,
        body = TXBX,
    );
    let document = document_with(&anchored);
    let textboxes = body_textboxes(&document);
    assert_eq!(textboxes.len(), 1, "one textbox serves the wrapper");
    assert_eq!(
        textboxes[0].position.inset_top_tw, 0,
        "the Choice tIns 0 reaches the top-anchored box"
    );
}

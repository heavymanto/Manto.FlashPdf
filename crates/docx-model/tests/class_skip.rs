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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the Microsoft classification shapes (G3 campaign,
//! fila B2 - law L-CLASSSKIP, `TMP\g3\diag-hftxbx\verbale.md`
//! section B2): a shape whose `wp:docPr` carries the Purview
//! sensitivity marker - the `a:ext` with uri
//! `{5AE41FA2-C0FF-4470-9BD4-5FADCA87CBE2}` wrapping an
//! `aclsh:classification` element - NEVER renders. LibreOffice skips
//! it on all 12 carrier documents (zero marking text in the
//! goldens) while we render it in 3 as extra misplaced rows (L4-096
//! draws "OFFICIAL - FOR PUBLIC" at y=793.45 x=56.80 on 6 pages,
//! bottom-left, against the declared page-top-center). The law:
//! skip at the source - the whole `mc:AlternateContent` (the
//! DrawingML Choice AND the duplicated VML Fallback) produces no
//! run content and no honest reason, exactly as if the marker never
//! existed.
//!
//! RED stage: runtime - today the Choice's `wp:docPr` subtree only
//! hits the catch-all skipped-and-counted arm of
//! `parse_wps_choice`, so the classification marker goes unnoticed
//! and the fallback `w:pict` parses as a textbox under the L-HFTXBX
//! law (the causa-3c vocabulary).

mod common;

use common::{W_NS, docx_with_parts, wrap_body};
use docx_model::{Document, Feature, RunContent, parse};
use ooxml_pkg::Package;

/// The Purview classification marker of `wp:docPr` (the verbale's
/// L4-096 header1 shape): the reserved GUID uri wrapping one
/// `aclsh:classification` payload. The uri is the discriminant; the
/// child element is its content.
const CLASSIFICATION_EXT: &str = concat!(
    r#"<a:extLst><a:ext uri="{5AE41FA2-C0FF-4470-9BD4-5FADCA87CBE2}">"#,
    r#"<aclsh:classification classificationOutcomeType="hdr"/></a:ext></a:extLst>"#,
);

/// The VML shape of the fixtures: absolute at (100 pt, 20 pt), 120 x
/// 60 pt, the Word default insets (144/72/144/72 tw) - the same
/// geometry vocabulary as the L-HFTXBX suite.
const SHAPE_STYLE: &str =
    "position:absolute;margin-left:100pt;margin-top:20pt;width:120pt;height:60pt";

/// One `w:pict` VML textbox carrying one text paragraph (the
/// duplicated marker shape of the Fallback half).
fn pict_textbox(text: &str) -> String {
    format!(
        concat!(
            r#"<w:pict><v:shape style="{}">"#,
            r#"<v:textbox>"#,
            r#"<w:txbxContent>"#,
            r#"<w:p><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict>"#,
        ),
        SHAPE_STYLE, text
    )
}

/// The DrawingML Choice of the marker shape (the L-HFTXBX geometry
/// vocabulary): a wrap-less anchor - extent 1270000x635000 EMU =
/// 2000x1000 tw, position 635000/190500 EMU from the paragraph -
/// whose `wp:docPr` is `docpr` verbatim (the classification ext in
/// the law test, a plain self-closed element in the pin).
fn choice(docpr: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="paragraph"><wp:posOffset>635000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>190500</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="635000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:wrapNone/>"#,
            r#"{}"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"<wps:txbx><w:txbxContent>"#,
            r#"<w:p><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></wps:txbx>"#,
            r#"</wps:wsp></wp:anchor></w:drawing></mc:Choice>"#,
        ),
        docpr, text
    )
}

/// The campaign wrapper (the L4-096 header1 shape): the Choice and
/// the VML Fallback twin, both carrying the marking text.
fn alternate_content(docpr: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent>"#,
            r#"{}"#,
            r#"<mc:Fallback>{}</mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
        ),
        choice(docpr, text),
        pict_textbox(text)
    )
}

/// A `w:hdr` part wrapping the given inner XML, with every namespace
/// the fixture needs (WordprocessingML, VML, markup-compatibility,
/// DrawingML wordprocessingDrawing/main, wps and the aclsh
/// classification namespace).
fn hdr(inner: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}""#,
            r#" xmlns:v="urn:schemas-microsoft-com:vml""#,
            r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape""#,
            r#" xmlns:aclsh="http://schemas.microsoft.com/office/word/2010/wordml/classification">"#,
            r#"{}</w:hdr>"#,
        ),
        W_NS, inner
    )
}

/// One document-level rels XML with the header relationship.
fn rels() -> String {
    concat!(
        r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rId7" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/header" Target="header1.xml"/></Relationships>"#
    )
    .to_string()
}

/// Parse a body whose default header carries `shape`.
fn parse_header_shape(shape: &str) -> Document {
    let body = concat!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p>"#,
        r#"<w:sectPr><w:headerReference w:type="default" r:id="rId7"/>"#,
        r#"<w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    );
    let header = hdr(&format!(r#"<w:p><w:r>{}</w:r></w:p>"#, shape));
    let package = Package::from_bytes(&docx_with_parts(
        &wrap_body(body),
        &rels(),
        &[("word/header1.xml", header.as_str())],
    ))
    .expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The first textbox of the header part, if any.
fn first_textbox(document: &Document) -> Option<&docx_model::Textbox> {
    document
        .header_footer_parts
        .get("word/header1.xml")?
        .blocks
        .iter()
        .find_map(|block| match block {
            docx_model::Block::Paragraph(paragraph) => paragraph.runs.iter().find_map(|run| {
                run.content.iter().find_map(|content| match content {
                    RunContent::Textbox(textbox) => Some(textbox),
                    _ => None,
                })
            }),
            _ => None,
        })
}

fn locations<'a>(document: &'a Document, feature: &Feature) -> Vec<&'a str> {
    document
        .unsupported_features()
        .iter()
        .filter(|found| &found.feature == feature)
        .map(|found| found.location.as_str())
        .collect()
}

#[test]
fn classification_shape_parses_no_textbox() {
    // The law: the Purview marker on `wp:docPr` (the reserved GUID
    // ext) makes the WHOLE wrapper invisible - no textbox from
    // either half, no honest reason (the skip is silent, like the
    // marker never existed: LibreOffice renders nothing on all 12
    // carriers). Today the fallback pict parses under L-HFTXBX and
    // the marking row reaches the page (the 3 extra-row documents).
    let docpr = format!(
        r#"<wp:docPr id="1" name="Classified">{}</wp:docPr>"#,
        CLASSIFICATION_EXT
    );
    let document = parse_header_shape(&alternate_content(&docpr, "OFFICIAL"));
    assert!(
        first_textbox(&document).is_none(),
        "the classification shape parses no textbox (L-CLASSSKIP)"
    );
    assert!(
        locations(&document, &Feature::Other("mc:AlternateContent".to_owned())).is_empty(),
        "the skip is silent: no wrapper reason"
    );
    assert!(
        document.unsupported_features().is_empty(),
        "the classification marker is a benign skip, never a fallback reason"
    );
}

#[test]
fn plain_shape_keeps_the_fallback_textbox() {
    // The pin (L-HFTXBX non-regression): the same wrapper whose
    // docPr carries NO classification ext keeps the measured law -
    // the fallback `w:pict` parses as a textbox with the VML
    // geometry (margin-left 100 pt = 2000 tw, margin-top 20 pt =
    // 400 tw, 120 x 60 pt = 2400 x 1200 tw, Word default insets).
    let document = parse_header_shape(&alternate_content(
        r#"<wp:docPr id="1" name="Shape1"/>"#,
        "OFFICIAL",
    ));
    let textbox =
        first_textbox(&document).unwrap_or_else(|| panic!("the plain fallback pict still parses"));
    assert_eq!(textbox.position.left_tw, 2000);
    assert_eq!(textbox.position.top_tw, 400);
    assert_eq!(textbox.position.width_tw, 2400);
    assert_eq!(textbox.position.height_tw, 1200);
    assert_eq!(
        textbox.position.inset_left_tw, 144,
        "the Word default insets"
    );
    assert_eq!(textbox.position.inset_top_tw, 72);
    assert_eq!(textbox.paragraphs.len(), 1);
}

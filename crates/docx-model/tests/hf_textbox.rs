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

//! L1 tests of the `mc:AlternateContent` inside header/footer parts
//! (DOCX-NEW campaign, causa 3c HF-TXBX - law L-HFTXBX): the wrapper
//! offers the same shape twice - the `mc:Choice` (DrawingML wps, the
//! half LibreOffice renders) and the `mc:Fallback` (the VML `w:pict`
//! of the T22f vocabulary). The two carry the same geometry on every
//! measured document (the L5-74 probe: choice 122,25/-16,55 pt ==
//! fallback 122,25/-16,55 pt), so the fallback's pict parses with the
//! body's own textbox law and the choice skips whole. A wrapper with
//! no usable fallback pict keeps the honest generic reason. The
//! census (`TMP\docx-new\passo0-hftxbx.txt`): ~22 DOCX-NEW documents,
//! ZERO in every certified corpus (byte-identity by construction).
//!
//! RED stage: today the wrapper dies at the run parser's default arm
//! (`Other(mc:AlternateContent)` at the part, nothing parsed).

mod common;

use common::{W_NS, docx_with_parts, wrap_body};
use docx_model::{Document, Feature, RunContent, parse};
use ooxml_pkg::Package;

/// One document-part rels XML with the given relationships.
fn rels(entries: &[(&str, &str, &str)]) -> String {
    let body: String = entries
        .iter()
        .map(|(id, kind, target)| {
            format!(
                r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/>"#
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
    )
}

/// The VML shape of the fixtures: absolute at (100 pt, 20 pt), 120 x
/// 60 pt, default insets (144/72/144/72 tw).
const SHAPE_STYLE: &str = "position:absolute;margin-left:100pt;margin-top:20pt;width:120pt;height:60pt";

/// One `w:pict` VML textbox carrying one text paragraph.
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

/// A `w:hdr` part wrapping the given inner XML, with the VML and
/// markup-compatibility namespaces the fixtures need.
fn hdr(inner: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}""#,
            r#" xmlns:v="urn:schemas-microsoft-com:vml""#,
            r#" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
            r#"{}</w:hdr>"#,
        ),
        W_NS,
        inner
    )
}

/// The campaign shape (L5-74): one AlternateContent with a minimal
/// DrawingML choice and the VML fallback.
fn alternate_content(text: &str) -> String {
    format!(
        concat!(
            r#"<mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing/></mc:Choice>"#,
            r#"<mc:Fallback>{}</mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
        ),
        pict_textbox(text)
    )
}

fn parse_parts(body: &str, rels: &str, parts: &[(&str, &str)]) -> Document {
    let package = Package::from_bytes(&docx_with_parts(&wrap_body(body), rels, parts))
        .expect("package opens");
    parse(&package).expect("parse succeeds")
}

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
fn alternate_content_fallback_pict_parses_as_a_textbox() {
    // Law L-HFTXBX: the fallback's pict is the T22f vocabulary - the
    // choice skips whole (its geometry equals the fallback's on every
    // measured document), the wrapper itself reports nothing.
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let header = hdr(&format!(
        r#"<w:p><w:r>{}</w:r></w:p>"#,
        alternate_content("box text")
    ));
    let document = parse_parts(
        body,
        &rels(&[("rId7", "header", "header1.xml")]),
        &[("word/header1.xml", header.as_str())],
    );
    let textbox = first_textbox(&document)
        .unwrap_or_else(|| panic!("the fallback pict parses as a textbox"));
    assert_eq!(
        textbox.position.left_tw, 2000,
        "margin-left 100 pt reads as 2000 tw"
    );
    assert_eq!(textbox.position.top_tw, 400, "margin-top 20 pt reads as 400 tw");
    assert_eq!(textbox.position.width_tw, 2400);
    assert_eq!(textbox.position.height_tw, 1200);
    assert_eq!(textbox.position.inset_left_tw, 144, "the Word default insets");
    assert_eq!(textbox.position.inset_top_tw, 72);
    assert_eq!(textbox.paragraphs.len(), 1);
    assert!(
        locations(
            &document,
            &Feature::Other("mc:AlternateContent".to_owned())
        )
        .is_empty(),
        "the wrapper itself reports nothing"
    );
}

#[test]
fn alternate_content_without_a_fallback_pict_stays_honest() {
    // A choice-only wrapper (or one whose fallback carries no pict)
    // keeps the honest generic reason at the part location.
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let header = hdr(
        r#"<w:p><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing/></mc:Choice></mc:AlternateContent></w:r></w:p>"#,
    );
    let document = parse_parts(
        body,
        &rels(&[("rId7", "header", "header1.xml")]),
        &[("word/header1.xml", header.as_str())],
    );
    assert_eq!(
        locations(
            &document,
            &Feature::Other("mc:AlternateContent".to_owned())
        ),
        vec!["word/header1.xml"]
    );
}

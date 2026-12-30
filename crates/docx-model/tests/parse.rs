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

//! L1 tests of the body parser (task T07, rule R-13): tiny
//! in-memory documents, one behavior per test. The parser contract
//! is I-02 (`parse(pkg) -> Document`); the text extract contract is
//! R-13 par. 3 (`Document::text_paragraphs`).

mod common;

use common::{DEFAULT_SECTPR, docx_bytes, docx_with_rels, wrap_body};
use docx_model::parse;
use docx_model::{
    Block, BreakKind, Document, Feature, FootnoteId, ModelError, RunContent, TabAlignment,
    TabLeader,
};
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full single-section
/// document (default sectPr appended unless the fragment ends with
/// one of its own).
fn parse_body(inner: &str) -> Document {
    parse_document(&wrap_body(inner))
}

fn parse_document(xml: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(xml)).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn texts(document: &Document) -> Vec<String> {
    document
        .text_paragraphs()
        .into_iter()
        .map(|paragraph| paragraph.text)
        .collect()
}

/// The run-content sequence of the first paragraph, flattened.
fn first_paragraph_runs(document: &Document) -> &[docx_model::Run] {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("first block is not a paragraph");
    };
    &paragraph.runs
}

/// The unsupported features, for assertions.
fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

#[test]
fn adjacent_runs_concatenate_verbatim() {
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">Hello </w:t></w:r><w:r><w:t>world</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&document), ["Hello world"]);
}

#[test]
fn xml_space_trailing_space_is_kept() {
    // R-13 par. 7.2: "Oggetto: " + "Preventivo..." must not fuse.
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">Oggetto: </w:t></w:r><w:r><w:t>Preventivo n. 2026</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&document), ["Oggetto: Preventivo n. 2026"]);
}

#[test]
fn entities_are_unescaped() {
    let document = parse_body(r#"<w:p><w:r><w:t>A &amp; B &lt; C &gt; D</w:t></w:r></w:p>"#);
    assert_eq!(texts(&document), ["A & B < C > D"]);
}

#[test]
fn tab_serializes_to_one_space() {
    let document = parse_body(r#"<w:p><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t></w:r></w:p>"#);
    assert_eq!(texts(&document), ["a b"]);
    assert_eq!(
        first_paragraph_runs(&document)[0].content[1],
        RunContent::Tab
    );
}

#[test]
fn line_break_serializes_to_one_space() {
    // R-13 par. 7.4: the only w:br of the slice falls between two
    // words (com-02 signature block).
    let document = parse_body(
        r#"<w:p><w:r><w:t>Giorgio Ferrero</w:t></w:r><w:r><w:br/></w:r><w:r><w:t>Responsabile Area Tecnica</w:t></w:r></w:p>"#,
    );
    assert_eq!(
        texts(&document),
        ["Giorgio Ferrero Responsabile Area Tecnica"]
    );
    assert_eq!(
        first_paragraph_runs(&document)[1].content[0],
        RunContent::Break(BreakKind::Line)
    );
}

#[test]
fn a_clearing_line_break_has_its_own_kind() {
    let document = parse_body(concat!(
        r#"<w:p><w:r><w:br w:type="textWrapping" w:clear="all"/><w:br w:clear="left"/>"#,
        r#"<w:br w:type="page" w:clear="all"/></w:r></w:p>"#
    ));
    assert_eq!(
        first_paragraph_runs(&document)[0].content,
        [
            RunContent::Break(BreakKind::LineClear),
            RunContent::Break(BreakKind::Line),
            RunContent::Break(BreakKind::Page)
        ]
    );
}

#[test]
fn break_type_attribute_maps_to_break_kind() {
    let document = parse_body(
        r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p><w:p><w:r><w:br w:type="column"/></w:r></w:p>"#,
    );
    assert_eq!(
        first_paragraph_runs(&document)[0].content[0],
        RunContent::Break(BreakKind::Page)
    );
    let Block::Paragraph(second) = &document.sections[0].body[1] else {
        panic!("second block is not a paragraph");
    };
    assert_eq!(
        second.runs[0].content[0],
        RunContent::Break(BreakKind::Column)
    );
}

#[test]
fn cr_serializes_to_one_space() {
    // R-13 par. 5: w:cr behaves like w:br.
    let document = parse_body(
        r#"<w:p><w:r><w:t>a</w:t></w:r><w:r><w:cr/></w:r><w:r><w:t>b</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&document), ["a b"]);
}

#[test]
fn paragraph_style_id_is_captured_verbatim() {
    let document = parse_body(
        r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Introduzione</w:t></w:r></w:p>"#,
    );
    let paragraphs = document.text_paragraphs();
    assert_eq!(paragraphs[0].style_id.as_deref(), Some("Heading1"));
    assert_eq!(paragraphs[0].text, "Introduzione");
}

#[test]
fn empty_paragraph_yields_empty_extract_entry() {
    let document = parse_body(r#"<w:p/><w:p><w:r><w:t>x</w:t></w:r></w:p>"#);
    assert_eq!(texts(&document), ["", "x"]);
    assert_eq!(document.sections[0].body.len(), 2);
}

#[test]
fn sectpr_page_setup_is_parsed() {
    let document = parse_body(&format!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p>{DEFAULT_SECTPR}"#
    ));
    let page = &document.sections[0].page;
    assert_eq!(page.width, Twips::new(11906));
    assert_eq!(page.height, Twips::new(16838));
    assert_eq!(page.orientation, docx_model::Orientation::Portrait);
    assert_eq!(page.margins.top, Twips::new(1418));
    assert_eq!(page.margins.right, Twips::new(1134));
    assert_eq!(page.margins.bottom, Twips::new(1418));
    assert_eq!(page.margins.left, Twips::new(1134));
    assert_eq!(page.margins.header, Twips::new(708));
    assert_eq!(page.margins.footer, Twips::new(708));
    assert_eq!(page.margins.gutter, Twips::new(0));
}

#[test]
fn header_reference_resolves_to_part_name() {
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let package = Package::from_bytes(&docx_with_rels(&wrap_body(body))).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    assert_eq!(
        document.sections[0]
            .headers_footers
            .default_header
            .as_deref(),
        Some("word/header1.xml")
    );
}

#[test]
fn allowlisted_elements_are_skipped_and_counted() {
    let document = parse_body(
        r#"<w:proofErr w:type="spellStart"/><w:p><w:bookmarkStart w:id="1" w:name="_GoBack"/><w:r><w:t>parola</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p><w:proofErr w:type="spellEnd"/>"#,
    );
    assert_eq!(texts(&document), ["parola"]);
    let skipped = document.skipped_elements();
    let find = |name: &str| {
        skipped
            .iter()
            .find(|element| element.element == name)
            .map(|element| element.count)
    };
    assert_eq!(find("w:proofErr"), Some(2));
    assert_eq!(find("w:bookmarkStart"), Some(1));
    assert_eq!(find("w:bookmarkEnd"), Some(1));
}

#[test]
fn rsid_attributes_are_skipped_and_counted() {
    let document = parse_body(
        r#"<w:p w:rsidR="00A1B2C3" w:rsidRPr="00D4E5F6"><w:r w:rsidR="00A1B2C3"><w:t>testo</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&document), ["testo"]);
    let rsid = document
        .skipped_elements()
        .iter()
        .find(|element| element.element == "w:rsid*");
    assert_eq!(rsid.map(|element| element.count), Some(3));
}

#[test]
fn unknown_body_element_is_feature_other_never_error() {
    let document = parse_body(
        r#"<w:p><w:r><w:t>prima</w:t></w:r></w:p><w:fancyWidget w:k="1"/><w:p><w:r><w:t>dopo</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&document), ["prima", "dopo"]);
    assert!(
        features(&document).contains(&&Feature::Other("w:fancyWidget".to_owned())),
        "expected Feature::Other for w:fancyWidget, got {:?}",
        features(&document)
    );
}

#[test]
fn table_without_grid_is_reported_and_out_of_the_flow() {
    // T17a: the table structure enters the model; without a
    // declared grid there is no geometry (law L1), so the honest
    // `Feature::Table` stays. The R-13 flow keeps carrying body
    // paragraphs only (I-02 decision 2).
    let document = parse_body(
        r#"<w:p><w:r><w:t>prima</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:r><w:t>dentro la tabella</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:t>dopo</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&document), ["prima", "dopo"]);
    assert!(features(&document).contains(&&Feature::Table));
    assert_eq!(document.sections[0].body.len(), 3);
    assert!(matches!(&document.sections[0].body[1], Block::Table(_)));
}

#[test]
fn simple_field_flows_its_cached_result() {
    // T22c (R-13 par. 5.2, law C2): the child runs of a body
    // `w:fldSimple` are its cached result - they flow as ordinary
    // text, and the field reports nothing.
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">Pagina </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>3</w:t></w:r></w:fldSimple><w:r><w:t xml:space="preserve"> fine</w:t></w:r></w:p>"#,
    );
    assert_eq!(texts(&document), ["Pagina 3 fine"]);
    assert!(!features(&document).contains(&&Feature::Field));
}

#[test]
fn complex_field_cached_result_flows() {
    // T22c (R-13 par. 5.2, law C1): the runs between `separate` and
    // `end` are the cached result - they flow as text; the
    // instruction region never does.
    let document = parse_body(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>PAGE</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>7</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
    );
    assert_eq!(texts(&document), ["7"]);
    assert!(!features(&document).contains(&&Feature::Field));
}

#[test]
fn hyperlink_text_flows_with_resolved_target() {
    let body = r#"<w:p><w:r><w:t xml:space="preserve">Vedi </w:t></w:r><w:hyperlink r:id="rId5"><w:r><w:t>il sito</w:t></w:r></w:hyperlink><w:r><w:t>.</w:t></w:r></w:p>"#;
    let package = Package::from_bytes(&docx_with_rels(&wrap_body(body))).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    assert_eq!(texts(&document), ["Vedi il sito."]);
    let RunContent::Hyperlink(link) = &first_paragraph_runs(&document)[0].content[1] else {
        panic!("second run content is not a hyperlink");
    };
    assert_eq!(link.target, "https://example.com/");
    assert!(link.external);
    assert_eq!(link.runs.len(), 1);
}

#[test]
fn hyperlink_anchor_is_internal() {
    let body =
        r#"<w:p><w:hyperlink w:anchor="cap1"><w:r><w:t>Capitolo 1</w:t></w:r></w:hyperlink></w:p>"#;
    let package = Package::from_bytes(&docx_with_rels(&wrap_body(body))).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    assert_eq!(texts(&document), ["Capitolo 1"]);
    let RunContent::Hyperlink(link) = &first_paragraph_runs(&document)[0].content[0] else {
        panic!("first run content is not a hyperlink");
    };
    assert_eq!(link.target, "cap1");
    assert!(!link.external);
}

#[test]
fn footnote_reference_is_parsed_not_unsupported() {
    // T21a (I-02 amendment, docGrid/VertAlign pattern): the fn/en
    // references are model vocabulary now - the honest reason moved
    // to the engine walk (the T21a engine suite pins it there).
    let document = parse_body(
        r#"<w:p><w:r><w:t>a</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r></w:p>"#,
    );
    assert_eq!(texts(&document), ["a"]);
    assert_eq!(
        first_paragraph_runs(&document)[1].content[0],
        RunContent::FootnoteRef(FootnoteId(2))
    );
    assert!(
        !features(&document).contains(&&Feature::Footnote),
        "the reference must not be an unsupported feature, got {:?}",
        features(&document)
    );
}

#[test]
fn document_without_sectpr_has_one_default_section() {
    let document =
        parse_body(r#"<w:p><w:r><w:t>a</w:t></w:r></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p>"#);
    assert_eq!(document.sections.len(), 1);
    assert_eq!(document.sections[0].body.len(), 2);
    assert_eq!(texts(&document), ["a", "b"]);
}

#[test]
fn sections_split_on_sectpr_inside_ppr() {
    let document = parse_body(
        r#"<w:p><w:r><w:t>uno</w:t></w:r></w:p><w:p><w:pPr><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:pPr><w:r><w:t>due</w:t></w:r></w:p><w:p><w:r><w:t>tre</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    );
    assert_eq!(document.sections.len(), 2);
    assert_eq!(texts(&document), ["uno", "due", "tre"]);
    let first = &document.sections[0].body;
    assert_eq!(
        first.len(),
        2,
        "the sectPr-bearing paragraph closes its section"
    );
    assert_eq!(document.sections[1].body.len(), 1);
}

#[test]
fn tab_stops_in_ppr_are_parsed() {
    let document = parse_body(
        r#"<w:p><w:pPr><w:tabs><w:tab w:val="right" w:pos="720" w:leader="dot"/></w:tabs></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#,
    );
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("first block is not a paragraph");
    };
    assert_eq!(
        paragraph.props.tabs,
        [docx_model::TabStop {
            position: Twips::new(720),
            alignment: TabAlignment::Right,
            leader: Some(TabLeader::Dots),
        }]
    );
}

#[test]
fn malformed_xml_is_a_typed_error() {
    let xml = r#"<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p>"#;
    let package = Package::from_bytes(&docx_bytes(xml)).expect("package opens");
    let error = parse(&package).expect_err("truncated XML must fail");
    assert!(
        matches!(error, ModelError::XmlInvalid { .. }),
        "expected XmlInvalid, got {error:?}"
    );
}

#[test]
fn invalid_utf8_text_is_a_typed_error() {
    // Splice a lone 0xFF byte into the text of an otherwise valid
    // document: the text event must fail decoding as Encoding.
    let xml = wrap_body(r#"<w:p><w:r><w:t>?</w:t></w:r></w:p>"#);
    let mut bytes = xml.into_bytes();
    let at = bytes
        .iter()
        .position(|byte| *byte == b'?')
        .expect("placeholder present");
    bytes[at] = 0xff;
    let package = Package::from_bytes(&docx_bytes_from_bytes(&bytes)).expect("package opens");
    let error = parse(&package).expect_err("invalid UTF-8 must fail");
    assert!(
        matches!(error, ModelError::Encoding(_)),
        "expected Encoding, got {error:?}"
    );
}

/// Like [`docx_bytes`] but for a document whose bytes are not valid
/// UTF-8 (built by the caller).
fn docx_bytes_from_bytes(document_xml: &[u8]) -> Vec<u8> {
    let entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", common::CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", common::PACKAGE_RELS.as_bytes()),
        ("word/document.xml", document_xml),
    ];
    common::zip_bytes(&entries)
}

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

//! L1 tests of the header/footer parts (task T20a, campaign «50
//! uguali», cause C5 - law L1 of the passo-0 verbale): the
//! `w:titlePg` flag on the section, and the content of the
//! referenced header/footer parts parsed with the run parser into
//! the document's part table. Parts are parsed only when some
//! section references them; a field inside a part reports
//! `Feature::Field` at the part's canonical location (never
//! deduplicated against the body's), and anything the part
//! vocabulary does not carry is an honest `Feature::Other` at the
//! same location. Fast lane.

mod common;

use common::{W_NS, docx_with_parts, wrap_body};
use docx_model::{Document, Feature, RunContent, parse};
use ooxml_pkg::Package;

/// The visible text of one part paragraph, flattened from its runs.
/// Fixture correction at GREEN (documented): the RED suite asserted a
/// `text` field that the paragraph vocabulary has never carried -
/// `Paragraph` holds runs, and the part table reuses that vocabulary.
fn para_text(paragraph: &docx_model::Paragraph) -> String {
    paragraph
        .runs
        .iter()
        .flat_map(|run| {
            run.content.iter().filter_map(|content| match content {
                RunContent::Text(text) => Some(text.as_str()),
                _ => None,
            })
        })
        .collect()
}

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

/// A `w:hdr` part wrapping the given inner XML.
fn hdr(inner: &str) -> String {
    format!(r#"<?xml version="1.0"?><w:hdr xmlns:w="{W_NS}">{inner}</w:hdr>"#)
}

/// A `w:ftr` part wrapping the given inner XML.
fn ftr(inner: &str) -> String {
    format!(r#"<?xml version="1.0"?><w:ftr xmlns:w="{W_NS}">{inner}</w:ftr>"#)
}

/// One centered paragraph of a part, the campaign shape (one ¶,
/// `jc=center`).
fn part_para(text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#
    )
}

fn parse_parts(body: &str, rels: &str, parts: &[(&str, &str)]) -> Document {
    let package = Package::from_bytes(&docx_with_parts(&wrap_body(body), rels, parts))
        .expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

fn locations<'a>(document: &'a Document, feature: &Feature) -> Vec<&'a str> {
    document
        .unsupported_features()
        .iter()
        .filter(|found| &found.feature == feature)
        .map(|found| found.location.as_str())
        .collect()
}

// --- w:titlePg ------------------------------------------------------------

#[test]
fn titlepg_is_a_flag_and_never_unsupported() {
    // L2: `w:titlePg` suppresses the default header/footer on the
    // first page of the section that carries it - a modeled flag,
    // not an unsupported element (the T14 census found it on
    // com-07..10).
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:titlePg/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let document = parse_parts(body, &rels(&[]), &[]);
    assert!(document.sections[0].title_page);
    assert!(
        !features(&document).contains(&&Feature::Other("w:titlePg".to_owned())),
        "w:titlePg must be a modeled flag, got {:?}",
        features(&document)
    );
}

#[test]
fn titlepg_absent_is_false() {
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let document = parse_parts(body, &rels(&[]), &[]);
    assert!(!document.sections[0].title_page);
}

// --- the part table -------------------------------------------------------

#[test]
fn referenced_header_part_is_parsed() {
    // L1: the section's `w:headerReference` names the part; the
    // part content is one paragraph with the run vocabulary.
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let document = parse_parts(
        body,
        &rels(&[("rId7", "header", "header1.xml")]),
        &[("word/header1.xml", &hdr(&part_para("Intestazione")))],
    );
    assert_eq!(
        document.sections[0]
            .headers_footers
            .default_header
            .as_deref(),
        Some("word/header1.xml")
    );
    let part = document
        .header_footer_parts
        .get("word/header1.xml")
        .expect("the referenced header part is parsed");
    assert_eq!(part.paragraphs.len(), 1);
    assert_eq!(para_text(&part.paragraphs[0]), "Intestazione");
}

#[test]
fn referenced_footer_part_is_parsed() {
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:footerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let document = parse_parts(
        body,
        &rels(&[("rId7", "footer", "footer1.xml")]),
        &[("word/footer1.xml", &ftr(&part_para("Piè di pagina")))],
    );
    assert_eq!(
        document.sections[0]
            .headers_footers
            .default_footer
            .as_deref(),
        Some("word/footer1.xml")
    );
    let part = document
        .header_footer_parts
        .get("word/footer1.xml")
        .expect("the referenced footer part is parsed");
    assert_eq!(part.paragraphs.len(), 1);
    assert_eq!(para_text(&part.paragraphs[0]), "Piè di pagina");
}

#[test]
fn unreferenced_part_is_not_parsed() {
    // Only the referenced parts join the table: an orphan part in
    // the package is invisible to the model (nothing renders from
    // it, nothing reports about it).
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let document = parse_parts(
        body,
        &rels(&[("rId7", "header", "header1.xml")]),
        &[
            ("word/header1.xml", &hdr(&part_para("vista"))),
            ("word/header9.xml", &hdr(&part_para("orfanella"))),
        ],
    );
    assert!(
        document
            .header_footer_parts
            .contains_key("word/header1.xml")
    );
    assert!(
        !document
            .header_footer_parts
            .contains_key("word/header9.xml"),
        "an unreferenced part must not be parsed"
    );
}

#[test]
fn two_sections_parse_their_own_parts() {
    // A section break (a ¶ whose pPr carries the sectPr of section
    // 1) plus the trailing sectPr of section 2, each with its own
    // header reference: both parts land in the table.
    let body = r#"<w:p><w:r><w:t>uno</w:t></w:r></w:p><w:p><w:pPr><w:sectPr><w:headerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:pPr></w:p><w:p><w:r><w:t>due</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId8"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let document = parse_parts(
        body,
        &rels(&[
            ("rId7", "header", "header1.xml"),
            ("rId8", "header", "header2.xml"),
        ]),
        &[
            ("word/header1.xml", &hdr(&part_para("prima sezione"))),
            ("word/header2.xml", &hdr(&part_para("seconda sezione"))),
        ],
    );
    assert_eq!(document.sections.len(), 2);
    let first = document
        .header_footer_parts
        .get("word/header1.xml")
        .expect("section 1's part is parsed");
    assert_eq!(para_text(&first.paragraphs[0]), "prima sezione");
    let second = document
        .header_footer_parts
        .get("word/header2.xml")
        .expect("section 2's part is parsed");
    assert_eq!(para_text(&second.paragraphs[0]), "seconda sezione");
}

#[test]
fn empty_selfclosing_part_is_an_empty_part() {
    // Word writes empty parts as a self-closing root; that is a
    // part with no paragraphs, not a missing part.
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let empty = format!(r#"<?xml version="1.0"?><w:hdr xmlns:w="{W_NS}"/>"#);
    let document = parse_parts(
        body,
        &rels(&[("rId7", "header", "header1.xml")]),
        &[("word/header1.xml", empty.as_str())],
    );
    let part = document
        .header_footer_parts
        .get("word/header1.xml")
        .expect("the referenced empty part is parsed");
    assert!(part.paragraphs.is_empty());
    assert!(
        features(&document).is_empty(),
        "an empty part reports nothing, got {:?}",
        features(&document)
    );
}

// --- transparency of the part content --------------------------------------

#[test]
fn field_in_part_reports_at_the_part_location() {
    // The part vocabulary carries no live-evaluated fields except
    // the PAGE/NUMPAGES placeholders (DOCX-NEW causa 16): a body
    // field without a cached result (T22c law C1: no `separate`)
    // keeps its own "body" line, the footer's PAGE fldSimple is the
    // placeholder (no reason) - the two never deduplicate (the
    // transparency report stays per-location). The footer's
    // non-evaluable STYLEREF keeps the part frontier.
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p><w:sectPr><w:footerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let footer = ftr(concat!(
        r#"<w:p><w:fldSimple w:instr=" PAGE "><w:r><w:t>7</w:t></w:r></w:fldSimple></w:p>"#,
        r#"<w:p><w:fldSimple w:instr=" STYLEREF 1 "><w:r><w:t>x</w:t></w:r></w:fldSimple></w:p>"#,
    ));
    let document = parse_parts(
        body,
        &rels(&[("rId7", "footer", "footer1.xml")]),
        &[("word/footer1.xml", footer.as_str())],
    );
    assert_eq!(
        locations(&document, &Feature::Field),
        vec!["body", "word/footer1.xml"]
    );
}

#[test]
fn table_in_part_parses_with_the_table_walker() {
    // DOCX-NEW causa 3b re-pin (errata of the T20a law): a `w:tbl`
    // inside a part is no longer an honest `Other(w:tbl)` reason -
    // the part vocabulary carries blocks, and the table parses with
    // the body's table walker. The old pin asserted the dropped
    // shape (locations == the part, paragraphs empty); the table
    // now lives in `blocks` (the hf_tables suite pins the geometry
    // and the discharged reason). What the walker itself reports -
    // a table without a grid - stays honest, still at the part.
    let body = r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let header = hdr(r#"<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#);
    let document = parse_parts(
        body,
        &rels(&[("rId7", "header", "header1.xml")]),
        &[("word/header1.xml", header.as_str())],
    );
    // The gridless table keeps the walker's own honest reason.
    assert_eq!(
        locations(&document, &Feature::Table),
        vec!["word/header1.xml"]
    );
    assert!(
        !locations(&document, &Feature::Other("w:tbl".to_owned())).contains(&"word/header1.xml"),
        "the generic part-table reason is gone"
    );
    // The part is still in the table, with no paragraph - and the
    // table is in the blocks view.
    let part = document
        .header_footer_parts
        .get("word/header1.xml")
        .expect("the part is parsed up to the table");
    assert!(part.paragraphs.is_empty());
    assert_eq!(part.blocks.len(), 1);
    assert!(matches!(part.blocks[0], docx_model::Block::Table(_)));
}

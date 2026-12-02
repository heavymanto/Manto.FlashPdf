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

//! L1 tests of the body fields (task T22c, campaign «50 uguali» -
//! laws C1/C2 of the `TMP\t22\t22c\passo0\verbale-passo0.md`): a
//! complex field with `separate` carries its cached result in the
//! runs between `separate` and `end`, and those runs flow as text;
//! a `w:fldSimple` carries its cached result in the child runs,
//! which flow as ordinary runs (properties included). A field with
//! no cached result - no `separate`, an empty cached region, a
//! simple field without child runs - keeps the honest
//! `Feature::Field` at "body". The parts keep the T20b laws
//! (control).

mod common;

use common::{W_NS, docx_with_parts, wrap_body};
use docx_model::{Block, Document, Feature, RunContent, parse};
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full document.
fn parse_body(inner: &str) -> Document {
    let package =
        Package::from_bytes(&common::docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The text of the first body paragraph, flattened from its runs.
fn paragraph_text(document: &Document) -> String {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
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

/// The unsupported features, for assertions.
fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

/// The locations the `Feature::Field` reason is reported at.
fn field_locations(document: &Document) -> Vec<&str> {
    document
        .unsupported_features()
        .iter()
        .filter(|found| found.feature == Feature::Field)
        .map(|found| found.location.as_str())
        .collect()
}

/// One complex field: `begin`, the instruction run, `separate`, the
/// cached runs (already wrapped by the caller) and `end`.
fn complex_field(instruction: &str, cached_runs: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve">{}</w:instrText></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"{}"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        ),
        instruction, cached_runs
    )
}

// --- the complex field (law C1) ---------------------------------------------

#[test]
fn complex_field_with_separate_flows_its_cached_result() {
    let field = complex_field(
        r#" DATE \@ "d MMMM yyyy" "#,
        r#"<w:r><w:rPr><w:noProof/></w:rPr><w:t>8 novembre 2026</w:t></w:r>"#,
    );
    let document = parse_body(&format!(
        r#"<w:p><w:r><w:t xml:space="preserve">Torino, </w:t></w:r>{field}</w:p>"#
    ));
    assert_eq!(paragraph_text(&document), "Torino, 8 novembre 2026");
    assert!(
        features(&document).is_empty(),
        "a field with a cached result reports nothing, got {:?}",
        features(&document)
    );
}

#[test]
fn instruction_region_never_flows_in_the_body() {
    // The runs between `begin` and `separate` are the instruction
    // region: literal text there must not render either.
    let document = parse_body(concat!(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
        r#"<w:r><w:t>nascosto</w:t></w:r>"#,
        r#"<w:r><w:instrText xml:space="preserve"> DATE </w:instrText></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
        r#"<w:r><w:t>visibile</w:t></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
    ));
    assert_eq!(paragraph_text(&document), "visibile");
    assert!(features(&document).is_empty());
}

#[test]
fn complex_field_without_separate_keeps_the_honest_reason() {
    let document = parse_body(concat!(
        r#"<w:p><w:r><w:t xml:space="preserve">Pagina </w:t></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
        r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
    ));
    assert_eq!(paragraph_text(&document), "Pagina ");
    assert_eq!(field_locations(&document), vec!["body"]);
}

#[test]
fn complex_field_with_an_empty_cached_result_keeps_the_honest_reason() {
    // `separate` with no visible content between it and `end`: the
    // cached result carries nothing to render - the engine cannot
    // evaluate the instruction, so the honest reason stands.
    let document = parse_body(&format!(r#"<w:p>{}</w:p>"#, complex_field(" DATE ", "")));
    assert_eq!(paragraph_text(&document), "");
    assert_eq!(field_locations(&document), vec!["body"]);
}

#[test]
fn nested_field_inside_the_cached_region_flows_both_results() {
    let inner = complex_field(" SEQ ", r#"<w:r><w:t>int</w:t></w:r>"#);
    let outer = complex_field(
        " IF ",
        &format!(r#"{inner}<w:r><w:t xml:space="preserve"> est</w:t></w:r>"#),
    );
    let document = parse_body(&format!(r#"<w:p>{outer}</w:p>"#));
    assert_eq!(
        paragraph_text(&document),
        "int est",
        "both cached regions flow, in order"
    );
    assert!(
        features(&document).is_empty(),
        "both fields carry a cached result, got {:?}",
        features(&document)
    );
}

// --- the simple field (law C2) ----------------------------------------------

#[test]
fn simple_field_flows_its_cached_runs() {
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">Torino, </w:t></w:r><w:fldSimple w:instr=" DATE "><w:r><w:t>8 novembre 2026</w:t></w:r></w:fldSimple></w:p>"#,
    );
    assert_eq!(paragraph_text(&document), "Torino, 8 novembre 2026");
    assert!(
        features(&document).is_empty(),
        "a simple field with a cached result reports nothing, got {:?}",
        features(&document)
    );
}

#[test]
fn simple_field_child_runs_keep_their_properties() {
    // The cached runs are ordinary runs: their rPr survives (here
    // bold, 8 pt) - the corpus shape carries `w:noProof`, the law
    // is property-agnostic.
    let document = parse_body(
        r#"<w:p><w:fldSimple w:instr=" TOC "><w:r><w:rPr><w:b/><w:sz w:val="16"/><w:szCs w:val="16"/></w:rPr><w:t>Indice del documento</w:t></w:r></w:fldSimple></w:p>"#,
    );
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    let cached = paragraph
        .runs
        .iter()
        .find(|run| {
            run.content
                .iter()
                .any(|content| matches!(content, RunContent::Text(text) if text == "Indice del documento"))
        })
        .expect("the cached run is a run of the paragraph");
    assert_eq!(cached.props.bold, Some(true));
    assert_eq!(cached.props.font_size.map(|size| size.get()), Some(16));
    assert!(features(&document).is_empty());
}

#[test]
fn empty_simple_field_keeps_the_honest_reason() {
    let document = parse_body(
        r#"<w:p><w:r><w:t xml:space="preserve">Pagina </w:t></w:r><w:fldSimple w:instr=" PAGE "/></w:p>"#,
    );
    assert_eq!(paragraph_text(&document), "Pagina ");
    assert_eq!(field_locations(&document), vec!["body"]);
}

#[test]
fn simple_field_inside_an_unseparated_region_stays_hidden() {
    // A simple field nested in the instruction region of a complex
    // field: its cached runs follow the enclosing law - nothing
    // flows until the enclosing field separates.
    let inner = r#"<w:fldSimple w:instr=" SEQ "><w:r><w:t>nascosto</w:t></w:r></w:fldSimple>"#;
    let document = parse_body(&format!(
        concat!(
            r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve"> IF </w:instrText></w:r>"#,
            r#"{}"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"<w:r><w:t>visibile</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
        ),
        inner
    ));
    assert_eq!(paragraph_text(&document), "visibile");
}

// --- the parts keep the T20b laws (law C3) ----------------------------------

/// A document whose body references one default footer part.
fn parse_footer(footer_inner: &str) -> Document {
    let body = concat!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p>"#,
        r#"<w:sectPr><w:footerReference w:type="default" r:id="rId7"/>"#,
        r#"<w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    );
    let rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId7" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/></Relationships>"#;
    let footer = format!(r#"<?xml version="1.0"?><w:ftr xmlns:w="{W_NS}">{footer_inner}</w:ftr>"#);
    let package = Package::from_bytes(&docx_with_parts(
        &wrap_body(body),
        rels,
        &[("word/footer1.xml", &footer)],
    ))
    .expect("package opens");
    parse(&package).expect("parse succeeds")
}

#[test]
fn page_fldsimple_in_a_part_is_the_per_page_placeholder() {
    // DOCX-NEW causa 16 re-pin (law L-PARTFLDSIMPLE, errata of the
    // T20b frontier): a PAGE `w:fldSimple` inside a footer part is
    // the per-page PLACEHOLDER - no honest reason (the engine
    // resolves the live value per page), the cached runs never flow
    // (the stale "1" is not rendered).
    let document = parse_footer(
        r#"<w:p><w:r><w:t xml:space="preserve">Pag. </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p>"#,
    );
    assert_eq!(field_locations(&document), Vec::<&str>::new());
    let part = document
        .header_footer_parts
        .get("word/footer1.xml")
        .expect("the footer part is parsed");
    let mut instructions = Vec::new();
    for paragraph in &part.paragraphs {
        for run in &paragraph.runs {
            for content in &run.content {
                if let RunContent::Field(field) = content {
                    instructions.push(field.instruction.clone());
                }
            }
        }
    }
    assert_eq!(instructions, vec![" PAGE ".to_string()]);
    let text: String = part
        .paragraphs
        .iter()
        .flat_map(|paragraph| paragraph.runs.iter())
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "Pag. ");
}

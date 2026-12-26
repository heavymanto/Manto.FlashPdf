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

//! L1 tests of the field evaluation in header/footer parts (task
//! T20b, campaign «50 uguali» - law L6 of the passo-0 verbale): a
//! complex field whose instruction is PAGE or NUMPAGES (first
//! whitespace token, case-insensitive) becomes a placeholder the
//! engine can evaluate per page - `RunContent::Field` emitted into
//! the run that carries the closing `fldChar end`, the cached
//! result runs dropped. Every other instruction (DATE, SEQ, ...)
//! keeps the honest `Feature::Field` at the part location. The body
//! follows T22c since the campaign batch: a field with a cached
//! result flows it as text (law C1), the honest reason standing
//! only for the fields without one.
//!
//! Law detail pinned at RED: the placeholder instruction is the
//! concatenation of the `w:instrText` runs of the field, trimmed at
//! both edges (the engine classifies on the first whitespace token,
//! so the raw edge whitespace carries no meaning).

mod common;

use common::{W_NS, docx_with_parts, wrap_body};
use docx_model::{Document, Feature, FieldRef, RunContent, parse};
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

/// A `w:ftr` part wrapping the given inner XML.
fn ftr(inner: &str) -> String {
    format!(r#"<?xml version="1.0"?><w:ftr xmlns:w="{W_NS}">{inner}</w:ftr>"#)
}

/// A centered footer paragraph with one complex field: the given
/// static prefix run, then `fldChar begin`, the instruction runs
/// (already wrapped in `w:instrText` by the caller), `fldChar
/// separate`, a cached result run and `fldChar end`. The end run
/// carries a distinctive 8 pt size so a test can pin where the
/// placeholder lands.
fn field_paragraph(prefix: &str, instr_runs: &str, cached: &str, end_rpr: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
            r#"{}"#,
            r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r>"#,
            r#"<w:r>{}<w:fldChar w:fldCharType="end"/></w:r>"#,
            r#"</w:p>"#,
        ),
        prefix, instr_runs, cached, end_rpr
    )
}

/// One instruction run with the raw text of `w:instrText`.
fn instr(text: &str) -> String {
    format!(r#"<w:r><w:instrText xml:space="preserve">{text}</w:instrText></w:r>"#)
}

/// The body that references one default footer part.
fn body_with_footer() -> String {
    concat!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p>"#,
        r#"<w:sectPr><w:footerReference w:type="default" r:id="rId7"/>"#,
        r#"<w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    )
    .to_string()
}

fn parse_footer(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_with_parts(
        &wrap_body(&body_with_footer()),
        &rels(&[("rId7", "footer", "footer1.xml")]),
        &[("word/footer1.xml", &ftr(inner))],
    ))
    .expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The single paragraph of the parsed footer part.
fn footer_paragraph(document: &Document) -> &docx_model::Paragraph {
    &document
        .header_footer_parts
        .get("word/footer1.xml")
        .expect("the footer part is parsed")
        .paragraphs[0]
}

/// The field placeholders of the footer paragraph, in run order.
fn placeholders(paragraph: &docx_model::Paragraph) -> Vec<&FieldRef> {
    paragraph
        .runs
        .iter()
        .flat_map(|run| {
            run.content.iter().filter_map(|content| match content {
                RunContent::Field(field) => Some(field),
                _ => None,
            })
        })
        .collect()
}

/// The visible text of the footer paragraph, flattened from its
/// runs.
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

fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

// --- PAGE/NUMPAGES become placeholders --------------------------------------

#[test]
fn page_field_in_footer_becomes_a_placeholder() {
    // L6: a complex PAGE field inside a footer part produces one
    // `RunContent::Field` placeholder (the engine evaluates it per
    // page) and reports nothing - PAGE is inside the T20b
    // perimeter.
    let document = parse_footer(&field_paragraph("Pagina ", &instr(" PAGE "), "9", ""));
    let placeholders = placeholders(footer_paragraph(&document));
    assert_eq!(
        placeholders.len(),
        1,
        "the PAGE field must become exactly one placeholder"
    );
    assert_eq!(placeholders[0].instruction, "PAGE");
    assert!(
        features(&document).is_empty(),
        "an evaluable field reports nothing, got {:?}",
        features(&document)
    );
}

#[test]
fn numpages_instruction_accumulates_across_instrtext_runs() {
    // The instruction can span several `w:instrText` runs and carry
    // switches: the placeholder keeps the concatenation, trimmed -
    // "NUMPAGES \\* MERGEFORMAT", never the cached "8".
    let document = parse_footer(&field_paragraph(
        "di ",
        &format!("{}{}", instr(" NUMPAGES"), instr(" \\* MERGEFORMAT ")),
        "8",
        "",
    ));
    let placeholders = placeholders(footer_paragraph(&document));
    assert_eq!(placeholders.len(), 1);
    assert_eq!(placeholders[0].instruction, "NUMPAGES \\* MERGEFORMAT");
    assert!(
        features(&document).is_empty(),
        "an evaluable field reports nothing, got {:?}",
        features(&document)
    );
}

#[test]
fn page_instruction_is_case_insensitive() {
    // The classification reads the first whitespace token
    // case-insensitively: " Page " is PAGE.
    let document = parse_footer(&field_paragraph("Pag. ", &instr(" Page "), "9", ""));
    let placeholders = placeholders(footer_paragraph(&document));
    assert_eq!(placeholders.len(), 1);
    assert!(
        features(&document).is_empty(),
        "a case variant of PAGE reports nothing, got {:?}",
        features(&document)
    );
}

#[test]
fn cached_result_runs_do_not_render_and_the_placeholder_sits_in_the_end_run() {
    // The cached value between `separate` and `end` never renders
    // (the engine evaluates fresh values), and the placeholder is
    // emitted into the run that carries the closing `fldChar end` -
    // pinned here by that run's distinctive 8 pt size.
    let document = parse_footer(&field_paragraph(
        "Pagina ",
        &instr(" PAGE "),
        "7",
        r#"<w:rPr><w:sz w:val="16"/><w:szCs w:val="16"/></w:rPr>"#,
    ));
    let paragraph = footer_paragraph(&document);
    assert_eq!(
        para_text(paragraph),
        "Pagina ",
        "the cached result must not survive as text"
    );
    let end_runs: Vec<&docx_model::Run> = paragraph
        .runs
        .iter()
        .filter(|run| run.props.font_size.map(|size| size.get()) == Some(16))
        .collect();
    assert_eq!(
        end_runs.len(),
        1,
        "the fixture writes exactly one 8 pt run (the end run)"
    );
    assert!(
        end_runs[0]
            .content
            .iter()
            .any(|content| matches!(content, RunContent::Field(_))),
        "the placeholder must sit in the run that closes the field"
    );
}

// --- every other instruction renders its cached result (T28x-c) --------------

#[test]
fn non_evaluable_part_field_flows_its_cached_result() {
    // T28x-c (the 7 commercial letters, measured black-box: LO
    // renders the CACHED result of a SECTIONPAGES footer field - a
    // lying cache "9" renders 9 on every page; only PAGE/NUMPAGES
    // are evaluated per page): a part field whose instruction is
    // not PAGE/NUMPAGES flows its cached result like the T22c body
    // law, and no placeholder exists. A DATE field follows the same
    // law here - LO evaluates DATE itself, so the parity gap is the
    // declared T24 channel lacuna, not a fallback reason.
    let document = parse_footer(&field_paragraph("del ", &instr(" DATE "), "10/11/2026", ""));
    let paragraph = footer_paragraph(&document);
    assert!(
        placeholders(paragraph).is_empty(),
        "a DATE field must not become a placeholder"
    );
    assert_eq!(
        para_text(paragraph),
        "del 10/11/2026",
        "the cached result flows as text"
    );
    assert!(
        features(&document).is_empty(),
        "a cached non-evaluable field reports nothing, got {:?}",
        features(&document)
    );
}

#[test]
fn sectionpages_part_field_flows_its_cached_result() {
    // The letters' footer shape: "di " + SECTIONPAGES with cached
    // "2" renders "di 2" (LO measured: SECTIONPAGES is not
    // evaluated, the cache renders).
    let document = parse_footer(&field_paragraph("di ", &instr(" SECTIONPAGES "), "2", ""));
    let paragraph = footer_paragraph(&document);
    assert!(placeholders(paragraph).is_empty());
    assert_eq!(para_text(paragraph), "di 2");
    assert!(features(&document).is_empty());
}

#[test]
fn part_field_without_a_cached_result_keeps_the_honest_reason() {
    // The T22c law C1 honesty half, extended to parts: a field that
    // closes without a cached result (no separate, or a separate
    // with no visible run) keeps the honest `Feature::Field` at the
    // part location.
    let empty_cache = concat!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
        r#"<w:r><w:t xml:space="preserve">del </w:t></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
        r#"<w:r><w:instrText xml:space="preserve"> DATE </w:instrText></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        r#"</w:p>"#,
    );
    let document = parse_footer(empty_cache);
    let paragraph = footer_paragraph(&document);
    assert!(placeholders(paragraph).is_empty());
    assert_eq!(para_text(paragraph), "del ");
    assert_eq!(
        document
            .unsupported_features()
            .iter()
            .filter(|found| found.feature == Feature::Field)
            .map(|found| found.location.as_str())
            .collect::<Vec<_>>(),
        vec!["word/footer1.xml"],
        "a field without a cached result keeps the honest reason"
    );
}

// --- the body flows the cached result (T22c) ---------------------------------

#[test]
fn body_complex_field_flows_the_cached_result() {
    // T22c (law C1): the body is inside the law now - the cached
    // text between `separate` and `end` flows as text, no
    // `Feature::Field` stands, and the body never carries a
    // placeholder (the engine evaluation is a parts law).
    let body = concat!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
        r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="separate"/></w:r>"#,
        r#"<w:r><w:t>9</w:t></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        r#"</w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    )
    .to_string();
    let package = Package::from_bytes(&docx_with_parts(&wrap_body(&body), &rels(&[]), &[]))
        .expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let docx_model::Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is a paragraph");
    };
    assert!(
        placeholders(paragraph).is_empty(),
        "a body field must not become a placeholder"
    );
    assert_eq!(
        para_text(paragraph),
        "testo9",
        "the cached body result flows"
    );
    assert!(
        document
            .unsupported_features()
            .iter()
            .all(|found| found.feature != Feature::Field),
        "a body field with a cached result reports nothing"
    );
}

/// One field run: its properties and its content.
fn field_run(rpr: &str, content: &str) -> String {
    format!("<w:r><w:rPr>{rpr}</w:rPr>{content}</w:r>")
}

/// A complex PAGE field whose runs declare the given properties; without
/// a separator the cached result is missing too.
fn formatted_field(instr: &str, separate: Option<&str>, end: &str) -> String {
    let mut field = field_run(
        r#"<w:sz w:val="70"/>"#,
        r#"<w:fldChar w:fldCharType="begin"/>"#,
    );
    field += &field_run(instr, "<w:instrText> PAGE </w:instrText>");
    if let Some(separate) = separate {
        field += &field_run(separate, r#"<w:fldChar w:fldCharType="separate"/>"#);
        field += &field_run(r#"<w:sz w:val="80"/>"#, "<w:t>7</w:t>");
    }
    field += &field_run(end, r#"<w:fldChar w:fldCharType="end"/>"#);
    format!("<w:p>{field}</w:p>")
}

#[test]
fn the_page_number_wears_the_format_of_its_instruction() {
    // L-FIELDFORMAT (R-13, `sonda233.py`, `sonda234.py`): the properties
    // of the instruction, completed by those of the separator, or of the
    // end when there is none. The cached result never counts.
    let size = |half_points: u32| format!(r#"<w:sz w:val="{half_points}"/>"#);
    let format = |instr: &str, separate: Option<&str>, end: &str| {
        let document = parse_footer(&formatted_field(instr, separate, end));
        let runs = &footer_paragraph(&document).runs;
        let run = runs
            .iter()
            .find(|run| matches!(run.content[..], [RunContent::Field(_)]))
            .expect("the placeholder");
        (run.props.font_size.map(|size| size.get()), run.props.bold)
    };
    let bold = "<w:b/>";
    let (a, b, c) = (size(20), size(30), size(40));
    assert_eq!(format(&a, Some(&b), &c), (Some(20), None));
    assert_eq!(format("", Some(&b), &c), (Some(30), None));
    assert_eq!(format("", Some(""), &c), (None, None));
    assert_eq!(format(bold, Some(&b), &c), (Some(30), Some(true)));
    assert_eq!(format(&a, Some(bold), &c), (Some(20), Some(true)));
    assert_eq!(format("", None, &c), (Some(40), None));
}

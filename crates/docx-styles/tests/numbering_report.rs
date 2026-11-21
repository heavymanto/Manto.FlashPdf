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

//! L1 tests of the transparency note of the numbering-indent
//! suppression (task T12f, interface I-03 amendment of 13 Nov
//! 2026): the report counts, at construction, the document
//! paragraphs whose resolved indent the dangling numPr drops. The
//! note follows the "report complete after construction" invariant
//! (I-03 Q1): `resolve_paragraph` never notes.

mod common;

use common::{THEME, numbered_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Paragraph};
use docx_styles::{StyleNote, StyleReport, Styles};
use ooxml_pkg::Package;

/// The probe styles of `tests/numbering.rs`, reduced to what the
/// note needs: docDefaults + Normal + ListParagraph (left=720).
fn styles_xml() -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US"/>"#,
            r#"</w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="ListParagraph">"#,
            r#"<w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:ind w:left="720"/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        common::W_NS
    )
}

/// numbering.xml defining numId 1 only: 102 dangles.
const NUMBERING: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:abstractNum w:abstractNumId="0">"#,
    r#"<w:multiLevelType w:val="singleLevel"/>"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
    r#"<w:lvlText w:val="·"/></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    r#"</w:numbering>"#,
);

fn open_styles(inner: &str) -> (Document, Styles) {
    let bytes = numbered_docx_with(
        &wrap_body(inner),
        Some(&styles_xml()),
        Some(THEME),
        Some(NUMBERING),
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    (document, styles)
}

fn paragraph(document: &Document, index: usize) -> &Paragraph {
    let Block::Paragraph(paragraph) = &document.sections[0].body[index] else {
        panic!("block {index} is not a paragraph");
    };
    paragraph
}

fn has_note(report: &StyleReport, note: &StyleNote) -> bool {
    report.notes.iter().any(|found| found == note)
}

#[test]
fn suppression_note_counts_dropped_chain_indents() {
    // Two ListParagraph paragraphs with a dangling numPr and no
    // direct indent: both chain indents drop, the report counts 2.
    let (document, styles) = open_styles(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="102"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="102"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>y</w:t></w:r></w:p>"#,
    ));
    // The note is complete after construction: no resolve call
    // needed (I-03 Q1 invariant). One resolve proves the paragraph
    // is counted only once.
    let _ = styles.resolve_paragraph(paragraph(&document, 0));
    assert!(has_note(
        styles.report(),
        &StyleNote::NumberingIndentSuppressed { count: 2 }
    ));
}

#[test]
fn no_suppression_note_without_dangling_numpr() {
    // A defined numId and a plain style paragraph suppress
    // nothing: no note.
    let (document, styles) = open_styles(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/></w:pPr>"#,
        r#"<w:r><w:t>y</w:t></w:r></w:p>"#,
    ));
    let _ = styles.resolve_paragraph(paragraph(&document, 0));
    assert!(
        !styles
            .report()
            .notes
            .iter()
            .any(|note| matches!(note, StyleNote::NumberingIndentSuppressed { .. }))
    );
}

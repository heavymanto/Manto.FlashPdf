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

//! L1 tests of the footnote/endnote model slice (task T21a, campaign
//! «50 uguali», cause C6 of the T18 diagnosis - model half of the
//! passo-0 verbale): `w:endnoteReference` parses to its run content,
//! the `word/footnotes.xml` / `word/endnotes.xml` parts are parsed
//! into the document (entry id, kind, paragraphs with the run
//! vocabulary), and - the I-02 amendment, docGrid/VertAlign pattern -
//! a fn/en **reference** is no longer an unsupported feature: the
//! model represents it, the honest reason moves to the engine walk
//! until T21b renders it. The separator boilerplate entries carry
//! the marker runs `w:separator`/`w:continuationSeparator`, skipped
//! and counted (verbale lacuna 2: parsed, never rendered). Fast lane.

mod common;

use common::{W_NS, docx_with_parts, wrap_body};
use docx_model::{Document, Feature, FootnoteId, NoteKind, RunContent, parse};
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

/// A `w:footnotes` part wrapping the given inner XML.
fn footnotes_xml(inner: &str) -> String {
    format!(r#"<?xml version="1.0"?><w:footnotes xmlns:w="{W_NS}">{inner}</w:footnotes>"#)
}

/// A `w:endnotes` part wrapping the given inner XML.
fn endnotes_xml(inner: &str) -> String {
    format!(r#"<?xml version="1.0"?><w:endnotes xmlns:w="{W_NS}">{inner}</w:endnotes>"#)
}

/// One `w:footnote` entry: id, optional `w:type`, inner XML.
fn footnote(id: i32, kind: Option<&str>, inner: &str) -> String {
    let kind_attr = kind
        .map(|kind| format!(r#" w:type="{kind}""#))
        .unwrap_or_default();
    format!(r#"<w:footnote w:id="{id}"{kind_attr}>{inner}</w:footnote>"#)
}

/// One `w:endnote` entry: id, optional `w:type`, inner XML.
fn endnote(id: i32, kind: Option<&str>, inner: &str) -> String {
    let kind_attr = kind
        .map(|kind| format!(r#" w:type="{kind}""#))
        .unwrap_or_default();
    format!(r#"<w:endnote w:id="{id}"{kind_attr}>{inner}</w:endnote>"#)
}

/// One note paragraph with two runs: a superscript number and the
/// note text (the campaign shape, census `census-footnotes.txt`).
fn note_para(number: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>{number}</w:t></w:r>"#,
            r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        number = number,
        text = text,
    )
}

/// The separator boilerplate paragraph (id -1): `after=0 line=240
/// auto` and the `w:separator` marker run.
fn separator_para() -> String {
    r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:separator/></w:r></w:p>"#
        .to_owned()
}

/// The continuation-separator boilerplate paragraph (id 0).
fn continuation_para() -> String {
    r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p>"#
        .to_owned()
}

fn parse_notes(body: &str, rels: &str, parts: &[(&str, &str)]) -> Document {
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

/// The run-content sequence of the first body paragraph.
fn first_runs(document: &Document) -> &[docx_model::Run] {
    let docx_model::Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("first block is not a paragraph");
    };
    &paragraph.runs
}

// --- the references ---------------------------------------------------------

#[test]
fn footnote_ref_marker_is_benign() {
    // DOCX-NEW causa 8 (law L-NOTEREF-BENIGN): the auto-number
    // marker `w:footnoteRef` inside a note entry is inert - the
    // number renders through the T21b synthetic mark (the measured
    // full-size law), so the element joins the benign allowlist:
    // counted, never a fallback reason. The same for
    // `w:endnoteRef`. RED: today the marker reports the honest
    // `Other(w:footnoteRef)` reason inside the note part.
    let document = parse_notes(
        r#"<w:p><w:r><w:t>a</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:footnoteReference w:id="2"/></w:r></w:p>"#,
        &rels(&[("rId4", "footnotes", "footnotes.xml")]),
        &[(
            "word/footnotes.xml",
            &footnotes_xml(&format!(
                "{}{}",
                footnote(-1, Some("separator"), &separator_para()),
                footnote(
                    2,
                    None,
                    r#"<w:p><w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> nota</w:t></w:r></w:p>"#,
                ),
            )),
        )],
    );
    assert!(
        !features(&document)
            .iter()
            .any(|feature| matches!(feature, Feature::Other(name) if name.contains("footnoteRef"))),
        "the marker is benign, found {:?}",
        features(&document)
    );
    assert!(
        document
            .skipped_elements()
            .iter()
            .any(|skipped| skipped.element == "w:footnoteRef"),
        "the marker stays counted in the transparency report"
    );
    // The note text still parses. (Fixture correction at GREEN:
    // the separator boilerplate is an entry too - the part carries
    // two, the real note is the id-2 one.)
    assert_eq!(document.footnotes.len(), 2);
    assert!(
        document.footnotes.iter().any(|note| note.id == 2),
        "the real note entry parses"
    );
}

#[test]
fn footnote_reference_is_parsed_and_not_unsupported() {
    // The I-02 amendment (docGrid/VertAlign pattern): the reference
    // is model vocabulary - the honest reason lives in the engine
    // walk until T21b renders the note.
    let document = parse_notes(
        r#"<w:p><w:r><w:t>a</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:footnoteReference w:id="2"/></w:r></w:p>"#,
        &rels(&[]),
        &[],
    );
    assert_eq!(
        first_runs(&document)[1].content[0],
        RunContent::FootnoteRef(FootnoteId(2))
    );
    assert!(
        !features(&document).contains(&&Feature::Footnote),
        "the reference must not be an unsupported feature, got {:?}",
        features(&document)
    );
}

#[test]
fn endnote_reference_parses_to_its_run_content() {
    // `w:endnoteReference` was not parsed at all (verbale par. 1):
    // it becomes its own run content, mirroring the footnote
    // reference, and never an unsupported feature.
    let document = parse_notes(
        r#"<w:p><w:r><w:t>a</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:endnoteReference w:id="3"/></w:r></w:p>"#,
        &rels(&[]),
        &[],
    );
    assert_eq!(
        first_runs(&document)[1].content[0],
        RunContent::EndnoteRef(FootnoteId(3))
    );
    assert!(
        !features(&document).contains(&&Feature::Endnote),
        "the endnote reference must not be an unsupported feature, got {:?}",
        features(&document)
    );
}

// --- the parts ---------------------------------------------------------------

#[test]
fn footnotes_part_entries_are_parsed() {
    // The document relationship finds the part; the entries keep
    // their id (signed: the separator is -1), their kind and their
    // paragraphs, in part order.
    let body = r#"<w:p><w:r><w:t>a</w:t></w:r></w:p>"#;
    let part = footnotes_xml(&concat_entries(&[
        footnote(-1, Some("separator"), &separator_para()),
        footnote(0, Some("continuationSeparator"), &continuation_para()),
        footnote(1, None, &note_para("1", " Prima nota.")),
    ]));
    let document = parse_notes(
        body,
        &rels(&[("rIdN1", "footnotes", "footnotes.xml")]),
        &[("word/footnotes.xml", part.as_str())],
    );
    assert_eq!(document.footnotes.len(), 3);
    assert_eq!(document.footnotes[0].id, -1);
    assert_eq!(document.footnotes[0].kind, NoteKind::Separator);
    assert_eq!(document.footnotes[1].id, 0);
    assert_eq!(document.footnotes[1].kind, NoteKind::ContinuationSeparator);
    assert_eq!(document.footnotes[2].id, 1);
    assert_eq!(document.footnotes[2].kind, NoteKind::Normal);
    assert_eq!(document.footnotes[2].paragraphs.len(), 1);
}

#[test]
fn endnotes_part_is_parsed() {
    // Same law on the endnote side: the relationship, the entries,
    // the kinds. The campaign corpus carries exactly one endnote
    // (leg-10, «i»).
    let body = r#"<w:p><w:r><w:t>a</w:t></w:r></w:p>"#;
    let part = endnotes_xml(&concat_entries(&[
        endnote(-1, Some("separator"), &separator_para()),
        endnote(0, Some("continuationSeparator"), &continuation_para()),
        endnote(1, None, &note_para("i", " Nota di chiusura.")),
    ]));
    let document = parse_notes(
        body,
        &rels(&[("rIdN1", "endnotes", "endnotes.xml")]),
        &[("word/endnotes.xml", part.as_str())],
    );
    assert_eq!(document.endnotes.len(), 3);
    assert_eq!(document.endnotes[2].id, 1);
    assert_eq!(document.endnotes[2].kind, NoteKind::Normal);
    assert_eq!(document.endnotes[2].paragraphs.len(), 1);
    assert!(document.footnotes.is_empty());
}

#[test]
fn absent_note_parts_are_empty_and_silent() {
    // No fn/en relationship: empty vectors, no report of any kind.
    let document = parse_notes(r#"<w:p><w:r><w:t>a</w:t></w:r></w:p>"#, &rels(&[]), &[]);
    assert!(document.footnotes.is_empty());
    assert!(document.endnotes.is_empty());
    assert!(
        features(&document).is_empty(),
        "no parts, no reasons, got {:?}",
        features(&document)
    );
}

#[test]
fn empty_selfclosing_notes_part_is_an_empty_part() {
    // Word writes empty parts as a self-closing root: a part with no
    // entries, not an error, and nothing reported. (The "referenced
    // part missing from the package" shape cannot be built here:
    // `ooxml-pkg` validates internal relationship targets at opening
    // and refuses the package first - I-01. The parser's defensive
    // skip stays, mirroring the T20a code shape, unpinned for the
    // same reason it is unpinned there.)
    let empty = format!(r#"<?xml version="1.0"?><w:footnotes xmlns:w="{W_NS}"/>"#);
    let document = parse_notes(
        r#"<w:p><w:r><w:t>a</w:t></w:r></w:p>"#,
        &rels(&[("rIdN1", "footnotes", "footnotes.xml")]),
        &[("word/footnotes.xml", empty.as_str())],
    );
    assert!(document.footnotes.is_empty());
    assert!(
        features(&document).is_empty(),
        "an empty part reports nothing, got {:?}",
        features(&document)
    );
}

// --- the note content ---------------------------------------------------------

#[test]
fn note_paragraphs_use_the_run_vocabulary() {
    // A note is a paragraph like any other: the same parser, the
    // same props (the superscript number of the campaign shape).
    let part = footnotes_xml(&concat_entries(&[footnote(
        1,
        None,
        &note_para("1", " Prima nota."),
    )]));
    let document = parse_notes(
        r#"<w:p><w:r><w:t>a</w:t></w:r></w:p>"#,
        &rels(&[("rIdN1", "footnotes", "footnotes.xml")]),
        &[("word/footnotes.xml", part.as_str())],
    );
    let paragraph = &document.footnotes[0].paragraphs[0];
    assert_eq!(paragraph.runs.len(), 2);
    assert!(
        paragraph.runs[0]
            .props
            .vert_align
            .is_some_and(|alignment| alignment == docx_model::VertAlign::Superscript)
    );
    assert_eq!(
        paragraph.runs[1]
            .content
            .iter()
            .filter_map(|content| match content {
                RunContent::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect::<String>(),
        " Prima nota."
    );
}

#[test]
fn separator_boilerplate_runs_are_benign() {
    // The `w:separator`/`w:continuationSeparator` marker runs of the
    // boilerplate entries carry no text and no layout meaning
    // (verbale lacuna 2): skipped and counted, never a fallback
    // reason - the honest report of a real Word package stays clean.
    let part = footnotes_xml(&concat_entries(&[
        footnote(-1, Some("separator"), &separator_para()),
        footnote(0, Some("continuationSeparator"), &continuation_para()),
        footnote(1, None, &note_para("1", " Prima nota.")),
    ]));
    let document = parse_notes(
        r#"<w:p><w:r><w:t>a</w:t></w:r></w:p>"#,
        &rels(&[("rIdN1", "footnotes", "footnotes.xml")]),
        &[("word/footnotes.xml", part.as_str())],
    );
    assert!(
        features(&document).is_empty(),
        "the boilerplate must not report, got {:?}",
        features(&document)
    );
    let skipped: Vec<_> = document
        .skipped_elements()
        .iter()
        .map(|found| (found.element.as_str(), found.count))
        .collect();
    assert!(skipped.contains(&("w:separator", 1)), "got {skipped:?}");
    assert!(
        skipped.contains(&("w:continuationSeparator", 1)),
        "got {skipped:?}"
    );
}

#[test]
fn unknown_element_in_a_note_is_honest_at_the_part_location() {
    // Anything the note vocabulary does not carry (a table inside a
    // note) is an honest `Feature::Other` located at the part's
    // canonical name - the header/footer law mirrored.
    let part = footnotes_xml(&concat_entries(&[footnote(
        1,
        None,
        r#"<w:tbl><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
    )]));
    let document = parse_notes(
        r#"<w:p><w:r><w:t>a</w:t></w:r></w:p>"#,
        &rels(&[("rIdN1", "footnotes", "footnotes.xml")]),
        &[("word/footnotes.xml", part.as_str())],
    );
    assert_eq!(
        locations(&document, &Feature::Other("w:tbl".to_owned())),
        vec!["word/footnotes.xml"]
    );
    // The entry is still parsed, with no paragraph.
    assert_eq!(document.footnotes.len(), 1);
    assert!(document.footnotes[0].paragraphs.is_empty());
}

/// Concatenate note entries (kept as a helper so the fixtures read
/// as a list).
fn concat_entries(entries: &[String]) -> String {
    entries.concat()
}

/// T31x (law L6bis, errata of T21b L6): the marker run of a note
/// (`w:footnoteRef` in the note's first paragraph) keeps its
/// character properties - the marker renders in the reference style
/// (`footnotemark`, superscript) as LibreOffice does in the L4-162
/// golden. The I-02 amendment `NoteEntry.mark_props`.
#[test]
fn note_marker_keeps_its_character_style() {
    let document = parse_notes(
        r#"<w:p><w:r><w:t>a</w:t></w:r><w:r><w:footnoteReference w:id="2"/></w:r></w:p>"#,
        &rels(&[("rId4", "footnotes", "footnotes.xml")]),
        &[(
            "word/footnotes.xml",
            &footnotes_xml(&footnote(
                2,
                None,
                r#"<w:p><w:pPr><w:pStyle w:val="footnotedescription"/></w:pPr><w:r><w:rPr><w:rStyle w:val="footnotemark"/></w:rPr><w:footnoteRef/></w:r><w:r><w:t xml:space="preserve"> nota</w:t></w:r></w:p>"#,
            )),
        )],
    );
    let entry = document
        .footnotes
        .iter()
        .find(|entry| entry.id == 2)
        .expect("the note entry parses");
    let mark = entry.mark_props.as_ref().expect("the marker run is kept");
    assert_eq!(mark.style_id.as_deref(), Some("footnotemark"));
}

/// L-NOTECUSTOM (R-27): the run says whether its reference brings a mark of
/// its own.
#[test]
fn a_reference_tells_whether_its_mark_follows() {
    let flag = |attribute: &str| {
        let body = format!(
            r#"<w:p><w:r><w:footnoteReference {attribute} w:id="1"/><w:t>*</w:t></w:r></w:p>"#
        );
        let document = parse_notes(&body, &rels(&[]), &[]);
        let docx_model::Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
            panic!("a paragraph");
        };
        paragraph.runs[0].custom_note_mark
    };
    assert!(flag(r#"w:customMarkFollows="1""#));
    assert!(flag(r#"w:customMarkFollows="true""#));
    assert!(!flag(r#"w:customMarkFollows="0""#));
    assert!(!flag(""));
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only, as published by the Free Software Foundation. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 tests of the legacy form checkbox (G3, law L-FORMCHECK,
//! `TMP\g3\formcheck\verbale.md`): a `w:checkBox` inside the `w:ffData`
//! of a complex field enters the vocabulary as `RunContent::CheckBox`
//! on the run that closes the field - the run LibreOffice resolves the
//! control font from (the sonda 3 probe: `sz` on the `end` run alone
//! moves the square). The checked flag reads `w:checked`/`w:default`
//! (val 0/false = unchecked). A `w:textInput` field (FORMTEXT) keeps
//! the honest `Feature::Field`: only the checkbox is modeled.
//!
//! RED stage: today the whole `w:ffData` subtree is consumed by the
//! `fldChar` skip and the field reports `Feature::Field`.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, CheckBox, Document, Feature, RunContent, parse};
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full document.
fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The run properties every field run carries (the L2-025 shape).
const RPR: &str = r#"<w:rFonts w:ascii="Arial" w:hAnsi="Arial"/>"#;

/// One full legacy checkbox field: `begin` carrying the `w:ffData`,
/// the instruction run, the empty middle run and the `end` run
/// (verbatim from L2-025's Check1).
fn checkbox_field(name: &str, default: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr>{RPR}</w:rPr>"#,
            r#"<w:fldChar w:fldCharType="begin"><w:ffData>"#,
            r#"<w:name w:val="{name}"/><w:enabled/>"#,
            r#"<w:calcOnExit w:val="0"/>"#,
            r#"<w:checkBox><w:sizeAuto/><w:default w:val="{default}"/></w:checkBox>"#,
            r#"</w:ffData></w:fldChar></w:r>"#,
            r#"<w:r><w:rPr>{RPR}</w:rPr>"#,
            r#"<w:instrText xml:space="preserve"> FORMCHECKBOX </w:instrText></w:r>"#,
            r#"<w:r><w:rPr>{RPR}</w:rPr></w:r>"#,
            r#"<w:r><w:rPr>{RPR}</w:rPr><w:fldChar w:fldCharType="end"/></w:r>"#,
        ),
        RPR = RPR,
        name = name,
        default = default,
    )
}

/// The run content of the paragraph's runs, for assertions.
fn contents(document: &Document) -> Vec<Vec<RunContent>> {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    paragraph
        .runs
        .iter()
        .map(|run| run.content.clone())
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

#[test]
fn checkbox_field_parses_onto_the_end_run() {
    // The law: the checkbox materializes on the run that closes the
    // field (the control-font owner, sonda 3), checked = the `default`
    // value, and the honest `Feature::Field` is discharged - the field
    // renders.
    let document = parse_body(&format!(
        r#"<w:p><w:r><w:rPr>{RPR}</w:rPr><w:t>before</w:t></w:r>{}</w:p>"#,
        checkbox_field("Check1", "0"),
    ));
    let contents = contents(&document);
    assert_eq!(contents.len(), 5, "text, begin, instr, empty, end");
    assert_eq!(
        contents[4],
        vec![RunContent::CheckBox(CheckBox { checked: false })],
        "the end run carries the checkbox"
    );
    assert!(
        contents[1..4].iter().all(|run| run.is_empty()),
        "the begin/instr/empty runs render nothing"
    );
    assert!(
        features(&document).is_empty(),
        "a rendered checkbox field reports nothing, got {:?}",
        features(&document)
    );
}

#[test]
fn checkbox_default_one_is_checked_and_text_input_stays_honest() {
    // `default val="1"` is the checked state; a FORMTEXT field (the
    // other `w:ffData` kind, L4-112 carries many) keeps the honest
    // `Feature::Field`.
    let document = parse_body(&format!(
        r#"<w:p>{}{}</w:p>"#,
        checkbox_field("Check2", "1"),
        concat!(
            r#"<w:r><w:fldChar w:fldCharType="begin"><w:ffData>"#,
            r#"<w:name w:val="Text1"/><w:enabled/>"#,
            r#"<w:calcOnExit w:val="0"/><w:textInput/></w:ffData></w:fldChar></w:r>"#,
            r#"<w:r><w:instrText xml:space="preserve"> FORMTEXT </w:instrText></w:r>"#,
            r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
        ),
    ));
    let contents = contents(&document);
    let checkbox = contents
        .iter()
        .flatten()
        .find_map(|content| match content {
            RunContent::CheckBox(checkbox) => Some(*checkbox),
            _ => None,
        })
        .expect("the checkbox parsed");
    assert!(checkbox.checked, "default val=1 is checked");
    assert_eq!(
        features(&document),
        vec![&Feature::Field],
        "the FORMTEXT field keeps the honest reason"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! L1 tests of the hidden run (L-FIX-210, verbale `TMP\fix-210\`): a
//! run whose OWN `w:rPr` carries `w:vanish` (ST_OnOff, a bare element
//! is on) is hidden text - LibreOffice does not print it (golden
//! L5-210: the `Betreff:` run is absent from the reference). A
//! paragraph-mark vanish (`w:pPr/w:rPr`) is inert for the text of its
//! runs (golden L6-241: `CHAPTER 1`, `Figure 1` render), so the
//! scoping is the run's own properties only.
//!
//! RED stage: today `w:vanish` is allowlisted and dropped, so the
//! hidden run flows as visible text.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, Document, RunContent, parse};
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full document.
fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The L5-210 shape: a run with a hidden text flag, followed by a
/// visible run in the same paragraph.
#[test]
fn a_run_with_vanish_produces_no_text() {
    let document = parse_body(concat!(
        r#"<w:p>"#,
        r#"<w:r><w:rPr><w:vanish/></w:rPr><w:t>Betreff:</w:t></w:r>"#,
        r#"<w:r><w:t>Dear</w:t></w:r>"#,
        r#"</w:p>"#,
    ));
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    assert_eq!(
        paragraph.runs[0].content,
        Vec::<RunContent>::new(),
        "a hidden run carries no text"
    );
    assert_eq!(
        paragraph.runs[1].content,
        vec![RunContent::Text("Dear".to_string())],
        "the visible run is untouched"
    );
}

/// `w:vanish w:val="0"` is an explicit off (ST_OnOff): the run is
/// visible.
#[test]
fn an_explicit_off_vanish_keeps_the_text() {
    let document = parse_body(concat!(
        r#"<w:p>"#,
        r#"<w:r><w:rPr><w:vanish w:val="0"/></w:rPr><w:t>Shown</w:t></w:r>"#,
        r#"</w:p>"#,
    ));
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    assert_eq!(
        paragraph.runs[0].content,
        vec![RunContent::Text("Shown".to_string())],
        "an explicit off keeps the run"
    );
}

/// The paragraph-mark vanish is inert for the text of its runs
/// (golden L6-241): the label renders.
#[test]
fn a_paragraph_mark_vanish_keeps_the_run_text() {
    let document = parse_body(concat!(
        r#"<w:p><w:pPr><w:rPr><w:vanish/></w:rPr></w:pPr>"#,
        r#"<w:r><w:t>CHAPTER</w:t></w:r></w:p>"#,
    ));
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    assert_eq!(
        paragraph.runs[0].content,
        vec![RunContent::Text("CHAPTER".to_string())],
        "the paragraph-mark vanish does not hide the run text"
    );
}

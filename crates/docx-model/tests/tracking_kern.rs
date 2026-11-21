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

//! L1 tests of the run character tracking and pair kerning parse
//! (task T12e, I-02 amendment ratified 13 Nov 2026): `w:rPr/w:spacing`
//! (character spacing, twentieths of a point) and `w:kern` parse
//! verbatim into `RunProps` - they leave the skipped-allowlist of the
//! rPr. The cascade belongs to `docx-styles` (I-03), the consumption
//! law (T1-T7/K1-K5) to shaping and composition.
//!
//! RED stage: compile-time (`RunProps::tracking`, `RunProps::kern`).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use ooxml_pkg::Package;

fn parse_run_props(inner: &str) -> docx_model::RunProps {
    let body = format!(r#"<w:p>{inner}</w:p>"#);
    let package = Package::from_bytes(&docx_bytes(&wrap_body(&body))).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let block = &document.sections[0].body[0];
    let docx_model::Block::Paragraph(paragraph) = block else {
        panic!("block 0 is not a paragraph");
    };
    paragraph.runs[0].props.clone()
}

fn skipped_count(document: &docx_model::Document, name: &str) -> Option<usize> {
    document
        .skipped_elements()
        .iter()
        .find(|element| element.element == name)
        .map(|element| element.count)
}

fn parse_document(inner: &str) -> docx_model::Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

#[test]
fn run_spacing_and_kern_parse_verbatim() {
    let props = parse_run_props(
        r#"<w:r><w:rPr><w:spacing w:val="5"/><w:kern w:val="28"/></w:rPr><w:t>AV</w:t></w:r>"#,
    );
    assert_eq!(props.tracking, Some(5), "w:spacing val in twentieths");
    assert_eq!(props.kern, Some(28), "w:kern val verbatim");
}

#[test]
fn run_kern_zero_is_a_value_not_an_absence() {
    // K1: the consumption is boolean (val > 0 = on), so an explicit
    // zero must survive the parse to override a style-declared kern.
    let props = parse_run_props(r#"<w:r><w:rPr><w:kern w:val="0"/></w:rPr><w:t>AV</w:t></w:r>"#);
    assert_eq!(props.kern, Some(0));
}

#[test]
fn run_negative_spacing_parses() {
    // T6: the law is linear, negative tracking is legal OOXML.
    let props =
        parse_run_props(r#"<w:r><w:rPr><w:spacing w:val="-10"/></w:rPr><w:t>AV</w:t></w:r>"#);
    assert_eq!(props.tracking, Some(-10));
}

#[test]
fn run_without_spacing_and_kern_stays_undeclared() {
    let props = parse_run_props(r#"<w:r><w:rPr><w:b/></w:rPr><w:t>AV</w:t></w:r>"#);
    assert_eq!(props.tracking, None);
    assert_eq!(props.kern, None);
}

#[test]
fn run_spacing_and_kern_leave_the_skipped_epilogue() {
    // The two elements were counted as skipped (`w:rPr/w:spacing`,
    // `w:kern`) before T12e; parsed properties must not be.
    let document = parse_document(
        r#"<w:r><w:rPr><w:spacing w:val="5"/><w:kern w:val="28"/></w:rPr><w:t>AV</w:t></w:r>"#,
    );
    assert_eq!(
        skipped_count(&document, "w:rPr/w:spacing"),
        None,
        "the run w:spacing is parsed, not skipped"
    );
    assert_eq!(
        skipped_count(&document, "w:kern"),
        None,
        "w:kern is parsed, not skipped"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! N2-3 stage A of `w:type` (laws L-WT1..L-WT6,
//! `TMP\docx-new2\verbale-n2-4.md`, probes `gen_probe_wtype*.py`):
//! the section-break kind enters the vocabulary. `continuous` is
//! the modeled change (the flow continues on the same page); the
//! explicit `nextPage` is the ECMA default (inert, benign); the
//! golden master treats `oddPage` exactly like nextPage in both
//! probed break positions (L-WT6, no canonical skip) - benign
//! next-page too. `evenPage` has zero instances in the park and no
//! measurement: the honest reason survives.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Document, Feature, SectionBreakKind};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn has_wtype_reason(document: &Document) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:type"))
}

#[test]
fn continuous_is_parsed() {
    // L-WT1: the flow continues on the same page.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:type w:val="continuous"/></w:sectPr>"#,
    );
    assert_eq!(
        document.sections[0].break_kind,
        SectionBreakKind::Continuous
    );
    assert!(!has_wtype_reason(&document));
}

#[test]
fn default_is_next_page() {
    // No `w:type`: the ECMA default (the current behavior).
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].break_kind, SectionBreakKind::NextPage);
}

#[test]
fn explicit_next_page_is_benign() {
    // The explicit default is inert - benign, skipped and counted.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:type w:val="nextPage"/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].break_kind, SectionBreakKind::NextPage);
    assert!(!has_wtype_reason(&document));
}

#[test]
fn odd_page_is_a_benign_next_page() {
    // L-WT6: the golden master treats oddPage exactly like
    // nextPage in both probed break positions - no canonical skip.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:type w:val="oddPage"/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].break_kind, SectionBreakKind::NextPage);
    assert!(!has_wtype_reason(&document));
}

#[test]
fn even_page_stays_honest() {
    // Zero instances, no measurement: the honest reason survives.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:type w:val="evenPage"/></w:sectPr>"#,
    );
    assert!(
        has_wtype_reason(&document),
        "an unmeasured break kind keeps its reason"
    );
}

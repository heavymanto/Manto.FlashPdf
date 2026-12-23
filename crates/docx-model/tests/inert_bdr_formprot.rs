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

//! L-DIAG-203 (`TMP\diag-203\`): the inert forms of `w:formProt` and
//! of the run `w:bdr` are benign, skipped and counted, never
//! `Feature::Other`. Evidence: the A/B of L4-114 with both elements
//! stripped renders a byte-identical PDF (same SHA256), and the
//! census of the G3 corpus finds `w:formProt` only as `val="0"` and
//! `w:bdr` only as `none`/`nil`. The active forms keep the honest
//! reason: a live form protection and a styled border do change the
//! page.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Document, Feature};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn skipped_count(document: &Document, element: &str) -> usize {
    document
        .skipped_elements()
        .iter()
        .find(|skipped| skipped.element == element)
        .map(|skipped| skipped.count)
        .unwrap_or(0)
}

fn has_unsupported(document: &Document, name: &str) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(found.feature, Feature::Other(ref feature) if feature == name))
}

#[test]
fn inert_form_protection_is_skipped_and_counted() {
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:formProt w:val="0"/></w:sectPr>"#,
    );
    assert_eq!(skipped_count(&document, "w:formProt"), 1);
    assert!(
        !has_unsupported(&document, "w:formProt"),
        "an inert formProt must not be an unsupported feature"
    );
}

#[test]
fn active_form_protection_stays_unsupported() {
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:formProt w:val="1"/></w:sectPr>"#,
    );
    assert!(
        has_unsupported(&document, "w:formProt"),
        "a live form protection changes the page and keeps its reason"
    );
}

#[test]
fn inert_run_border_is_skipped_and_counted() {
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:bdr w:val="none" w:sz="0" w:space="0" w:color="auto" w:frame="1"/></w:rPr><w:t>Bib</w:t></w:r></w:p>"#,
    );
    assert_eq!(skipped_count(&document, "w:bdr"), 1);
    assert!(
        !has_unsupported(&document, "w:bdr"),
        "an inert run border must not be an unsupported feature"
    );
}

#[test]
fn styled_run_border_stays_unsupported() {
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:bdr w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:rPr><w:t>Bib</w:t></w:r></w:p>"#,
    );
    assert!(
        has_unsupported(&document, "w:bdr"),
        "a drawn run border changes the page and keeps its reason"
    );
}

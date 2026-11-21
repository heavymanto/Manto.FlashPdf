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

//! L1 tests of the Word-comment marker allowlist (micro-task
//! «commenti Word» of the quality series 1, leg-10; verbale
//! `TMP/commenti/passo0/verbale-passo0.md`, no LibreOffice source
//! read):
//!
//! - `w:commentRangeStart` / `w:commentRangeEnd` sit between the
//!   runs of the paragraphs they span, `w:commentReference` inside
//!   its own rStyle run (sonda 2, the exact leg-10 shape);
//! - LibreOffice headless does NOT render the comment: its text is
//!   absent from the golden pdf and no anchor ink appears (sonda 1),
//!   so the markers are zero-width and benign, skipped and
//!   counted like the other allowlist entries, never a fallback
//!   reason;
//! - the text inside the range flows intact across the markers
//!   (the runs are ordinary runs);
//! - `word/comments.xml` stays unread (declared lacuna L3: neither
//!   side renders the comment).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::Document;
use docx_model::parse;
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

#[test]
fn comment_markers_are_skipped_and_never_a_reason() {
    // The leg-10 shape (sonda 2): the range starts after the first
    // paragraph's run, ends before the reference run of the second
    // paragraph. Three markers, zero width, zero ink - LibreOffice
    // headless does not render the comment, so the markers must not
    // appear in the unsupported list.
    let document = parse_body(concat!(
        r#"<w:p><w:r><w:t>alpha</w:t></w:r><w:commentRangeStart w:id="1"/></w:p>"#,
        r#"<w:p><w:r><w:t>beta</w:t></w:r><w:commentRangeEnd w:id="1"/>"#,
        r#"<w:r><w:rPr><w:rStyle w:val="Rimandocommento"/></w:rPr>"#,
        r#"<w:commentReference w:id="1"/></w:r></w:p>"#
    ));
    assert_eq!(
        skipped_count(&document, "w:commentRangeStart"),
        1,
        "the range start is counted as skipped"
    );
    assert_eq!(
        skipped_count(&document, "w:commentRangeEnd"),
        1,
        "the range end is counted as skipped"
    );
    assert_eq!(
        skipped_count(&document, "w:commentReference"),
        1,
        "the reference is counted as skipped"
    );
    assert!(
        document.unsupported_features().is_empty(),
        "comment markers are benign: never a fallback reason"
    );
}

#[test]
fn the_text_inside_the_comment_range_flows() {
    // L2: the runs inside the range are ordinary runs - the text
    // crosses the markers intact and the reference run adds nothing
    // (it carries no w:t).
    let document = parse_body(concat!(
        r#"<w:p><w:r><w:t>alpha</w:t></w:r><w:commentRangeStart w:id="1"/></w:p>"#,
        r#"<w:p><w:r><w:t>beta</w:t></w:r><w:commentRangeEnd w:id="1"/>"#,
        r#"<w:r><w:rPr><w:rStyle w:val="Rimandocommento"/></w:rPr>"#,
        r#"<w:commentReference w:id="1"/></w:r></w:p>"#
    ));
    let paragraphs: Vec<String> = document
        .text_paragraphs()
        .into_iter()
        .map(|p| p.text)
        .collect();
    assert_eq!(paragraphs, vec!["alpha".to_string(), "beta".to_string()]);
}

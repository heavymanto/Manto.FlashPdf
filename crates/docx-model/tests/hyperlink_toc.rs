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

//! L1 tests of the TOC hyperlink flag (task L-DIAG-207, law L-TOCLINK,
//! measured on the LO golden master by the four-form probe
//! `TMP\diag-207\probe-anchor`): an internal `w:hyperlink w:anchor`
//! inside an open `TOC` field is not a styled hyperlink - LibreOffice
//! renders its runs with the plain character formatting, no blue
//! colour and no underline. Every other shape keeps the styled
//! hyperlink: an external link, and an anchor outside any TOC field.

mod common;

use common::wrap_body;
use docx_model::{Block, Document, Hyperlink, RunContent, parse};
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full document.
fn parse_body(inner: &str) -> Document {
    let package =
        Package::from_bytes(&common::docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The hyperlinks of the first body paragraph, in document order.
fn hyperlinks(document: &Document) -> Vec<&Hyperlink> {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Hyperlink(link) => Some(link),
            _ => None,
        })
        .collect()
}

#[test]
fn an_anchor_inside_an_open_toc_field_is_flagged() {
    let document = parse_body(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:hyperlink w:anchor="_Toc1" w:history="1"><w:r><w:t>Intro</w:t></w:r></w:hyperlink><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
    );
    let links = hyperlinks(&document);
    assert_eq!(links.len(), 1);
    assert!(links[0].in_toc, "the TOC anchor carries the flag");
}

#[test]
fn an_anchor_outside_any_field_is_not_flagged() {
    let document = parse_body(
        r#"<w:p><w:hyperlink w:anchor="_Bm1" w:history="1"><w:r><w:t>Plain</w:t></w:r></w:hyperlink></w:p>"#,
    );
    let links = hyperlinks(&document);
    assert_eq!(links.len(), 1);
    assert!(!links[0].in_toc, "an anchor outside a TOC is styled");
}

#[test]
fn an_external_link_inside_a_toc_field_is_not_flagged() {
    let document = parse_body(
        r#"<w:p><w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TOC \o "1-3" \h \z \u </w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:hyperlink r:id="rIdExt"><w:r><w:t>Ext</w:t></w:r></w:hyperlink><w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#,
    );
    let links = hyperlinks(&document);
    assert_eq!(links.len(), 1);
    assert!(
        !links[0].in_toc,
        "the external link keeps the styled hyperlink"
    );
}

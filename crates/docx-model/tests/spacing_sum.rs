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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the settings slice (G3 batch 1, law L-SPACINGSUM of
//! `TMP\g3\diag-pagina\verbale.md`): the
//! `w:doNotUseHTMLParagraphAutoSpacing` switch of `word/settings.xml` -
//! with the flag on, LibreOffice takes the paragraph boundary spacing
//! as `after + before` (SUM) instead of `max(after, before)` (R-04 D1
//! without the flag; the measured L4-160 pitch 38.3 pt vs our 32.3,
//! +6.0 pt = 120 tw per question/answer couple). The settings part is
//! config, not content: nothing it carries besides the flag ever
//! reports an unsupported feature. Fast lane.
//!
//! RED stage: compile-time E0560 - the
//! `Document::do_not_use_html_paragraph_auto_spacing` field does not
//! exist yet (I-02 amendment, the `even_and_odd_headers` precedent of
//! T28d).

mod common;

use common::{W_NS, docx_with_parts, wrap_body};
use docx_model::parse;
use ooxml_pkg::Package;

/// A document rels XML whose `rId10` points at the settings part.
fn rels_with_settings() -> String {
    r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId10" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings" Target="settings.xml"/></Relationships>"#
        .to_owned()
}

/// An empty rels XML (no settings relationship at all).
fn rels_empty() -> String {
    r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"></Relationships>"#
        .to_owned()
}

/// A `w:settings` part wrapping the given inner XML.
fn settings(inner: &str) -> String {
    format!(r#"<?xml version="1.0"?><w:settings xmlns:w="{W_NS}">{inner}</w:settings>"#)
}

/// One minimal body carrying the default sectPr.
fn body() -> String {
    wrap_body(common::DEFAULT_SECTPR)
}

#[test]
fn do_not_use_html_paragraph_auto_spacing_element_sets_the_flag() {
    // The bare element switches the sum boundary on (the L4-160
    // shape: the only carrier of the 14 diagnosed documents).
    let docx = docx_with_parts(
        &body(),
        &rels_with_settings(),
        &[(
            "word/settings.xml",
            &settings(r#"<w:zoom w:percent="100"/><w:doNotUseHTMLParagraphAutoSpacing/>"#),
        )],
    );
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert!(
        document.do_not_use_html_paragraph_auto_spacing,
        "the bare w:doNotUseHTMLParagraphAutoSpacing element switches the flag on"
    );
    assert!(
        document.unsupported_features().is_empty(),
        "the settings part is config, not content: no honest reason from it"
    );
}

#[test]
fn false_value_missing_element_and_missing_part_leave_the_flag_off() {
    // `w:val="false"` is an ST_OnOff off value; a settings part
    // without the element, and no settings part at all, keep the
    // R-04 D1 max law (the default of every other corpus document).
    let docx = docx_with_parts(
        &body(),
        &rels_with_settings(),
        &[(
            "word/settings.xml",
            &settings(r#"<w:doNotUseHTMLParagraphAutoSpacing w:val="false"/>"#),
        )],
    );
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert!(
        !document.do_not_use_html_paragraph_auto_spacing,
        "w:val=\"false\" keeps the flag off"
    );

    let docx = docx_with_parts(
        &body(),
        &rels_with_settings(),
        &[(
            "word/settings.xml",
            &settings(r#"<w:zoom w:percent="100"/><w:defaultTabStop w:val="708"/>"#),
        )],
    );
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert!(
        !document.do_not_use_html_paragraph_auto_spacing,
        "a settings part without the element leaves the flag off"
    );

    let docx = docx_with_parts(&body(), &rels_empty(), &[]);
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert!(
        !document.do_not_use_html_paragraph_auto_spacing,
        "no settings part leaves the flag off"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the settings slice (task T28d, DOCK-ADV series, cause
//! C-H1): the `w:evenAndOddHeaders` flag of `word/settings.xml` -
//! the switch that activates the `even` header/footer references
//! (law HF-L2 of the passo-0 verbale). The settings part is config,
//! not content: nothing it carries besides the flag ever reports an
//! unsupported feature. Fast lane.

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
fn even_and_odd_headers_element_sets_the_flag() {
    let docx = docx_with_parts(
        &body(),
        &rels_with_settings(),
        &[("word/settings.xml", &settings(r#"<w:evenAndOddHeaders/>"#))],
    );
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert!(
        document.even_and_odd_headers,
        "the bare w:evenAndOddHeaders element switches the even variants on"
    );
}

#[test]
fn explicit_false_value_keeps_the_flag_off() {
    let docx = docx_with_parts(
        &body(),
        &rels_with_settings(),
        &[(
            "word/settings.xml",
            &settings(r#"<w:evenAndOddHeaders w:val="false"/>"#),
        )],
    );
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert!(
        !document.even_and_odd_headers,
        "w:val=\"false\" is an ST_OnOff off value: the flag stays off"
    );
}

#[test]
fn settings_part_without_the_element_leaves_the_flag_off() {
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
        !document.even_and_odd_headers,
        "a settings part without the element leaves the flag off"
    );
    assert!(
        document.unsupported_features().is_empty(),
        "the settings part is config, not content: no honest reason from it"
    );
}

#[test]
fn missing_settings_part_leaves_the_flag_off() {
    let docx = docx_with_parts(&body(), &rels_empty(), &[]);
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert!(
        !document.even_and_odd_headers,
        "no settings part: the flag defaults off (the DOCK-ADV shape)"
    );
}

#[test]
fn default_tab_stop_is_read_from_settings() {
    // DOCX-NEW causa 13 (law L-NUMTAB): the default tab grid step of
    // the numbering tab - the declared `w:defaultTabStop` in twips
    // (the DOCX-NEW corpus splits between 708 and 720; the parametric
    // probe measures the grid following the declaration exactly).
    let docx = docx_with_parts(
        &body(),
        &rels_with_settings(),
        &[(
            "word/settings.xml",
            &settings(r#"<w:defaultTabStop w:val="708"/>"#),
        )],
    );
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert_eq!(
        document.default_tab_stop,
        Some(708),
        "the declared defaultTabStop reaches the document"
    );
}

#[test]
fn default_tab_stop_absent_reads_half_an_inch() {
    // A settings part without the declaration reads 720 tw; no part at
    // all reads `None` - the caller applies LibreOffice's metric fallback
    // (1.25 cm = 709 tw, the c9 probe evidence). L-TABSTEP (R-20).
    let docx = docx_with_parts(
        &body(),
        &rels_with_settings(),
        &[(
            "word/settings.xml",
            &settings(r#"<w:zoom w:percent="100"/>"#),
        )],
    );
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert_eq!(
        document.default_tab_stop,
        Some(720),
        "an absent declaration reads half an inch"
    );
    let docx = docx_with_parts(&body(), &rels_empty(), &[]);
    let package = Package::from_bytes(&docx).expect("open");
    let document = parse(&package).expect("parse");
    assert_eq!(
        document.default_tab_stop, None,
        "no settings part reads None"
    );
}

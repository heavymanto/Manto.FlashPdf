// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! N2-3 stage A (laws L-PN1..L-PN4, `TMP\docx-new2\verbale-n2-3.md`,
//! probe `gen_probe_pgnum.py`): `w:pgNumType` enters the section
//! vocabulary - `w:start` (the numbering restarts from N, measured
//! 5,6 on the LO golden) and `w:fmt` (the number's shape, measured
//! lowerRoman start=10 -> x, xi). The element is inert when it
//! carries no attribute (`w:start="1"` with decimal shape is the
//! document's own default when the section naturally starts at 1 -
//! the engine decides that at stage B). An unknown `w:fmt` value
//! stays an honest `Feature::Other` forever; a parseable
//! declaration keeps its honest reason until stage B serves the
//! page evaluation (the reason MOVES, it never disappears in a
//! commit the walk cannot honor yet - the T21a pattern).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Document, Feature, PageNumFmt};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn has_pgnum_reason(document: &Document) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pgNumType"))
}

#[test]
fn start_is_parsed_into_the_section() {
    // L-PN1: `w:start="5"` restarts the section numbering at 5.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgNumType w:start="5"/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].page_num_start, Some(5));
}

#[test]
fn start_is_none_without_the_element() {
    // L-PN3: no `w:pgNumType`, no restart - the numbering continues.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].page_num_start, None);
    assert_eq!(document.sections[0].page_num_fmt, PageNumFmt::Decimal);
}

#[test]
fn lower_roman_fmt_is_parsed() {
    // L-PN2: the shape of the number, the render_counter formats.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgNumType w:fmt="lowerRoman" w:start="10"/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].page_num_fmt, PageNumFmt::LowerRoman);
    assert_eq!(document.sections[0].page_num_start, Some(10));
}

#[test]
fn a_parseable_declaration_carries_no_parser_reason() {
    // Errata of the stage A pin (documented in the stage B GREEN):
    // the reason MOVED with the service - the engine's page
    // evaluation serves a parseable start/fmt, so the parser emits
    // nothing for it. The honest reason survives only for a `w:fmt`
    // the render does not know (the test below).
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgNumType w:start="5"/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].page_num_start, Some(5));
    assert!(
        !has_pgnum_reason(&document),
        "a served declaration carries no parser reason"
    );
}

#[test]
fn unknown_fmt_stays_honest() {
    // A format the render does not know is the honest reason,
    // forever (no modeling, no silent drop).
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgNumType w:fmt="chicago"/></w:sectPr>"#,
    );
    assert!(has_pgnum_reason(&document));
}

#[test]
fn an_attributeless_pgnumtype_is_benign() {
    // L-PN4 pure: no attribute, nothing to honor - skipped and
    // counted like the other benign elements.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgNumType/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].page_num_start, None);
    assert!(!has_pgnum_reason(&document));
    let count = document
        .skipped_elements()
        .iter()
        .find(|skipped| skipped.element == "w:pgNumType")
        .map(|skipped| skipped.count)
        .unwrap_or(0);
    assert_eq!(count, 1);
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3a (G3, law L-LN, `TMP\g3\verbale-c3-passo0.md`): the line
//! numbering of `w:lnNumType` enters the section vocabulary.
//!
//! The measured law (the golden masters of the 13 carrier
//! documents, all `countBy="1" restart="continuous"`): every
//! placed body line carries the next number, the count never
//! resets across pages, and the number column hangs left of the
//! text edge. `newSection` and any other unmeasured restart stays
//! the honest `Feature::Other` reason - the element is served only
//! when the vocabulary can honor it.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Document, Feature, LineNumberRestart, LineNumbering};
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn has_lnnum_reason(document: &Document) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:lnNumType"))
}

#[test]
fn count_by_and_continuous_parse() {
    // L-LN2/L-LN5: the declaration the whole carrier park uses -
    // every line, the count never resets.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:lnNumType w:countBy="1" w:restart="continuous"/></w:sectPr>"#,
    );
    assert_eq!(
        document.sections[0].line_numbering,
        Some(LineNumbering {
            count_by: 1,
            restart: LineNumberRestart::Continuous,
            // LNNUM-DRIFT errata of L-LN4: the absent `w:distance`
            // defaults to 283tw (0.5cm quantized), not 280.
            distance_tw: Twips::new(283),
        })
    );
}

#[test]
fn distance_and_new_page_parse() {
    // L-LN4: the explicit column gap; L-LN2: the per-page restart.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:lnNumType w:countBy="5" w:restart="newPage" w:distance="360"/></w:sectPr>"#,
    );
    assert_eq!(
        document.sections[0].line_numbering,
        Some(LineNumbering {
            count_by: 5,
            restart: LineNumberRestart::NewPage,
            distance_tw: Twips::new(360),
        })
    );
}

#[test]
fn a_bare_element_turns_numbering_on_with_defaults() {
    // The presence of the element is the switch: a bare
    // `<w:lnNumType/>` numbers every line at the default gap. The
    // default is 283tw (LNNUM-DRIFT errata of L-LN4, 0.5cm
    // quantized: measured exactly on both real carriers - the golden
    // right edge 57.95 against the 72.10 text left - and confirmed
    // by the LO matrix at distance 0/360/720, all exact; the old
    // 280tw was a quantized reading, `TMP\g3\lnnumdrift\
    // verbale-passo0.md` section 2).
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:lnNumType/></w:sectPr>"#,
    );
    assert_eq!(
        document.sections[0].line_numbering,
        Some(LineNumbering {
            count_by: 1,
            restart: LineNumberRestart::Continuous,
            distance_tw: Twips::new(283),
        })
    );
}

#[test]
fn unknown_restart_stays_honest() {
    // `newSection` has no measurement and no model: the honest
    // reason survives, the section stays unnumbered.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:lnNumType w:restart="newSection"/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].line_numbering, None);
    assert!(
        has_lnnum_reason(&document),
        "an unmodeled restart keeps its honest reason"
    );
}

#[test]
fn absent_element_is_none_without_reasons() {
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    );
    assert_eq!(document.sections[0].line_numbering, None);
    assert!(!has_lnnum_reason(&document));
}

#[test]
fn a_served_declaration_carries_no_parser_reason() {
    // The T21a pattern: the reason moves with the service. The
    // assembly serves a parseable declaration, so the parser
    // emits nothing for it.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:lnNumType w:countBy="1" w:restart="continuous"/></w:sectPr>"#,
    );
    assert!(document.sections[0].line_numbering.is_some());
    assert!(
        !has_lnnum_reason(&document),
        "a served declaration carries no parser reason"
    );
}

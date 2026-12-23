// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS OF A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the sectPr merge laws (task T28x, verbale
//! `TMP\t28\t28x\verbale-passo0.md`, ratifica differita):
//!
//! - L1: top-level `w:sectPr` elements do not close sections; they
//!   merge, per element, into the final section's properties (the
//!   last carrier of an element wins; absent elements keep the
//!   earlier value);
//! - L2: a section whose merged sectPr carries no `w:pgSz` gets
//!   Letter 12240x15840 (no inheritance across sections);
//! - L3: attributes missing from the winning `w:pgMar` default to
//!   1440 twips (top/right/bottom/left).
//!
//! All values measured black-box on the LO golden master (probes
//! P1-P7, `TMP\t28\t28x\laws*-probe.txt`).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::Document;
use docx_model::parse;
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

/// The two adjacent top-level sectPrs of the new commercial
/// letters: A carries the full setup, B (trailing) only a partial
/// pgMar.
const A_FULL: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="2410" w:right="567" w:bottom="1701" w:left="567" w:header="680" w:footer="602" w:gutter="0"/><w:titlePg/></w:sectPr>"#;
const B_LR: &str = r#"<w:sectPr><w:pgMar w:right="668" w:left="668" w:header="842" w:footer="490" w:gutter="0"/></w:sectPr>"#;
const PARAS: &str = r#"<w:p><w:r><w:t>uno</w:t></w:r></w:p><w:p><w:r><w:t>due</w:t></w:r></w:p>"#;
const B_TOP: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838" w:code="9"/><w:pgMar w:top="1644" w:right="1134" w:bottom="1134" w:left="1134" w:header="567" w:footer="567" w:gutter="0"/><w:titlePg/></w:sectPr>"#;
const A4_SECTPR_FULL_MAR: &str = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1418" w:right="1134" w:bottom="1418" w:left="1134" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr>"#;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

#[test]
fn adjacent_top_level_sectprs_merge_into_one_section() {
    // P2-pair: A full + B left/right-only, no content between them.
    let document = parse_body(&format!("{PARAS}{A_FULL}{B_LR}"));
    assert_eq!(
        document.sections.len(),
        1,
        "two adjacent top-level sectPrs describe ONE section"
    );
    let page = &document.sections[0].page;
    assert_eq!(
        page.width,
        Twips::new(11906),
        "pgSz from A (B carries none)"
    );
    assert_eq!(page.height, Twips::new(16838));
    assert_eq!(page.margins.left, Twips::new(668), "pgMar from B wholesale");
    assert_eq!(page.margins.right, Twips::new(668));
    assert_eq!(
        page.margins.top,
        Twips::new(1440),
        "B's pgMar missing top -> 1440, not A's 2410 (L3)"
    );
    assert_eq!(page.margins.bottom, Twips::new(1440));
    assert!(
        document.sections[0].title_page,
        "titlePg from A survives the merge"
    );
}

#[test]
fn mid_body_top_level_sectpr_does_not_split() {
    // P5-split: content AFTER a top-level sectPr stays in the same
    // (single) section; all of it sits at B's margins.
    let document = parse_body(&format!(
        "{PARAS}{A_FULL}<w:p><w:r><w:t>tre</w:t></w:r></w:p>{B_LR}"
    ));
    assert_eq!(
        document.sections.len(),
        1,
        "a top-level sectPr is not a section break"
    );
    assert_eq!(document.sections[0].body.len(), 3);
    assert_eq!(document.sections[0].page.margins.left, Twips::new(668));
}

#[test]
fn missing_pgsz_defaults_to_letter() {
    // Inherit-probe B: single section without pgSz -> Letter.
    let document = parse_body(&format!("{PARAS}{B_LR}"));
    assert_eq!(document.sections.len(), 1);
    let page = &document.sections[0].page;
    assert_eq!(page.width, Twips::new(12240), "no pgSz -> Letter width");
    assert_eq!(page.height, Twips::new(15840), "no pgSz -> Letter height");
}

#[test]
fn second_section_without_pgsz_is_letter_not_inherited() {
    // P3-inherit: an in-pPr sectPr closes section 1 (A4); the
    // trailing sectPr without pgSz gives section 2 Letter - no
    // inheritance across the section boundary.
    let document = parse_body(&format!(
        r#"{PARAS}<w:p><w:pPr>{A4_SECTPR_FULL_MAR}</w:pPr></w:p>{PARAS}{B_LR}"#
    ));
    assert_eq!(document.sections.len(), 2);
    assert_eq!(
        document.sections[0].page.width,
        Twips::new(11906),
        "section 1 keeps its own pgSz"
    );
    assert_eq!(
        document.sections[1].page.width,
        Twips::new(12240),
        "section 2 without pgSz is Letter, not inherited A4"
    );
    assert_eq!(document.sections[1].page.height, Twips::new(15840));
}

#[test]
fn missing_pgmar_attributes_default_to_1440() {
    // P1-miss == P1-ecma: a pgMar without top/bottom behaves as
    // 1440/1440, not as 0/0.
    let document = parse_body(&format!(
        r#"{PARAS}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:right="668" w:left="668" w:header="842" w:footer="490" w:gutter="0"/></w:sectPr>"#
    ));
    let margins = &document.sections[0].page.margins;
    assert_eq!(margins.top, Twips::new(1440));
    assert_eq!(margins.bottom, Twips::new(1440));
    assert_eq!(margins.left, Twips::new(668));
    assert_eq!(margins.right, Twips::new(668));
}

#[test]
fn absent_pgmar_defaults_all_sides_to_1440() {
    // P6/P7: left missing -> 1440 (not 1800); no pgMar at all ->
    // every side 1440.
    let document = parse_body(&format!(
        r#"{PARAS}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="2000" w:bottom="2000"/></w:sectPr>"#
    ));
    let margins = &document.sections[0].page.margins;
    assert_eq!(margins.top, Twips::new(2000));
    assert_eq!(margins.bottom, Twips::new(2000));
    assert_eq!(margins.left, Twips::new(1440), "missing left -> 1440");
    assert_eq!(margins.right, Twips::new(1440), "missing right -> 1440");

    let document = parse_body(&format!(
        r#"{PARAS}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#
    ));
    let margins = &document.sections[0].page.margins;
    assert_eq!(margins.top, Twips::new(1440));
    assert_eq!(margins.bottom, Twips::new(1440));
    assert_eq!(margins.left, Twips::new(1440));
    assert_eq!(margins.right, Twips::new(1440));
}

#[test]
fn bare_trailing_sectpr_keeps_earlier_props() {
    // P4-bare: an empty trailing sectPr contributes nothing.
    let document = parse_body(&format!("{PARAS}{A_FULL}<w:sectPr/>"));
    assert_eq!(document.sections.len(), 1);
    let page = &document.sections[0].page;
    assert_eq!(page.width, Twips::new(11906));
    assert_eq!(page.margins.left, Twips::new(567), "A's pgMar stands");
    assert_eq!(page.margins.top, Twips::new(2410));
}

#[test]
fn in_paragraph_section_keeps_its_margins_when_a_top_level_sectpr_trails() {
    // L4-160 (verbatim): ¶ closes section 1 with a 1440 pgMar; the
    // trailing top-level sectPr carries 1644/1134. The merge belongs
    // to the FINAL section only: section 1 must keep 1440.
    let document = parse_body(&format!(
        r#"{PARAS}<w:p><w:pPr><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="624" w:footer="709" w:gutter="0"/></w:sectPr></w:pPr></w:p>{PARAS}{B_TOP}"#
    ));
    assert_eq!(document.sections.len(), 2);
    let closed = &document.sections[0].page.margins;
    assert_eq!(closed.left, Twips::new(1440), "in-pPr section keeps 1440");
    assert_eq!(closed.top, Twips::new(1440));
    let last = &document.sections[1].page.margins;
    assert_eq!(
        last.left,
        Twips::new(1134),
        "final section takes the trailing merge"
    );
    assert_eq!(last.top, Twips::new(1644));
}

#[test]
fn in_paragraph_sectpr_still_splits() {
    // P3 pin: the section break inside a pPr is untouched by L1.
    let document = parse_body(&format!(
        r#"{PARAS}<w:p><w:pPr>{A4_SECTPR_FULL_MAR}</w:pPr></w:p>{PARAS}{A4_SECTPR_FULL_MAR}"#
    ));
    assert_eq!(document.sections.len(), 2);
    assert_eq!(document.sections[0].body.len(), 3);
    assert_eq!(document.sections[1].body.len(), 2);
}

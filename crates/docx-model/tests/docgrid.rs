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

//! L1 tests of the I-02 amendment ratified 11 Nov 2026 (T14 passo 0,
//! Q8a): `w:docGrid` is the first allowlist entry **conditioned on
//! attributes**. In its inert form - no `w:type`, or
//! `w:type="default"` - the element is boilerplate Word writes in
//! every sectPr and is skipped and counted like the other benign
//! elements. An active `w:type` gives its pitch to the section (R-37);
//! `snapToChars` alone stays `Feature::Other` for its character cells.
//!
//! Evidence behind the amendment (sonda `TMP/t14/passo0/
//! docgrid-ab-report.txt`): all 102 corpus `w:docGrid` elements carry
//! only `linePitch=360` (ECMA-376: no `w:type`, no grid), and the
//! golden master renders 78/78 corpus documents identically with and
//! without the element (page count, text channel, per-page SSIM 1.0).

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

fn has_docgrid_unsupported(document: &Document) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:docGrid"))
}

#[test]
fn inert_docgrid_is_skipped_and_counted() {
    // The Word boilerplate: linePitch only, no w:type. ECMA-376 says
    // the grid is inactive, so the parser must treat it as benign.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:docGrid w:linePitch="360"/></w:sectPr>"#,
    );
    assert_eq!(skipped_count(&document, "w:docGrid"), 1);
    assert!(
        !has_docgrid_unsupported(&document),
        "the inert docGrid must not appear in the unsupported list"
    );
}

#[test]
fn explicit_default_docgrid_is_still_inert() {
    // `w:type="default"` means the same as no type: no grid.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:docGrid w:type="default" w:linePitch="360"/></w:sectPr>"#,
    );
    assert_eq!(skipped_count(&document, "w:docGrid"), 1);
    assert!(!has_docgrid_unsupported(&document));
}

#[test]
fn active_docgrid_lines_enters_the_section_pitch() {
    // L-GRIDLAW (`TMP\gridlaw\verbale.md`): a `lines` grid carries
    // its linePitch into the section and is not a fallback reason.
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:docGrid w:type="lines" w:linePitch="360"/></w:sectPr>"#,
    );
    assert!(
        !has_docgrid_unsupported(&document),
        "a lines grid must not be an unsupported feature"
    );
    assert_eq!(document.sections[0].grid_line_pitch, Some(360));
}

#[test]
fn a_character_grid_gives_its_pitch_and_its_space() {
    // R-37, `sonda633.py`: both forms hold the lines; the seats of
    // `snapToChars` are not modeled and keep their reason.
    for (kind, space, unsupported) in [
        ("linesAndChars", Some(-400), false),
        ("snapToChars", None, true),
    ] {
        let document = parse_body(&format!(
            r#"<w:p/><w:sectPr><w:docGrid w:type="{kind}" w:linePitch="286" w:charSpace="-400"/></w:sectPr>"#
        ));
        assert_eq!(document.sections[0].grid_line_pitch, Some(286), "{kind}");
        assert_eq!(document.sections[0].grid_char_space, space, "{kind}");
        assert_eq!(has_docgrid_unsupported(&document), unsupported, "{kind}");
    }
}

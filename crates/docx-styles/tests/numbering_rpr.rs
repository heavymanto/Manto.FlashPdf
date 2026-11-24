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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the level `w:rPr` in the numbering parser (task T28i,
//! campaign DOCK-ADV/T28 = G3 real/, I-03 amendment - ratifica
//! differita alla revisione di serie). The laws come from the T28i
//! passo 0 probes on the golden master
//! (`TMP\t28\t28i\passo0\verbale-passo0.md`):
//!
//! - **B2/B3**: the marker's font family and size come from the
//!   level's `w:rPr` (`w:rFonts w:ascii`, `w:sz`) when it declares
//!   them - the DOCK-ADV bullet levels carry `Symbol` (ATT2, no
//!   size) and `Arial MT` + sz 18 (DDS1); a level without `w:rPr`
//!   carries neither (the paragraph default applies, the T16
//!   pilcrow calibration).
//!
//! RED stage: compile-time - the `NumberingLevel.marker_font` and
//! `marker_size` fields do not exist yet (the parser skips the
//! level rPr as a declared lacuna).

mod common;

use common::{THEME, numbered_docx_with, wrap_body};
use docx_model::parse;
use docx_styles::Styles;
use mantoconvert_units::HalfPoints;
use ooxml_pkg::Package;

/// Resolve a numbering part against the minimal probe document.
fn styles_with(numbering: &str) -> Styles {
    let bytes = numbered_docx_with(
        &wrap_body("<w:p/>"),
        None,
        Some(THEME),
        Some(numbering),
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    parse(&package).expect("parse succeeds");
    Styles::from_package(&package).expect("styles open")
}

/// One bullet level with the given rPr body (inside `w:rPr`).
fn numbering_with_rpr(rpr: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
            r#"<w:abstractNum w:abstractNumId="4">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="&#61623;"/>"#,
            r#"<w:lvlJc w:val="left"/>"#,
            r#"<w:pPr><w:ind w:left="862" w:hanging="360"/></w:pPr>"#,
            "<w:rPr>{rpr}</w:rPr>",
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="15"><w:abstractNumId w:val="4"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        rpr = rpr,
    )
}

fn level(styles: &Styles) -> &docx_styles::NumberingLevel {
    &styles
        .numbering_instance(15)
        .expect("numId 15 is defined")
        .levels[&0]
}

#[test]
fn level_rpr_carries_the_marker_font_and_size() {
    // B2/B3, the DDS1 shape: rFonts + sz both declared.
    let styles = styles_with(&numbering_with_rpr(
        r#"<w:rFonts w:ascii="Arial MT" w:hAnsi="Arial MT"/><w:sz w:val="18"/>"#,
    ));
    let level = level(&styles);
    assert_eq!(level.marker_font.as_deref(), Some("Arial MT"));
    assert_eq!(level.marker_size, Some(HalfPoints::new(18)));
}

#[test]
fn level_rpr_without_sz_carries_the_font_only() {
    // B2, the ATT2 shape: rFonts only, no size.
    let styles = styles_with(&numbering_with_rpr(
        r#"<w:rFonts w:ascii="Symbol" w:hAnsi="Symbol" w:hint="default"/>"#,
    ));
    let level = level(&styles);
    assert_eq!(level.marker_font.as_deref(), Some("Symbol"));
    assert_eq!(level.marker_size, None);
}

#[test]
fn level_without_rpr_carries_neither() {
    // The T16 pilcrow calibration: no rPr, no overrides.
    let styles = styles_with(&numbering_with_rpr(""));
    let level = level(&styles);
    assert_eq!(level.marker_font, None);
    assert_eq!(level.marker_size, None);
}

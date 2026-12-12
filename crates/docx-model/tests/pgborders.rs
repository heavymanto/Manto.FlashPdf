// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! L1 tests of the `w:pgBorders` vocabulary (h24, law L-PGBORDERS,
//! `TMP/g3/pgborders/verbale-passo0.md`): the decorative page
//! borders declared inside `w:sectPr` enter the model - the four
//! sides with style `single` (the only measured style; anything
//! else keeps the honest `Feature::Other` reason), the offset
//! base (`w:offsetFrom`, ECMA default `text`), `w:sz` in eighths
//! of a point, `w:space` in points, the color under the pBdr law
//! D7 and the shadow flag. The merge of trailing top-level
//! sectPr elements follows the T28x L1 law: the last carrier
//! wins.
//!
//! Census (verbale section 1): zero carriers on the 78 certified
//! documents and the 50 laundered ones - the only carrier of the
//! park is DOCX-NEW L4-98 (A5 section, four single sz=24 space=24
//! #92D050 shadow sides, offsetFrom=page).

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Color, Document, Feature, PageBorderSide};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn has_pgborders_unsupported(document: &Document) -> bool {
    document
        .unsupported_features()
        .iter()
        .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pgBorders"))
}

/// The L4-98 carrier shape: four single sides, sz=24 space=24,
/// color 92D050, shadow, offset from the page edge.
fn carrier_element() -> String {
    concat!(
        r#"<w:pgBorders w:offsetFrom="page">"#,
        r#"<w:top w:val="single" w:sz="24" w:space="24" w:color="92D050" w:shadow="1"/>"#,
        r#"<w:left w:val="single" w:sz="24" w:space="24" w:color="92D050" w:shadow="1"/>"#,
        r#"<w:bottom w:val="single" w:sz="24" w:space="24" w:color="92D050" w:shadow="1"/>"#,
        r#"<w:right w:val="single" w:sz="24" w:space="24" w:color="92D050" w:shadow="1"/>"#,
        "</w:pgBorders>",
    )
    .to_string()
}

fn green() -> Option<Color> {
    Some(Color {
        r: 0x92,
        g: 0xD0,
        b: 0x50,
    })
}

fn carrier_side() -> PageBorderSide {
    PageBorderSide {
        width_eighths: 24,
        space_pt: 24,
        color: green(),
        shadow: true,
    }
}

#[test]
fn four_single_sides_enter_the_vocabulary() {
    // The carrier element parses into the model with every field,
    // and the honest reason disappears: the feature is served.
    let document = parse_body(&format!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgSz w:w="11906" w:h="16838"/>{}</w:sectPr>"#,
        carrier_element()
    ));
    let borders = document.sections[0]
        .page_borders
        .as_ref()
        .expect("the four-side element enters the vocabulary");
    assert!(!borders.from_text, "offsetFrom=page is not text-based");
    assert_eq!(borders.top, Some(carrier_side()));
    assert_eq!(borders.left, Some(carrier_side()));
    assert_eq!(borders.bottom, Some(carrier_side()));
    assert_eq!(borders.right, Some(carrier_side()));
    assert!(
        !has_pgborders_unsupported(&document),
        "a modeled frame must not keep the honest reason"
    );
}

#[test]
fn missing_offset_from_defaults_to_text() {
    // The ECMA default of `w:offsetFrom` is `text` (the probe
    // `deft` renders identical to `text24`).
    let document = parse_body(
        &(r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr>"#.to_string()
            + r#"<w:pgBorders><w:top w:val="single" w:sz="4" w:space="0"/></w:pgBorders></w:sectPr>"#),
    );
    let borders = document.sections[0]
        .page_borders
        .as_ref()
        .expect("a one-side element still enters the vocabulary");
    assert!(borders.from_text, "no offsetFrom attribute means text");
    assert_eq!(borders.top.map(|side| side.width_eighths), Some(4));
    assert_eq!(borders.bottom, None, "undeclared sides stay absent");
}

#[test]
fn nil_side_is_absent_without_reason() {
    // `nil` is the explicit no-border of ST_Border: the side is
    // absent and nothing is unsupported.
    let document = parse_body(
        &(r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgBorders w:offsetFrom="page">"#
            .to_string()
            + r#"<w:top w:val="single" w:sz="4"/><w:left w:val="nil"/></w:pgBorders></w:sectPr>"#),
    );
    let borders = document.sections[0]
        .page_borders
        .as_ref()
        .expect("the declared sides still parse");
    assert_eq!(borders.top.map(|side| side.width_eighths), Some(4));
    assert_eq!(borders.left, None, "a nil side is an absent side");
    assert!(!has_pgborders_unsupported(&document));
}

#[test]
fn non_single_style_stays_honest() {
    // Only `single` is measured (verbale section 2): a `double`
    // side keeps the whole element out of the vocabulary with the
    // honest reason, exactly like today's catch-all.
    let document = parse_body(
        &(r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgBorders w:offsetFrom="page">"#
            .to_string()
            + r#"<w:top w:val="double" w:sz="24" w:space="24"/></w:pgBorders></w:sectPr>"#),
    );
    assert!(
        document.sections[0].page_borders.is_none(),
        "an unmeasured style draws nothing"
    );
    assert!(
        has_pgborders_unsupported(&document),
        "the double style keeps the honest reason"
    );
}

#[test]
fn merge_last_carrier_wins() {
    // T28x L1: two trailing top-level sectPr elements merge per
    // element - the later pgBorders wins, and a later sectPr
    // without pgBorders keeps the earlier declaration.
    let with_frame = format!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>{}</w:sectPr>"#,
        carrier_element()
    );
    let plain = r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#;
    let later = r#"<w:sectPr><w:pgBorders w:offsetFrom="page"><w:top w:val="single" w:sz="8" w:space="48"/></w:pgBorders></w:sectPr>"#;

    let replaced = parse_body(&format!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p>{}{}"#,
        with_frame, later
    ));
    let kept = parse_body(&format!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p>{}{}"#,
        with_frame, plain
    ));
    let last = replaced.sections.last().unwrap();
    assert_eq!(
        last.page_borders.as_ref().unwrap().top.unwrap().space_pt,
        48,
        "the later carrier replaces the earlier frame"
    );
    let first = kept.sections.last().unwrap();
    assert_eq!(
        first.page_borders.as_ref().unwrap().top.unwrap().space_pt,
        24,
        "a later sectPr without pgBorders keeps the earlier frame"
    );
}

#[test]
fn sz_and_space_default_to_zero() {
    // A side without `w:sz`/`w:space` declares a hairline hugging
    // its offset base: both default to zero.
    let document = parse_body(
        &(r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgBorders w:offsetFrom="page">"#
            .to_string()
            + r#"<w:top w:val="single"/></w:pgBorders></w:sectPr>"#),
    );
    let side = document.sections[0]
        .page_borders
        .as_ref()
        .unwrap()
        .top
        .unwrap();
    assert_eq!(side.width_eighths, 0);
    assert_eq!(side.space_pt, 0);
}

#[test]
fn color_law_mirrors_pbdr() {
    // The run-color law D7 on the attribute form: `auto` and an
    // unparsable value leave the color undeclared (the Word
    // black decided at drawing time); a hex value parses.
    let auto = parse_body(
        &(r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgBorders w:offsetFrom="page">"#
            .to_string()
            + r#"<w:top w:val="single" w:color="auto"/></w:pgBorders></w:sectPr>"#),
    );
    assert_eq!(
        auto.sections[0]
            .page_borders
            .as_ref()
            .unwrap()
            .top
            .unwrap()
            .color,
        None,
        "auto leaves the color undeclared"
    );
    let hex = parse_body(
        &(r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgBorders w:offsetFrom="page">"#
            .to_string()
            + r#"<w:top w:val="single" w:color="0000FF"/></w:pgBorders></w:sectPr>"#),
    );
    assert_eq!(
        hex.sections[0]
            .page_borders
            .as_ref()
            .unwrap()
            .top
            .unwrap()
            .color,
        Some(Color {
            r: 0x00,
            g: 0x00,
            b: 0xFF,
        }),
        "a hex color parses"
    );
}

#[test]
fn bare_pg_borders_with_no_sides_draws_nothing() {
    // An element with no side children declares no frame: no
    // vocabulary, no reason (nothing to draw, nothing to refuse).
    let document = parse_body(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:pgBorders w:offsetFrom="page"/></w:sectPr>"#,
    );
    assert!(document.sections[0].page_borders.is_none());
    assert!(!has_pgborders_unsupported(&document));
}

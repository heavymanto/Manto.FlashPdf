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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 L-FONTTABLE taglia (b) (12 Dec 2026, verbale
//! `TMP\g3\wt-fonttable\verbale.md` §2.3/§6): the font-graph
//! exposure of the resolver - the style chain a missing family's
//! class inherits from. The law (the P0-P6 probes): for a family
//! requested with an `auto` or absent fontTable voice, the class is
//! that of the FIRST literal family declared below the request
//! point in the merge chain - run rPr → paragraph style → basedOn…
//! → Normal → the docDefaults `rPrDefault` LITERAL (theme
//! references do not inherit, P3; the docDefaults literal feeds it,
//! P6).
//!
//! RED stage: compile-time - the API does not exist.

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_styles::Styles;
use ooxml_pkg::Package;

/// Open the resolver of a (body fragment, styles, theme) fixture
/// triple.
fn styles_of(body: &str, styles: &str, theme: &str) -> Styles {
    let bytes = styled_docx_with(&wrap_body(body), Some(styles), Some(theme));
    let package = Package::from_bytes(&bytes).expect("package opens");
    parse(&package).expect("parse succeeds");
    Styles::from_package(&package).expect("styles open")
}

const EMPTY_BODY: &str = "<w:p><w:r><w:t>x</w:t></w:r></w:p>";

/// docDefaults with a literal ascii + a basedOn chain of three
/// styles: BodyText → Quote → Normal (each may declare a font).
fn chain_styles(normal: &str, quote: &str, body: &str, defaults: &str) -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts {}/></w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/><w:rPr><w:rFonts {}/></w:rPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Quote">"#,
            r#"<w:name w:val="Quote"/><w:basedOn w:val="Normal"/><w:rPr><w:rFonts {}/></w:rPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="BodyText">"#,
            r#"<w:name w:val="Body Text"/><w:basedOn w:val="Quote"/><w:rPr><w:rFonts {}/></w:rPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        common::W_NS,
        defaults,
        normal,
        quote,
        body
    )
}

const NONE: &str = "";

/// P0: the first literal below the request point wins - a run of a
/// Normal-styled paragraph inherits Normal's literal.
#[test]
fn chain_font_from_reads_the_paragraph_style_literal() {
    let styles = styles_of(
        EMPTY_BODY,
        &chain_styles(
            r#"w:ascii="Lucida Sans""#,
            NONE,
            NONE,
            r#"w:asciiTheme="minorHAnsi""#,
        ),
        THEME,
    );
    assert_eq!(
        styles.chain_font_from(Some("Normal")),
        Some("Lucida Sans".to_string())
    );
    // A paragraph without a style resolves through the default
    // paragraph style (Normal).
    assert_eq!(
        styles.chain_font_from(None),
        Some("Lucida Sans".to_string())
    );
}

/// The chain walks basedOn upwards: BodyText (nothing) → Quote
/// (literal) reads Quote's.
#[test]
fn chain_font_from_walks_the_based_on_chain() {
    let styles = styles_of(
        EMPTY_BODY,
        &chain_styles(
            NONE,
            r#"w:ascii="Georgia""#,
            NONE,
            r#"w:asciiTheme="minorHAnsi""#,
        ),
        THEME,
    );
    assert_eq!(
        styles.chain_font_from(Some("BodyText")),
        Some("Georgia".to_string())
    );
}

/// P3: a THEME declaration does not inherit - the chain skips it
/// and keeps walking (here: to nothing, docDefaults theme too).
#[test]
fn chain_font_from_skips_theme_references() {
    let styles = styles_of(
        EMPTY_BODY,
        &chain_styles(
            r#"w:asciiTheme="majorHAnsi""#,
            NONE,
            NONE,
            r#"w:asciiTheme="minorHAnsi""#,
        ),
        THEME,
    );
    assert_eq!(styles.chain_font_from(Some("Normal")), None);
}

/// P6: the docDefaults LITERAL feeds the chain when no style
/// declares one.
#[test]
fn chain_font_from_falls_to_the_doc_defaults_literal() {
    let styles = styles_of(
        EMPTY_BODY,
        &chain_styles(NONE, NONE, NONE, r#"w:ascii="Arial""#),
        THEME,
    );
    assert_eq!(
        styles.chain_font_from(Some("BodyText")),
        Some("Arial".to_string())
    );
}

/// The style-level request: `chain_font_below` EXCLUDES the
/// declaring style itself - a family declared by BodyText inherits
/// from below it (Quote, then Normal, then docDefaults).
#[test]
fn chain_font_below_excludes_the_declaring_style() {
    let styles = styles_of(
        EMPTY_BODY,
        &chain_styles(
            r#"w:ascii="Times New Roman""#,
            NONE,
            r#"w:ascii="Helvetica Neue 45 Light""#,
            NONE,
        ),
        THEME,
    );
    // BodyText declares the family itself: the chain below reads
    // Normal's literal (the L5-199 shape).
    assert_eq!(
        styles.chain_font_below("BodyText"),
        Some("Times New Roman".to_string())
    );
    // Quote declares nothing: below it reads Normal, then nothing.
    assert_eq!(
        styles.chain_font_below("Quote"),
        Some("Times New Roman".to_string())
    );
    // Normal is the last style: below it there is only docDefaults
    // (empty here).
    let empty_defaults = styles_of(
        EMPTY_BODY,
        &chain_styles(r#"w:ascii="Times New Roman""#, NONE, NONE, NONE),
        THEME,
    );
    assert_eq!(empty_defaults.chain_font_below("Normal"), None);
}

/// The literal ascii declarations of the style part, in document
/// order - the style-level request points of the walk.
#[test]
fn declared_ascii_families_list_the_literal_declarations() {
    let styles = styles_of(
        EMPTY_BODY,
        &chain_styles(
            r#"w:ascii="Lucida Sans""#,
            r#"w:asciiTheme="minorHAnsi""#,
            r#"w:ascii="NTA""#,
            NONE,
        ),
        THEME,
    );
    let declared = styles.declared_ascii_families();
    assert_eq!(
        declared,
        vec![
            ("Lucida Sans".to_string(), "Normal".to_string()),
            ("NTA".to_string(), "BodyText".to_string()),
        ],
        "the theme declaration of Quote is not a literal"
    );
}

/// The theme latin families and the usage flag: docDefaults or any
/// style declaring a theme slot switches the flag on.
#[test]
fn theme_latin_families_and_the_usage_flag() {
    let theme_used = styles_of(
        EMPTY_BODY,
        &chain_styles(NONE, NONE, NONE, r#"w:asciiTheme="minorHAnsi""#),
        THEME,
    );
    assert!(theme_used.uses_theme_slots());
    let (major, minor) = theme_used.theme_latin_families();
    assert_eq!(major, Some("Calibri"));
    assert_eq!(minor, Some("Cambria"));

    let literal_only = styles_of(
        EMPTY_BODY,
        &chain_styles(r#"w:ascii="Arial""#, NONE, NONE, r#"w:ascii="Arial""#),
        THEME,
    );
    assert!(
        !literal_only.uses_theme_slots(),
        "no theme slot anywhere: the flag stays off"
    );
}

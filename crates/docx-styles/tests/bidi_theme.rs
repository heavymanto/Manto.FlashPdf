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

//! L-MAJORBIDI (G3 batch 14, `TMP/g3/wt-majorbidi` verbale + diag-c7
//! §1): a run whose ascii/hAnsi slot references the complex-script
//! theme font (`asciiTheme="majorBidi"` / `"minorBidi"`) over a
//! theme whose cs slot is DECLARED-EMPTY resolves, in LibreOffice,
//! through the PER-SCRIPT entries of the theme font scheme keyed by
//! the `w:themeFontLang w:bidi="<lang>"` binding of
//! `word/settings.xml` - NOT through the empty-name fallback of
//! L-EMPTYFONT. Measured on the L4-150 golden (majorFont
//! Arab/Hebr -> "Times New Roman", themeFontLang bidi="he-IL": the
//! runs embed TimesNewRomanPSMT / TimesNewRomanPS-BoldMT, '0.45' at
//! 10 pt = 17.50 pt) and falsified both ways:
//!
//! - D1: removing the `w:bidi` attribute flips the same runs to the
//!   empty-name fallback (Bodoni MT Black bold / Liberation Serif
//!   regular) - the L2-035 shape, which stays the law when the
//!   binding is absent;
//! - D2: adding `w:bidi="ar-SA"` to L2-035 (Arab -> TNR) flips its
//!   caption from BodoniMTBlack to TimesNewRomanPS-BoldMT;
//! - D4/D6: mutating only the per-script entry of the bound script
//!   (Hebr with bidi=he-IL, Arab with bidi=ar-SA) moves the render
//!   to the mutated family (Arial) - the entry IS the resolution;
//! - D5: a bound language whose script has no per-script entry
//!   (bidi="en-US" -> Latn) falls back to the empty name.
//!
//! The minor side is symmetric (L4-092 / L6-236 carry minorBidi
//! runs; their minorFont per-script entries read "Arial").

mod common;

use common::{W_NS, settings_docx_with, wrap_body};
use docx_model::{Block, Document};
use docx_styles::Styles;
use ooxml_pkg::Package;

/// The theme of the real carriers (L4-150 & C.): major latin
/// Cambria, minor latin Calibri, both cs slots DECLARED-EMPTY, the
/// per-script table of the standard Office font scheme (only the
/// two entries the law consults; the rest of the table is dropped).
const BIDI_THEME: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
    r#"<a:themeElements><a:fontScheme name="Office">"#,
    r#"<a:majorFont><a:latin typeface="Cambria"/><a:ea typeface=""/><a:cs typeface=""/>"#,
    r#"<a:font script="Arab" typeface="Times New Roman"/>"#,
    r#"<a:font script="Hebr" typeface="Times New Roman"/>"#,
    r#"</a:majorFont>"#,
    r#"<a:minorFont><a:latin typeface="Calibri"/><a:ea typeface=""/><a:cs typeface=""/>"#,
    r#"<a:font script="Arab" typeface="Arial"/>"#,
    r#"<a:font script="Hebr" typeface="Arial"/>"#,
    r#"</a:minorFont>"#,
    r#"</a:fontScheme></a:themeElements></a:theme>"#,
);

/// `word/settings.xml` carrying a `w:themeFontLang` with an optional
/// `w:bidi` binding (the L4-150 shape when present, the L2-035
/// shape when `None`).
fn settings(bidi: Option<&str>) -> String {
    let binding = match bidi {
        Some(lang) => format!(r#" w:bidi="{lang}""#),
        None => String::new(),
    };
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:settings xmlns:w="{}">"#,
            r#"<w:themeFontLang w:val="en-US"{}>"#,
            r#"</w:themeFontLang><w:defaultTabStop w:val="708"/></w:settings>"#,
        ),
        W_NS, binding
    )
}

/// The docDefaults the corpus template writes (the run font of the
/// fixtures overrides them; they only anchor the cascade).
fn base_styles() -> String {
    concat!(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
        r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US"/>"#,
        r#"</w:rPr></w:rPrDefault>"#,
        r#"<w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>"#,
        r#"</w:docDefaults>"#,
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
        r#"</w:styles>"#,
    )
    .to_owned()
}

/// Parse a body fragment against the bidi theme and a settings part
/// with the given `w:themeFontLang` binding.
fn resolve_with(inner: &str, bidi: Option<&str>) -> (Document, Styles) {
    let bytes = settings_docx_with(
        &wrap_body(inner),
        Some(&base_styles()),
        Some(BIDI_THEME),
        Some(&settings(bidi)),
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = docx_model::parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    (document, styles)
}

fn paragraph(document: &Document, index: usize) -> &docx_model::Paragraph {
    let Block::Paragraph(paragraph) = &document.sections[0].body[index] else {
        panic!("block {index} is not a paragraph");
    };
    paragraph
}

#[test]
fn major_bidi_resolves_the_per_script_entry_of_the_bound_language() {
    // L-MAJORBIDI: with `w:themeFontLang w:bidi="he-IL"` the major
    // bidi reference resolves the majorFont per-script entry of the
    // bound script (Hebr -> "Times New Roman"), the family the
    // L4-150 golden embeds (TimesNewRomanPSMT regular /
    // TimesNewRomanPS-BoldMT bold, probe D4). The reference is
    // consumed like any other resolution.
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:rPr><w:rFonts w:asciiTheme="majorBidi" w:hAnsiTheme="majorBidi"/></w:rPr><w:t>0.45</w:t></w:r></w:p>"#,
        Some("he-IL"),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some("Times New Roman"));
    assert_eq!(run.font_theme, None);
}

#[test]
fn minor_bidi_resolves_the_minor_per_script_entry() {
    // The minor side is symmetric (L4-092 / L6-236 carriers): with
    // `w:bidi="ar-SA"` the minorFont per-script entry of Arab reads
    // "Arial".
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:rPr><w:rFonts w:asciiTheme="minorBidi" w:hAnsiTheme="minorBidi"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
        Some("ar-SA"),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some("Arial"));
    assert_eq!(run.font_theme, None);
}

#[test]
fn bidi_theme_without_the_binding_stays_the_empty_name() {
    // The L2-035 pin (probe D1): without the `w:bidi` attribute the
    // declared-empty cs slot keeps the L-EMPTYFONT reading - the
    // empty family whose store fallback (Liberation Serif regular /
    // Bodoni MT Black bold) is the L2-035 golden, class A.
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:rPr><w:rFonts w:asciiTheme="majorBidi" w:hAnsiTheme="majorBidi"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
        None,
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some(""));
    assert_eq!(run.font_theme, None);
}

#[test]
fn bound_language_without_a_per_script_entry_falls_back_to_the_cs_slot() {
    // Probe D5: a bound language whose script has no per-script
    // entry (en-US -> Latn, absent from every Office font scheme)
    // resolves like an unbound document - the declared-empty cs
    // slot, the empty name.
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:rPr><w:rFonts w:asciiTheme="majorBidi" w:hAnsiTheme="majorBidi"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
        Some("en-US"),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some(""));
}

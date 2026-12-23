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
// along with this program.
// <https://www.gnu.org/licenses/>.

//! G3 font laws (8 Dec 2026, TMP/g3/diag-render verbale L2/L3/L8):
//! three measured LibreOffice mappings the store must reproduce.
//!
//! - L-EMPTYFONT: a run whose ascii family resolves to the EMPTY
//!   NAME - `asciiTheme="majorBidi"` with a declared-empty
//!   `<a:cs typeface=""/>` in the theme, or a bare `w:ascii=""` -
//!   renders from Liberation Serif (regular) / Bodoni MT Black
//!   (bold). Measured on the L2-035 golden (205 majorBidi runs):
//!   the bold title "Supplementary table 1." embeds BodoniMTBlack
//!   (x 215.9 vs our Calibri-Bold 190.1), the legend and every
//!   reference LiberationSerif; the `w:ascii=""` mutant renders
//!   IDENTICAL to the original (x/y equal to the tenth - the cause
//!   is the empty name, not the theme lookup), while the
//!   `w:ascii="Liberation Serif"` mutant embeds LiberationSerif-Bold
//!   (so Bodoni is the empty-name+bold fallback, not a Liberation
//!   Serif substitution). The theme side of the law (the
//!   declared-empty cs slot carrying the empty name) lives in
//!   docx-styles.
//! - L-TIMES: the legacy Mac family "Times" is Liberation Serif for
//!   LibreOffice (NOT Times New Roman, NOT the Carlito LastResort).
//!   Measured on L2-049 (396 "Times" runs, the only font of the
//!   document): the golden renders LiberationSerif /
//!   LiberationSerif-Italic, and the "Times" -> "Liberation Serif"
//!   mutant is identical to the golden to the tenth.
//! - L-SEGoeUI: the glued spelling "SegoeUI" reaches the real
//!   Segoe UI (L4-074: 18 runs, golden SegoeUI/SegoeUI-Bold 9-12
//!   pt) - the identity match (trim + lowercase) does not pair
//!   "segoeui" with "segoe ui", so the alias row carries it.

use fonts::{FontOrigin, FontStore, FontStoreConfig, FontStyle, Substitution};
use support::{FontSpec, TempDir, ttf};

mod support;

fn open_store(
    extra_dirs: Vec<std::path::PathBuf>,
    bundle_dir: Option<std::path::PathBuf>,
) -> FontStore {
    FontStore::open(&FontStoreConfig {
        extra_dirs,
        bundle_dir,
        include_system: false,
    })
    .expect("open must succeed when at least one valid font is indexed")
}

/// L-EMPTYFONT (store side): the empty family name resolves through
/// the substitution table - Liberation Serif regular, Bodoni MT
/// Black bold (the style-qualified row) - never the LastResort.
#[test]
fn empty_family_name_resolves_to_the_measured_fallback() {
    let bundle = TempDir::new("g3-emptyfont");
    bundle.write(
        "liberation-serif.ttf",
        &ttf(&FontSpec::new("Liberation Serif", "Regular")),
    );
    bundle.write(
        "liberation-serif-bold.ttf",
        &ttf(&FontSpec::new("Liberation Serif", "Bold")),
    );
    bundle.write(
        "bodoni-black.ttf",
        &ttf(&FontSpec::new("Bodoni MT Black", "Bold")),
    );
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    // Regular: the plain row (Liberation Serif), the measured golden
    // behavior of the legend and the references.
    let regular = store.select("", FontStyle::default());
    assert_eq!(regular.family, "Liberation Serif");
    let Some(Substitution {
        original,
        replacement,
    }) = &regular.substituted
    else {
        panic!("the empty-name substitution must fire for the regular selection");
    };
    assert_eq!(original, "");
    assert_eq!(replacement, "Liberation Serif");

    // Bold: the style-qualified row wins over the real bold of the
    // plain substitution (Bodoni MT Black, the golden title).
    let bold = store.select(
        "",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Bodoni MT Black");
    assert_eq!(bold.subfamily, "Bold");
    assert!(!bold.approximated, "the bold face is exact");
    let Some(Substitution {
        original,
        replacement,
    }) = &bold.substituted
    else {
        panic!("the style-qualified empty-name substitution must fire");
    };
    assert_eq!(original, "");
    assert_eq!(replacement, "Bodoni MT Black");

    // The strict API sees the empty name as resolved, not missing.
    assert!(store.require([""]).is_ok());
    assert!(
        !matches!(store.resolve("").origin, FontOrigin::LastResort),
        "the empty name must not fall back to LastResort"
    );
}

/// L-TIMES: the legacy Mac family "Times" is an alias of Liberation
/// Serif - the bold selection reads the real bold face of the
/// substituted family (NOT a style-qualified quirk).
#[test]
fn legacy_times_alias_resolves_to_liberation_serif() {
    let bundle = TempDir::new("g3-times");
    bundle.write(
        "liberation-serif.ttf",
        &ttf(&FontSpec::new("Liberation Serif", "Regular")),
    );
    bundle.write(
        "liberation-serif-bold.ttf",
        &ttf(&FontSpec::new("Liberation Serif", "Bold")),
    );
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    let resolved = store.resolve("Times");
    assert_eq!(resolved.family, "Liberation Serif");
    assert!(
        !matches!(resolved.origin, FontOrigin::LastResort),
        "\"Times\" must not fall back to LastResort"
    );
    let Some(Substitution {
        original,
        replacement,
    }) = &resolved.substituted
    else {
        panic!("the Times alias must record the substitution");
    };
    assert_eq!(original, "Times");
    assert_eq!(replacement, "Liberation Serif");

    // The bold of "Times" is the real bold of Liberation Serif (the
    // verbale: LiberationSerif-Bold), an exact face.
    let bold = store.select(
        "Times",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Liberation Serif");
    assert_eq!(bold.subfamily, "Bold");
    assert!(!bold.approximated);

    // The strict API sees the legacy name as resolved.
    assert!(store.require(["Times"]).is_ok());
}

/// L-SUBST (diag-geom verbale LEGGE 4, row 2): the style-aware
/// Aptos mapping extends to the BOLD+ITALIC usage - LibreOffice
/// embeds BodoniMTBlack-Italic there (the sonda
/// `TMP\g3\diag-geom\lo_font_probe.txt` A_theme_minor_aptos:
/// ['BodoniMTBlack', 'BodoniMTBlack-Italic', 'LiberationSerif',
/// 'LiberationSerif-Italic']), while the plain family row reads
/// Liberation Serif (regular/italic) and the bold row Bodoni MT
/// Black (ADV1-B / T31u). The carriers resolve the style through
/// the CHAIN, not the direct rPr (L2-028/L2-046/L2-056: the
/// Caption style is italic + minorHAnsi = Aptos, the "Supplementary
/// Table N." runs carry a direct `w:b` - three text ops per page
/// that the golden draws from BodoniMTBlack-Italic and we from
/// LiberationSerif-BoldItalic).
#[test]
fn aptos_bold_italic_reads_bodoni_black_italic() {
    let bundle = TempDir::new("g3-subst-bolditalic");
    for (file, subfamily) in [
        ("liberation-serif.ttf", "Regular"),
        ("liberation-serif-bold.ttf", "Bold"),
        ("liberation-serif-italic.ttf", "Italic"),
        ("liberation-serif-bold-italic.ttf", "Bold Italic"),
    ] {
        bundle.write(file, &ttf(&FontSpec::new("Liberation Serif", subfamily)));
    }
    // The bench's "Bodoni MT Black" family carries a Regular and an
    // Italic face (BOD_BLAR/BOD_BLAI, neither bold-flagged).
    bundle.write(
        "bodoni-black.ttf",
        &ttf(&FontSpec::new("Bodoni MT Black", "Regular")),
    );
    bundle.write(
        "bodoni-black-italic.ttf",
        &ttf(&FontSpec::new("Bodoni MT Black", "Italic")),
    );
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    // The measured shape: the bench's "Bodoni MT Black" family
    // carries a Regular and an Italic face (BOD_BLAR/BOD_BLAI,
    // neither bold-flagged) - the bold+italic request lands on the
    // italic face with `approximated` set, exactly like the golden's
    // BodoniMTBlack-Italic.
    let bolditalic = store.select(
        "Aptos",
        FontStyle {
            bold: true,
            italic: true,
        },
    );
    assert_eq!(
        bolditalic.family, "Bodoni MT Black",
        "the bold+italic Aptos usage reads the Bodoni family: {:?}",
        bolditalic
    );
    assert_eq!(bolditalic.subfamily, "Italic");
    assert!(
        bolditalic.approximated,
        "the italic face carries no bold - the approximation is honest"
    );
    let Some(Substitution {
        original,
        replacement,
    }) = &bolditalic.substituted
    else {
        panic!("the style-qualified Aptos bold-italic substitution must fire");
    };
    assert_eq!(original, "Aptos");
    assert_eq!(replacement, "Bodoni MT Black");

    // The neighbouring measured rows stay: bold reads the plain
    // Bodoni face (ADV1-B), regular and italic stay on Liberation
    // Serif (the plain family row).
    let bold = store.select(
        "Aptos",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Bodoni MT Black");
    let italic = store.select(
        "Aptos",
        FontStyle {
            bold: false,
            italic: true,
        },
    );
    assert_eq!(italic.family, "Liberation Serif");
    assert_eq!(italic.subfamily, "Italic");
}

/// L-SEGoeUI: the glued spelling "SegoeUI" reaches the real Segoe
/// UI family (the identity match does not normalize spaces).
#[test]
fn glued_segoe_ui_spelling_resolves_to_the_real_family() {
    let bundle = TempDir::new("g3-segoeui");
    bundle.write("segoe-ui.ttf", &ttf(&FontSpec::new("Segoe UI", "Regular")));
    bundle.write(
        "segoe-ui-bold.ttf",
        &ttf(&FontSpec::new("Segoe UI", "Bold")),
    );
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    let resolved = store.resolve("SegoeUI");
    assert_eq!(resolved.family, "Segoe UI");
    assert!(
        !matches!(resolved.origin, FontOrigin::LastResort),
        "\"SegoeUI\" must not fall back to LastResort"
    );
    let Some(Substitution {
        original,
        replacement,
    }) = &resolved.substituted
    else {
        panic!("the glued spelling must record the substitution");
    };
    assert_eq!(original, "SegoeUI");
    assert_eq!(replacement, "Segoe UI");

    // The golden renders SegoeUI-Bold for the bold runs: the real
    // bold face of the family, exact.
    let bold = store.select(
        "SegoeUI",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Segoe UI");
    assert_eq!(bold.subfamily, "Bold");
    assert!(!bold.approximated);

    assert!(store.require(["SegoeUI"]).is_ok());
}

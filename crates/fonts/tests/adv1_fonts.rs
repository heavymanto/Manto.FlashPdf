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

//! ADV1 substitution rows (R-10 par. 4.3 errata, papers of
//! 26-27 Nov 2026): the five GOLDEN scientific papers share the new
//! Office theme (major "Aptos Display", minor "Aptos") plus a direct
//! Helvetica run (the arXiv stamp). None of the three families is
//! installed on the bench; the black-box probes measured what
//! LibreOffice embeds:
//!
//! - "Aptos" (theme minor, the body) -> Liberation Serif
//!   (`subprobe2.py`: direct runs; width-matched on the real render,
//!   `bodyfont_id.py`: every body word matches Liberation Serif to
//!   0.02 pt);
//! - "Aptos Display" regular (the Title style, sz 56, not bold) ->
//!   Liberation Serif (`title_font_id.py`: "Agentic" 88.56 measured
//!   vs 88.63 Liberation Serif vs 104.86 Bodoni at 28 pt);
//! - "Aptos Display" BOLD (the Heading styles) -> Bodoni MT Black
//!   (`subprobe3.py`: theme major + bold + sz 40 embeds
//!   BodoniMTBlack; the real renders carry it on every page);
//! - "Helvetica" (the arXiv stamp) -> Liberation Sans
//!   (`subprobe2.py`: direct run embeds LiberationSans).
//!
//! The bold row is STYLE-QUALIFIED: the plain table is family-level,
//! the style row fires in `select` only when the requested family is
//! absent from every source and the requested style matches - LO's
//! substitution is style-aware for the display family and the
//! headings are its only bold usage in the papers (declared
//! approximation for any other bold display text).

use fonts::{FontNote, FontOrigin, FontStore, FontStoreConfig, FontStyle, Substitution};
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

/// The ADV1 plain rows: the new Office theme families and Helvetica
/// resolve through the substitution table exactly like LibreOffice
/// does on the bench.
#[test]
fn adv1_theme_families_substitute_like_libreoffice() {
    let bundle = TempDir::new("adv1-sub");
    for substitute in ["Liberation Serif", "Liberation Sans", "Bodoni MT Black"] {
        let file = format!("{}.ttf", substitute.to_ascii_lowercase().replace(' ', "-"));
        bundle.write(&file, &ttf(&FontSpec::new(substitute, "Regular")));
    }
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    for (requested, substitute) in [
        ("Aptos", "Liberation Serif"),
        ("Aptos Display", "Liberation Serif"),
        ("Helvetica", "Liberation Sans"),
    ] {
        let resolved = store.resolve(requested);
        assert_eq!(resolved.requested, requested);
        assert_eq!(resolved.family, substitute, "the ADV1 row for {requested}");
        assert!(
            matches!(resolved.origin, FontOrigin::Bundle),
            "the substitute must come from the cascade, not LastResort"
        );
        let Some(Substitution {
            original,
            replacement,
        }) = &resolved.substituted
        else {
            panic!("the ADV1 substitution must fire for {requested}");
        };
        assert_eq!(original, requested);
        assert_eq!(replacement, substitute);
        assert!(
            store.report().notes.iter().any(|note| matches!(
                note,
                FontNote::Substituted { original, replacement }
                    if original == requested && replacement == substitute
            )),
            "the ADV1 substitution must be a report note ({requested})"
        );
    }
}

/// T31u (the 07725 p2 body-bold measurement): the style-qualified
/// quirk is NOT display-only - the theme MINOR family (the body)
/// reads the same LibreOffice mapping. The probe
/// (`TMP\t31\t7725\bold_font_probe3.py`) pins the golden master's
/// bold body run "in-depth evaluation..." at page 2 x187.4 drawn
/// by /F3 = BodoniMTBlack 12pt, while the adjacent regular runs
/// use /F2 = LiberationSerif; the widths explain the missing line
/// (LO 'behaviors' 58.9pt vs our Liberation-Serif-Bold 49.9pt,
/// the ~1.18 ratio on every bold word). Without the row our body
/// bold reads Liberation Serif Bold and every bold-heavy
/// paragraph wraps narrower than the golden.
#[test]
fn adv1_bold_body_reads_bodoni_mt_black() {
    let bundle = TempDir::new("adv1-bold-body");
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

    // Bold body: the style-qualified row wins over the real bold
    // of the plain substitution.
    let bold = store.select(
        "Aptos",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Bodoni MT Black");
    assert_eq!(
        bold.style,
        FontStyle {
            bold: true,
            italic: false
        }
    );
    assert!(!bold.approximated, "the bold face is exact");
    let Some(Substitution {
        original,
        replacement,
    }) = &bold.substituted
    else {
        panic!("the style-qualified substitution must fire");
    };
    assert_eq!(original, "Aptos");
    assert_eq!(replacement, "Bodoni MT Black");

    // Regular body: the plain family row (Liberation Serif), the
    // measured golden behavior.
    let regular = store.select(
        "Aptos",
        FontStyle {
            bold: false,
            italic: false,
        },
    );
    assert_eq!(regular.family, "Liberation Serif");
}

/// The style-qualified row: a BOLD selection of the absent display
/// family reads Bodoni MT Black (the LibreOffice heading mapping),
/// while the regular selection keeps the plain family row.
#[test]
fn adv1_bold_display_headings_read_bodoni_mt_black() {
    let bundle = TempDir::new("adv1-bold");
    bundle.write(
        "liberation-serif.ttf",
        &ttf(&FontSpec::new("Liberation Serif", "Regular")),
    );
    bundle.write(
        "bodoni-black.ttf",
        &ttf(&FontSpec::new("Bodoni MT Black", "Bold")),
    );
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    // Bold heading: the style-qualified row wins.
    let bold = store.select(
        "Aptos Display",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Bodoni MT Black");
    assert_eq!(
        bold.style,
        FontStyle {
            bold: true,
            italic: false
        }
    );
    assert!(!bold.approximated, "the bold face is exact");
    let Some(Substitution {
        original,
        replacement,
    }) = &bold.substituted
    else {
        panic!("the style-qualified substitution must fire");
    };
    assert_eq!(original, "Aptos Display");
    assert_eq!(replacement, "Bodoni MT Black");

    // Regular title: the plain family row (Liberation Serif).
    let regular = store.select(
        "Aptos Display",
        FontStyle {
            bold: false,
            italic: false,
        },
    );
    assert_eq!(regular.family, "Liberation Serif");
}

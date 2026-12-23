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

//! G3 M3-FONT laws (12 Dec 2026, verbale `TMP\g3\wt-m3font\verbale.md`
//! §3 L-EASTASIA and §4 RED-2 taglia (a)): the measured
//! LibreOffice mappings for the families the park requests and the
//! bench does not install.
//!
//! - L-EASTASIA: the Korean localized family name `맑은 고딕` does
//!   NOT resolve against the installed Malgun Gothic for
//!   LibreOffice (measured on the L4-144 golden: the digit runs
//!   requesting it render from SimSun, the default Asian font of
//!   the bench, while malgun.ttf carries the Korean nameID 1
//!   record) - the store's localized-name law (L-LOCALNAME) would
//!   hit the installed face, so the measured name is treated as
//!   absent and the substitution row carries it to SimSun. The
//!   Chinese localized names stay resolvable (L-LOCALNAME measured
//!   on SimSun `宋体` / YaHei `微软雅黑` - LibreOffice resolves
//!   those).
//! - L-FONTTABLE taglia (a): the flat, per-token measured rows -
//!   `Arial Nova`/`Humnst777 Lt BT`/`NTA`/`Arial Bold` (both
//!   spellings) → Liberation Sans, `Frutiger LT Std 57 Cn` → Arial
//!   Narrow, the `… Light` tokens → Calibri Light (Footlight MT
//!   Light for `Open Sans Light`), `Times New Roman Bold`/
//!   `KaTeX_Main` → Liberation Serif, `宋体` → SimSun. The
//!   path-dependent Aptos row (theme vs direct+swiss) is EXCLUDED -
//!   it needs the structural fontTable law; `MS Mincho` and `等线`
//!   stay out (unmeasured).

use std::path::PathBuf;

use fonts::{FontOrigin, FontStore, FontStoreConfig, FontStyle, Substitution};
use support::{FontSpec, TempDir, ttf};

mod support;

fn open_store(extra_dirs: Vec<PathBuf>, bundle_dir: Option<PathBuf>) -> FontStore {
    FontStore::open(&FontStoreConfig {
        extra_dirs,
        bundle_dir,
        include_system: false,
    })
    .expect("the hermetic store opens")
}

/// L-EASTASIA: the Korean localized name never reaches the
/// installed Malgun Gothic - it falls to SimSun through the
/// substitution row, and the ENGLISH key keeps addressing the
/// installed family.
#[test]
fn korean_localized_name_falls_to_the_asian_default() {
    let dir = TempDir::new("g3-eastasia");
    let mut malgun = FontSpec::new("Malgun Gothic", "Regular");
    malgun.localized_names = vec![(0x0412, "맑은 고딕".to_string())];
    dir.write("a-decoy.ttf", &ttf(&FontSpec::new("DecoyFace", "Regular")));
    dir.write("b-malgun.ttf", &ttf(&malgun));
    dir.write("c-simsun.ttf", &ttf(&FontSpec::new("SimSun", "Regular")));
    let store = open_store(vec![dir.path().to_path_buf()], None);

    // The measured golden shape (L4-144): the runs requesting
    // `맑은 고딕` render from SimSun, LO's default Asian font on the
    // bench - NOT from the installed Malgun Gothic the localized
    // record would reach.
    let selected = store.select("맑은 고딕", FontStyle::default());
    assert_eq!(
        selected.path.file_name().and_then(|n| n.to_str()),
        Some("c-simsun.ttf"),
        "the Korean name falls to the Asian default, not the installed face"
    );
    assert_eq!(selected.family, "SimSun");
    let Some(Substitution {
        original,
        replacement,
    }) = &selected.substituted
    else {
        panic!("the Asian-default substitution must be recorded");
    };
    assert_eq!(original, "맑은 고딕");
    assert_eq!(replacement, "SimSun");
    assert!(
        !matches!(store.resolve("맑은 고딕").origin, FontOrigin::LastResort),
        "the Korean name must not fall back to LastResort"
    );

    // Control: the ENGLISH key still addresses the installed family
    // (the measured law is the localized name, not the face).
    let english = store.select("Malgun Gothic", FontStyle::default());
    assert_eq!(
        english.path.file_name().and_then(|n| n.to_str()),
        Some("b-malgun.ttf"),
        "the English key keeps the installed face"
    );
    assert_eq!(english.family, "Malgun Gothic");
}

/// L-FONTTABLE taglia (a): the measured flat rows. The fixture
/// installs every SUBSTITUTE family (plus a decoy that sorts first,
/// so the LastResort of the RED cannot mask the miss) and asks for
/// each absent family - the selection must read the measured
/// LibreOffice substitute.
#[test]
fn measured_missing_families_resolve_to_their_libreoffice_substitutes() {
    let bundle = TempDir::new("g3-fonttable-flat");
    bundle.write("a-decoy.ttf", &ttf(&FontSpec::new("DecoyFace", "Regular")));
    for (file, family, subfamily) in [
        ("b-libsans.ttf", "Liberation Sans", "Regular"),
        ("b-libsans-bold.ttf", "Liberation Sans", "Bold"),
        ("b-libserif.ttf", "Liberation Serif", "Regular"),
        ("b-libserif-bold.ttf", "Liberation Serif", "Bold"),
        ("b-arialnarrow.ttf", "Arial Narrow", "Regular"),
        ("b-calibrilight.ttf", "Calibri Light", "Regular"),
        ("b-footlight.ttf", "Footlight MT Light", "Regular"),
        ("b-simsun.ttf", "SimSun", "Regular"),
        // The comma-form base (L-FONTTABLE (b)): the REAL Arial the
        // "Arial,Bold" name reads.
        ("b-arial.ttf", "Arial", "Regular"),
        ("b-arial-bold.ttf", "Arial", "Bold"),
    ] {
        bundle.write(file, &ttf(&FontSpec::new(family, subfamily)));
    }
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    let rows = [
        // The swiss voice of the fontTable (the parametric probe:
        // family=swiss -> Liberation Sans reg / Arial-Black bold).
        ("Arial Nova", "Liberation Sans"),
        ("Humnst777 Lt BT", "Liberation Sans"),
        ("NTA", "Liberation Sans"),
        // The token rows (the measured per-token map).
        ("Frutiger LT Std 57 Cn", "Arial Narrow"),
        ("Frutiger LT Std 45 Light", "Calibri Light"),
        ("MyriadMMLight", "Calibri Light"),
        ("Helvetica Neue 45 Light", "Calibri Light"),
        ("Open Sans Light", "Footlight MT Light"),
        // The bold-name aliases of installed families.
        ("Arial Bold", "Liberation Sans"),
        // ERRATA (L-FONTTABLE (b), the verdict's condition 1): the
        // former flat row ("Arial,Bold" -> Liberation Sans) was a
        // demonstrated mis-measure - the comma form is the PDF
        // "family,style" convention and reads the REAL installed
        // Arial (verbale §2.6, the M2 probe with the carrier's own
        // voice and the L4-112 golden: only ArialMT/Arial-BoldMT).
        ("Arial,Bold", "Arial"),
        ("Times New Roman Bold", "Liberation Serif"),
        // The roman default.
        ("KaTeX_Main", "Liberation Serif"),
        // The Chinese localized name row (L-LOCALNAME keeps the
        // cascade hit on the bench; the row carries the machines
        // without the localized record).
        ("宋体", "SimSun"),
    ];
    for (requested, substitute) in rows {
        let selected = store.select(requested, FontStyle::default());
        assert_eq!(
            selected.family, substitute,
            "the measured LO mapping for {requested}"
        );
        assert!(
            !matches!(store.resolve(requested).origin, FontOrigin::LastResort),
            "{requested} must not fall back to LastResort"
        );
    }

    // The BOLD usage of the bold-name aliases reads the real bold
    // face of the substituted family (the goldens: LiberationSans-
    // Bold on L2-044, LiberationSerif-Bold on L5-209). The comma
    // form reads the real Arial's own bold face (L4-112:
    // Arial-BoldMT).
    let bold = store.select(
        "Arial Bold",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Liberation Sans");
    assert_eq!(bold.subfamily, "Bold");
    assert!(!bold.approximated, "the real bold face, exact");
    let bold = store.select(
        "Arial,Bold",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Arial");
    assert_eq!(bold.subfamily, "Bold");
    assert!(!bold.approximated, "the comma form's real bold face, exact");
    let bold = store.select(
        "Times New Roman Bold",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(bold.family, "Liberation Serif");
    assert_eq!(bold.subfamily, "Bold");
    assert!(!bold.approximated, "the real bold face, exact");
}

/// L-FONTTABLE taglia (a), the style-qualified half of the swiss
/// default: the BOLD usage of `Arial Nova` reads Arial Black (the
/// L2-030 golden - the document's ONLY missing family is Arial
/// Nova x448 and the golden embeds LiberationSans for the regular
/// runs and Arial-Black for the bold ones; the parametric probe
/// `probe_fonttable.py` measured the same split for every swiss
/// voice). The bold side of the other swiss families is a declared
/// approximation (LiberationSans-Bold) - their carriers mix
/// families, the attribution is not clean (taglia (b) territory).
#[test]
fn arial_nova_bold_reads_arial_black() {
    let bundle = TempDir::new("g3-arialnova-bold");
    bundle.write("a-decoy.ttf", &ttf(&FontSpec::new("DecoyFace", "Regular")));
    bundle.write(
        "b-libsans.ttf",
        &ttf(&FontSpec::new("Liberation Sans", "Regular")),
    );
    bundle.write(
        "b-libsans-bold.ttf",
        &ttf(&FontSpec::new("Liberation Sans", "Bold")),
    );
    bundle.write(
        "b-arialblack.ttf",
        &ttf(&FontSpec::new("Arial Black", "Regular")),
    );
    let store = open_store(Vec::new(), Some(bundle.path().to_path_buf()));

    // Regular stays on the plain row (Liberation Sans).
    let regular = store.select("Arial Nova", FontStyle::default());
    assert_eq!(regular.family, "Liberation Sans");

    // Bold reads the measured Arial Black (the L2-030 golden).
    let bold = store.select(
        "Arial Nova",
        FontStyle {
            bold: true,
            italic: false,
        },
    );
    assert_eq!(
        bold.family, "Arial Black",
        "the measured swiss bold default: {:?}",
        bold
    );
    let Some(Substitution {
        original,
        replacement,
    }) = &bold.substituted
    else {
        panic!("the style-qualified Arial Nova substitution must fire");
    };
    assert_eq!(original, "Arial Nova");
    assert_eq!(replacement, "Arial Black");
}

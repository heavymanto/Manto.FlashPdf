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

//! L-NEARNAME (R-10, probes 574, 575 and 577): a family missing under its
//! exact name reads the installed one that differs only by spaces, hyphens
//! and the like; the PostScript spellings of the common families have
//! their own rows.

use fonts::{FontOrigin, FontStore, FontStoreConfig, FontStyle};
use support::{FontSpec, TempDir, ttf};

mod support;

const PLAIN: FontStyle = FontStyle {
    bold: false,
    italic: false,
};
const BOLD: FontStyle = FontStyle {
    bold: true,
    italic: false,
};

fn park(tag: &str, families: &[&str]) -> (TempDir, FontStore) {
    let dir = TempDir::new(tag);
    dir.write("a-decoy.ttf", &ttf(&FontSpec::new("Aaa Decoy", "Regular")));
    for (index, family) in families.iter().enumerate() {
        for subfamily in ["Regular", "Bold"] {
            let name = format!("b-{index:03}-{subfamily}.ttf");
            dir.write(&name, &ttf(&FontSpec::new(family, subfamily)));
        }
    }
    let store = FontStore::open(&FontStoreConfig {
        extra_dirs: vec![dir.path().to_path_buf()],
        bundle_dir: None,
        include_system: false,
    })
    .expect("the hermetic store opens");
    (dir, store)
}

const FAMILIES: [&str; 13] = [
    "Arial",
    "Arial Black",
    "Arial Narrow",
    "Arial Unicode MS",
    "Calibri Light",
    "Carlito",
    "Courier New",
    "Garamond",
    "Liberation Mono",
    "Liberation Sans",
    "Liberation Serif",
    "SimSun",
    "Times New Roman",
];

fn reads(store: &FontStore, requested: &str, family: &str) {
    for (style, subfamily) in [(PLAIN, "Regular"), (BOLD, "Bold")] {
        let selected = store.select(requested, style);
        assert_eq!(selected.family, family, "{requested}");
        assert_eq!(selected.subfamily, subfamily, "{requested}");
    }
}

#[test]
fn spaces_and_hyphens_do_not_tell_families_apart() {
    let (_dir, store) = park("near-name", &FAMILIES);
    for (requested, family) in [
        ("ArialNarrow", "Arial Narrow"),
        ("Arial-Narrow", "Arial Narrow"),
        ("ARIAL_NARROW", "Arial Narrow"),
        ("Arial  Narrow", "Arial Narrow"),
        ("Arial-Black", "Arial Black"),
        ("Calibri-Light", "Calibri Light"),
        ("CalibriLight", "Calibri Light"),
        ("CourierNew", "Courier New"),
        ("Sim Sun", "SimSun"),
        ("TimesNewRoman", "Times New Roman"),
    ] {
        reads(&store, requested, family);
        let substitution = store.select(requested, PLAIN).substituted;
        let substitution = substitution.expect("the change of name is recorded");
        assert_eq!(substitution.original, requested);
        assert_eq!(substitution.replacement, family);
    }
}

#[test]
fn the_style_behind_a_comma_is_ignored() {
    let (_dir, store) = park("near-name-comma", &FAMILIES);
    reads(&store, "ArialNarrow,Bold", "Arial Narrow");
    reads(&store, "TimesNewRoman,Bold", "Times New Roman");
}

#[test]
fn an_exact_name_comes_first() {
    let (_dir, store) = park("near-name-exact", &["Arial-Narrow", "ArialNarrow"]);
    reads(&store, "ArialNarrow", "ArialNarrow");
    reads(&store, "Arial-Narrow", "Arial-Narrow");
    // Between two families equally near, the choice is stable.
    reads(&store, "Arial Narrow", "Arial-Narrow");
}

#[test]
fn a_near_name_is_not_replaced_by_the_style_rows() {
    let (_dir, store) = park("near-name-open-sans", &["Open Sans", "OpenSymbol"]);
    reads(&store, "OpenSans", "Open Sans");
}

#[test]
fn a_name_of_signs_is_near_to_nothing() {
    let (_dir, store) = park("near-name-signs", &["--"]);
    let selected = store.select("***", PLAIN);
    assert!(matches!(selected.origin, FontOrigin::LastResort));
}

#[test]
fn the_postscript_names_read_their_family() {
    let (_dir, store) = park("near-name-ps", &FAMILIES);
    for (requested, family) in [
        ("Times-Roman", "Liberation Serif"),
        ("Times Roman", "Liberation Serif"),
        ("TimesRoman", "Liberation Serif"),
        ("Times-Bold", "Liberation Serif"),
        ("Times-Italic", "Liberation Serif"),
        ("TimesNewRomanPS", "Times New Roman"),
        ("TimesNewRomanPSMT", "Times New Roman"),
        ("Times New Roman PSMT", "Times New Roman"),
        ("TimesNewRomanMT", "Times New Roman"),
        ("CourierNewPSMT", "Courier New"),
        ("ArialNarrowMT", "Arial Narrow"),
        ("GaramondMT", "Garamond"),
        ("Courier-Bold", "Liberation Mono"),
        ("Helvetica-Bold", "Liberation Sans"),
        ("Arial-BoldMT", "Liberation Sans"),
        ("Arial-ItalicMT", "Liberation Sans"),
        ("Arial-BoldItalicMT", "Liberation Sans"),
        ("Times-BoldItalic", "Liberation Serif"),
        ("Helvetica-Oblique", "Liberation Sans"),
        ("Helvetica-BoldOblique", "Liberation Sans"),
        ("TimesNewRoman-Bold", "Liberation Serif"),
        ("ArialNarrow-Bold", "Liberation Sans"),
        ("ArialNarrow Bold", "Liberation Sans"),
    ] {
        reads(&store, requested, family);
    }
}

#[test]
fn the_script_behind_a_name_is_ignored() {
    let (_dir, store) = park("near-name-script", &FAMILIES);
    reads(&store, "Arial CE", "Arial");
    reads(&store, "Arial CYR", "Arial");
    reads(&store, "Courier New CYR", "Courier New");
    reads(&store, "Times New Roman CYR", "Times New Roman");
}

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

//! L-ASIANLATIN (R-10, probes 652-654): Latin text whose family has an
//! Asian name the machine does not hold.

use fonts::{
    DocumentFontContext, FontClass, FontPitchKind, FontStore, FontStoreConfig, FontStyle,
    set_document_context,
};
use support::{FontSpec, TempDir, ttf};

mod support;

fn park(families: &[&str]) -> (TempDir, FontStore) {
    let dir = TempDir::new("asian-latin");
    for (index, family) in families.iter().enumerate() {
        let name = format!("{index:03}.ttf");
        dir.write(&name, &ttf(&FontSpec::new(family, "Regular")));
    }
    let store = FontStore::open(&FontStoreConfig {
        extra_dirs: vec![dir.path().to_path_buf()],
        bundle_dir: None,
        include_system: false,
    })
    .expect("the hermetic store opens");
    (dir, store)
}

const FAMILIES: [&str; 8] = [
    "Arial Unicode MS",
    "Carlito",
    "Liberation Sans",
    "Liberation Serif",
    "MS Gothic",
    "MS UI Gothic",
    "Malgun Gothic",
    "SimSun",
];

type Voice = (String, Option<FontClass>, Option<FontPitchKind>);

fn context(voices: [Voice; 1]) -> DocumentFontContext {
    DocumentFontContext::new(voices.to_vec(), Vec::new(), Vec::new())
}

fn family(store: &FontStore, requested: &str, bold: bool) -> String {
    let style = FontStyle {
        bold,
        italic: false,
    };
    store.select(requested, style).family
}

#[test]
fn a_known_asian_name_has_its_own_stand_in_whatever_its_voice() {
    let (_dir, store) = park(&FAMILIES);
    for (name, expected) in [
        ("ＭＳ 明朝", "Arial Unicode MS"),
        ("PMingLiU", "Arial Unicode MS"),
        ("Meiryo", "MS Gothic"),
        ("SimHei", "SimSun"),
        ("굴림", "Malgun Gothic"),
        // `sonda675.py`: the monospaced twins and the vertical names.
        ("DotumChe", "Malgun Gothic"),
        ("GungsuhChe", "Arial Unicode MS"),
        ("MingLiU", "Arial Unicode MS"),
        ("@Gulim", "Malgun Gothic"),
        ("@SimHei", "SimSun"),
        ("@MS PMincho", "Arial Unicode MS"),
    ] {
        for class in [FontClass::Roman, FontClass::Swiss] {
            let voices = [(name.to_string(), Some(class), None)];
            let _guard = set_document_context(context(voices));
            for bold in [false, true] {
                assert_eq!(family(&store, name, bold), expected, "{name} {bold}");
            }
        }
        assert_eq!(family(&store, name, false), expected, "{name}, no voice");
    }
}

#[test]
fn an_unknown_asian_name_follows_the_voice() {
    let (_dir, store) = park(&FAMILIES);
    for (class, expected) in [
        (FontClass::Roman, "SimSun"),
        (FontClass::Swiss, "MS UI Gothic"),
    ] {
        let _guard = set_document_context(context([("等线".to_string(), Some(class), None)]));
        assert_eq!(family(&store, "等线", false), expected);
        assert_eq!(family(&store, "等线", true), expected);
    }
    assert_eq!(family(&store, "不存在", false), "SimSun");
}

#[test]
fn a_missing_family_with_a_latin_name_keeps_its_class() {
    let (_dir, store) = park(&FAMILIES);
    let voices = [("DengXian".to_string(), Some(FontClass::Swiss), None)];
    let _guard = set_document_context(context(voices));
    assert_eq!(family(&store, "DengXian", false), "Liberation Sans");
}

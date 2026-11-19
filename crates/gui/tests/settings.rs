// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 tests of the persisted settings (T15m): the two keys that
//! survive the session (`lang`, `theme`) in an ASCII-tolerant
//! `settings.txt` next to the exe, pattern `mrp-tui\src\settings.rs`
//! shrunk to what this shell needs. Pure data - no control is
//! touched. RED: the module does not exist yet (E0432).

use std::fs;
use std::path::PathBuf;

use gui::lang::Lang;
use gui::settings::Settings;
use gui::theme::ThemeId;

/// A scratch file of this test only (Sacra 2: isolation).
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gui-settings-{}-{}", name, std::process::id()));
    fs::create_dir_all(&dir).expect("the scratch directory builds");
    dir.join("settings.txt")
}

#[test]
fn the_defaults_are_english_and_light() {
    assert_eq!(Settings::DEFAULT.lang, Lang::En);
    assert_eq!(Settings::DEFAULT.theme, ThemeId::Light);
}

#[test]
fn the_text_round_trips() {
    let settings = Settings {
        lang: Lang::It,
        theme: ThemeId::Dark,
    };
    let text = settings.to_text();
    assert!(text.contains("lang=it"), "the language is a line: {text}");
    assert!(text.contains("theme=dark"), "the theme is a line: {text}");
    assert_eq!(Settings::from_text(&text), settings);
}

#[test]
fn an_empty_or_broken_file_is_the_factory_default() {
    // Missing keys, unknown keys, junk lines: never an error, the
    // unread parts become defaults (the tolerant reader of RustPad).
    assert_eq!(Settings::from_text(""), Settings::DEFAULT);
    assert_eq!(Settings::from_text("# a comment only\n"), Settings::DEFAULT);
    assert_eq!(
        Settings::from_text("garbage without equals\n"),
        Settings::DEFAULT
    );
    assert_eq!(
        Settings::from_text("lang=??\ntheme=blue\n"),
        Settings::DEFAULT
    );
    // A broken file on disk is the same as no file at all.
    let path = scratch("broken");
    fs::write(&path, b"\0\xFF not utf-8\xff\n").expect("the broken seed writes");
    assert_eq!(Settings::load(&path), Settings::DEFAULT);
    let missing = scratch("missing");
    let _ = fs::remove_file(&missing);
    assert_eq!(Settings::load(&missing), Settings::DEFAULT);
}

#[test]
fn unknown_values_keep_the_other_key() {
    // One bad key does not take the good one down with it.
    let settings = Settings::from_text("lang=it\ntheme=blue\n");
    assert_eq!(settings.lang, Lang::It);
    assert_eq!(settings.theme, ThemeId::Light);
}

#[test]
fn the_reader_trims_and_forgives_case() {
    // A hand-edited file speaks spaces and capitals; the codes of
    // `Lang` and `ThemeId` are lowercase, the reader normalizes.
    let settings = Settings::from_text("  LANG = IT \n Theme = DARK \n");
    assert_eq!(settings.lang, Lang::It);
    assert_eq!(settings.theme, ThemeId::Dark);
}

#[test]
fn the_file_survives_a_save_and_a_load() {
    let path = scratch("roundtrip");
    let settings = Settings {
        lang: Lang::It,
        theme: ThemeId::Dark,
    };
    Settings::save(&path, &settings).expect("the save writes");
    assert_eq!(Settings::load(&path), settings);
    // The text is ASCII: a hand edit in Notepad cannot corrupt it.
    let text = fs::read_to_string(&path).expect("the file reads back");
    assert!(text.is_ascii(), "the file is ASCII: {text:?}");
    let _ = fs::remove_file(&path);
}

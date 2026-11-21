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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the persisted settings (T15m, extended to the six
//! MantoPad themes in T15q): the two keys that survive the session
//! (`lang`, `theme`) in an ASCII-tolerant `settings.txt` next to the
//! exe, pattern `mrp-tui\src\settings.rs` shrunk to what this shell
//! needs. Pure data - no control is touched. RED (T15q): the settings
//! still carry the old two-theme `ThemeId`, so the six-theme literals
//! do not even compile (E0308).

use std::fs;
use std::path::PathBuf;

use gui::lang::Lang;
use gui::settings::{Settings, StilePulsanti};
use gui::temi::term::ThemeId;

/// A scratch file of this test only (Sacra 2: isolation).
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gui-settings-{}-{}", name, std::process::id()));
    fs::create_dir_all(&dir).expect("the scratch directory builds");
    dir.join("settings.txt")
}

#[test]
fn the_defaults_are_english_and_dark() {
    // The factory default of the egui shell is the Dark theme of
    // MantoPad (reviser decision Q6, T15p passo 0) - a missing file
    // is a fresh install.
    assert_eq!(Settings::DEFAULT.lang, Lang::En);
    assert_eq!(Settings::DEFAULT.theme, ThemeId::Dark);
    assert_eq!(Settings::default(), Settings::DEFAULT);
}

#[test]
fn the_text_round_trips() {
    let settings = Settings {
        lang: Lang::It,
        theme: ThemeId::Night,
        stile: StilePulsanti::Testo,
    };
    let text = settings.to_text();
    assert!(text.contains("lang=it"), "the language is a line: {text}");
    assert!(text.contains("theme=night"), "the theme is a line: {text}");
    assert_eq!(Settings::from_text(&text), settings);
}

#[test]
fn the_six_theme_codes_round_trip() {
    // The settings speak all six MantoPad themes, by their stable
    // codes.
    for theme in ThemeId::ALL {
        let settings = Settings {
            lang: Lang::En,
            theme,
            stile: StilePulsanti::Testo,
        };
        let text = settings.to_text();
        assert!(
            text.contains(&format!("theme={}", theme.code())),
            "{theme:?}"
        );
        assert_eq!(Settings::from_text(&text), settings, "{theme:?}");
    }
}

#[test]
fn an_old_two_theme_file_still_works() {
    // A `settings.txt` written by the nwg shell (T15m) keeps working:
    // `light` and `dark` are codes of the six-theme enum too (Q6).
    assert_eq!(Settings::from_text("theme=light\n").theme, ThemeId::Light);
    assert_eq!(Settings::from_text("theme=dark\n").theme, ThemeId::Dark);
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
    assert_eq!(settings.theme, ThemeId::Dark);
}

#[test]
fn the_reader_trims_and_forgives_case() {
    // A hand-edited file speaks spaces and capitals; the codes of
    // `Lang` and `ThemeId` are lowercase, the reader normalizes.
    let settings = Settings::from_text("  LANG = IT \n Theme = DEBIAN \n");
    assert_eq!(settings.lang, Lang::It);
    assert_eq!(settings.theme, ThemeId::Debian);
}

#[test]
fn the_file_survives_a_save_and_a_load() {
    let path = scratch("roundtrip");
    let settings = Settings {
        lang: Lang::It,
        theme: ThemeId::Console,
        stile: StilePulsanti::Icone,
    };
    Settings::save(&path, &settings).expect("the save writes");
    assert_eq!(Settings::load(&path), settings);
    // The text is ASCII: a hand edit in Notepad cannot corrupt it.
    let text = fs::read_to_string(&path).expect("the file reads back");
    assert!(text.is_ascii(), "the file is ASCII: {text:?}");
    let _ = fs::remove_file(&path);
}

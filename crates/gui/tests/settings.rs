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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! UX01 RED: the persisted settings of the redesign. Two changes the
//! spec (§1, §11) and the reviser (28 nov 2026) decided: the theme is
//! now an OPTION - a fresh install carries no theme and follows the
//! Windows one, the choice of the user is remembered from the first
//! explicit pick; and the button style is GONE (`StilePulsanti` and
//! its `buttons=` key eliminated - a file that still speaks it just
//! ignores the line). The six-theme codes migrate through
//! `ThemeId::parse` (night/debian/console -> Dark, minimal/light ->
//! Light). Pure data - no control is touched. RED: `gui::tema` does
//! not exist yet (E0432) and `Settings` still carries the mandatory
//! theme and the style.

use std::fs;
use std::path::PathBuf;

use gui::lang::Lang;
use gui::settings::Settings;
use gui::tema::ThemeId;

/// A scratch file of this test only (Sacra 2: isolation).
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gui-settings-{}-{}", name, std::process::id()));
    fs::create_dir_all(&dir).expect("the scratch directory builds");
    dir.join("settings.txt")
}

#[test]
fn the_default_follows_the_system_theme() {
    // A fresh install carries NO theme: the window follows the light
    // or dark theme of Windows until the user picks one (reviser
    // decision, 28 nov 2026 - the "predefinita" of the spec §2.1
    // speaks of the cool TINT, not of the theme).
    assert_eq!(Settings::DEFAULT.lang, Lang::En);
    assert_eq!(Settings::DEFAULT.theme, None);
    assert_eq!(Settings::default(), Settings::DEFAULT);
}

#[test]
fn the_text_round_trips_a_chosen_theme() {
    let settings = Settings {
        lang: Lang::It,
        theme: Some(ThemeId::Dark),
    };
    let text = settings.to_text();
    assert!(text.contains("lang=it"), "the language is a line: {text}");
    assert!(text.contains("theme=dark"), "the theme is a line: {text}");
    assert_eq!(Settings::from_text(&text), settings);
}

#[test]
fn a_missing_theme_writes_no_line_and_reads_back_none() {
    // The follow-the-system state survives a save/load round trip:
    // no `theme=` line is written, and the reader reads None.
    let settings = Settings {
        lang: Lang::En,
        theme: None,
    };
    let text = settings.to_text();
    assert!(
        !text.contains("theme="),
        "no theme line while following the system: {text}"
    );
    assert_eq!(Settings::from_text(&text), settings);
}

#[test]
fn the_removed_themes_migrate() {
    // §11: a file written by the six-theme shell still speaks -
    // through the tolerant parse of the two-theme `ThemeId`.
    assert_eq!(
        Settings::from_text("theme=night\n").theme,
        Some(ThemeId::Dark)
    );
    assert_eq!(
        Settings::from_text("theme=debian\n").theme,
        Some(ThemeId::Dark)
    );
    assert_eq!(
        Settings::from_text("theme=console\n").theme,
        Some(ThemeId::Dark)
    );
    assert_eq!(
        Settings::from_text("theme=minimal\n").theme,
        Some(ThemeId::Light)
    );
    assert_eq!(
        Settings::from_text("theme=light\n").theme,
        Some(ThemeId::Light)
    );
    assert_eq!(
        Settings::from_text("theme=dark\n").theme,
        Some(ThemeId::Dark)
    );
}

#[test]
fn the_button_style_key_is_gone_and_ignored() {
    // §11: the Button style setting is eliminated. A file that still
    // carries `buttons=` (any value) reads as if the line were not
    // there - the key is simply not ours anymore.
    assert_eq!(Settings::from_text("buttons=icons\n"), Settings::DEFAULT);
    assert_eq!(Settings::from_text("buttons=text\n"), Settings::DEFAULT);
    assert_eq!(Settings::from_text("buttons=??\n"), Settings::DEFAULT);
    let settings = Settings::from_text("lang=it\nbuttons=icons\n");
    assert_eq!(settings.lang, Lang::It);
    assert_eq!(settings.theme, None);
    // And a saved file never writes the key back.
    let text = Settings::DEFAULT.to_text();
    assert!(
        !text.contains("buttons"),
        "the saved file speaks no button style: {text}"
    );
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
    assert_eq!(settings.theme, None, "an unknown theme follows the system");
}

#[test]
fn the_reader_trims_and_forgives_case() {
    // A hand-edited file speaks spaces and capitals; the codes of
    // `Lang` and `ThemeId` are lowercase, the reader normalizes.
    let settings = Settings::from_text("  LANG = IT \n Theme = DARK \n");
    assert_eq!(settings.lang, Lang::It);
    assert_eq!(settings.theme, Some(ThemeId::Dark));
}

#[test]
fn the_file_survives_a_save_and_a_load() {
    let path = scratch("roundtrip");
    let settings = Settings {
        lang: Lang::It,
        theme: Some(ThemeId::Light),
    };
    Settings::save(&path, &settings).expect("the save writes");
    assert_eq!(Settings::load(&path), settings);
    // The text is ASCII: a hand edit in Notepad cannot corrupt it.
    let text = fs::read_to_string(&path).expect("the file reads back");
    assert!(text.is_ascii(), "the file is ASCII: {text:?}");
    let _ = fs::remove_file(&path);
}

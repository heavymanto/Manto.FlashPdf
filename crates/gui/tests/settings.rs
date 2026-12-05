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

//! UX01/UX02 RED: the persisted settings of the redesign. UX01: the
//! theme is an OPTION (a fresh install follows the Windows one) and
//! the button style key is gone. UX02 (§1 persistence table): the
//! settings also remember the tint, the layout, the output mode, the
//! destination, the two existing-files flags and the view-switch
//! toast. The six-theme codes migrate through `ThemeId::parse`
//! (night/debian/console -> Dark, minimal/light -> Light). Pure
//! data, no control is touched. RED: `gui::stato` does not exist
//! yet (E0432) and `Settings` still carries only lang and theme.

use std::fs;
use std::path::{Path, PathBuf};

use gui::lang::Lang;
use gui::settings::{Destinazione, Layout, ModoUscita, Settings};
use gui::stato::{Fase, FiltroStato};
use gui::tema::{ThemeId, Tinta};

use gui::core::{RowStatus, Session, SessionOptions};
use gui::finestra::Finestra;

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
fn the_defaults_of_the_redesign_preferences() {
    // §1 persistence table: the factory defaults of every remembered
    // preference - Step by step first, one PDF per document next to
    // each document, overwrite on, no clearing, cool tint, no toast
    // seen yet.
    let s = Settings::DEFAULT;
    assert_eq!(s.tint, Tinta::Cool);
    assert_eq!(s.layout, Layout::StepByStep);
    assert_eq!(s.output, ModoUscita::PerDocument);
    assert_eq!(s.destination, Destinazione::StessaCartella);
    assert!(s.overwrite_existing);
    assert!(!s.clear_destination_first);
    assert!(!s.seen_view_switch_toast);
}

#[test]
fn the_preferences_round_trip() {
    let settings = Settings {
        lang: Lang::It,
        theme: Some(ThemeId::Dark),
        tint: Tinta::Warm,
        layout: Layout::SingleScreen,
        output: ModoUscita::Merged,
        destination: Destinazione::Cartella(Path::new(r"C:\Out Folder").to_path_buf()),
        overwrite_existing: false,
        clear_destination_first: true,
        subfolders: false,
        seen_view_switch_toast: true,
    };
    let text = settings.to_text();
    assert!(text.contains("tint=warm"), "{text}");
    assert!(text.contains("layout=single"), "{text}");
    assert!(text.contains("output=merged"), "{text}");
    assert!(text.contains(r"destination=C:\Out Folder"), "{text}");
    assert!(text.contains("overwrite=off"), "{text}");
    assert!(text.contains("clear=on"), "{text}");
    assert!(text.contains("subfolders=off"), "{text}");
    assert!(text.contains("toast=on"), "{text}");
    assert_eq!(Settings::from_text(&text), settings);
}

#[test]
fn the_subfolders_flag_persists_and_rules_the_next_adds() {
    // CLAUDE's voice 18: ONE value for the whole app, saved in
    // settings (default on), ruling the NEXT folder adds.
    let predefinite = Settings::DEFAULT;
    assert!(predefinite.subfolders, "il default e' acceso");
    let off = Settings::from_text("subfolders=off");
    assert!(!off.subfolders);
    assert!(off.to_text().contains("subfolders=off"));
    // The Finestra door speaks the ONE value: the session options
    // follow the flag, whatever they wore before.
    let mut f = Finestra::nuova(
        Session::new(SessionOptions {
            pattern: None,
            recursive: false,
            existing: batch::ExistingFiles::Overwrite,
        }),
        ThemeId::Dark,
    );
    f.imposta_ricorsivo(true);
    assert!(
        f.session().options().recursive,
        "il flag acceso parla alla sessione"
    );
    f.imposta_ricorsivo(false);
    assert!(
        !f.session().options().recursive,
        "il flag spento parla alla sessione"
    );
    f.imposta_ricorsivo(true);
    assert!(f.session().options().recursive, "e si riaccende");
}

#[test]
fn the_destination_same_line_round_trips() {
    let settings = Settings {
        destination: Destinazione::StessaCartella,
        ..Settings::DEFAULT
    };
    let text = settings.to_text();
    assert!(text.contains("destination=same"), "{text}");
    assert_eq!(
        Settings::from_text(&text).destination,
        Destinazione::StessaCartella
    );
}

#[test]
fn an_old_settings_file_migrates_with_the_new_defaults() {
    // A file written by the UX01 shell (lang and the optional theme
    // only) reads back with every new preference at its default.
    let settings = Settings::from_text("lang=it\ntheme=dark\n");
    assert_eq!(settings.lang, Lang::It);
    assert_eq!(settings.theme, Some(ThemeId::Dark));
    assert_eq!(settings.tint, Tinta::Cool);
    assert_eq!(settings.layout, Layout::StepByStep);
    assert_eq!(settings.output, ModoUscita::PerDocument);
    assert_eq!(settings.destination, Destinazione::StessaCartella);
    assert!(settings.overwrite_existing);
    assert!(!settings.clear_destination_first);
    assert!(!settings.seen_view_switch_toast);
}

#[test]
fn unknown_preference_values_keep_the_other_keys() {
    let settings = Settings::from_text(
        "lang=it\ntint=blue\nlayout=wizard\noutput=both\ndestination=\noverwrite=maybe\nclear=??\ntoast=perhaps\n",
    );
    assert_eq!(settings.lang, Lang::It);
    assert_eq!(settings.tint, Tinta::Cool);
    assert_eq!(settings.layout, Layout::StepByStep);
    assert_eq!(settings.output, ModoUscita::PerDocument);
    assert_eq!(settings.destination, Destinazione::StessaCartella);
    assert!(settings.overwrite_existing);
    assert!(!settings.clear_destination_first);
    assert!(!settings.seen_view_switch_toast);
}

#[test]
fn the_file_survives_a_save_and_a_load() {
    let path = scratch("roundtrip2");
    let settings = Settings {
        lang: Lang::It,
        theme: Some(ThemeId::Light),
        tint: Tinta::Neutral,
        layout: Layout::SingleScreen,
        output: ModoUscita::Merged,
        destination: Destinazione::Cartella(Path::new(r"C:\Documents\PDF").to_path_buf()),
        overwrite_existing: false,
        clear_destination_first: false,
        subfolders: true,
        seen_view_switch_toast: true,
    };
    Settings::save(&path, &settings).expect("the save writes");
    assert_eq!(Settings::load(&path), settings);
    let _ = fs::remove_file(&path);
}

// --- UX02: the phase and the status filter of the single state ---

#[test]
fn the_phase_derives_from_the_list_and_the_run() {
    // §4: empty list -> Empty; a run in flight -> Converting; a run
    // resolved (not yet cleared) -> Done; otherwise Ready. The empty
    // list wins over everything (no list, no run).
    assert_eq!(Fase::di(0, false, false), Fase::Empty);
    assert_eq!(Fase::di(0, true, false), Fase::Empty, "no list, no run");
    assert_eq!(Fase::di(3, false, false), Fase::Ready);
    assert_eq!(Fase::di(3, true, false), Fase::Converting);
    assert_eq!(Fase::di(3, true, true), Fase::Converting, "open wins");
    assert_eq!(Fase::di(3, false, true), Fase::Done);
    // A cleared list after a run starts over.
    assert_eq!(Fase::di(0, false, true), Fase::Empty);
}

#[test]
fn the_status_filter_matches_the_rows_it_names() {
    // §6.3: Fallback is a Done row that carries a reason; the filter
    // speaks the five states of the pill row, in that order.
    assert_eq!(
        FiltroStato::ALL,
        [
            FiltroStato::All,
            FiltroStato::Done,
            FiltroStato::Fallback,
            FiltroStato::Queued,
            FiltroStato::Failed,
        ]
    );
    let casi: [(RowStatus, bool); 5] = [
        (RowStatus::Pending, false),
        (RowStatus::Working, false),
        (RowStatus::Done, false),
        (RowStatus::Done, true),
        (RowStatus::Failed("boom".to_owned()), false),
    ];
    // Every row matches All.
    for (stato, motivo) in &casi {
        assert!(FiltroStato::All.corrisponde(stato, *motivo));
    }
    assert!(FiltroStato::Done.corrisponde(&RowStatus::Done, false));
    assert!(
        !FiltroStato::Done.corrisponde(&RowStatus::Done, true),
        "a fallback row is not Done"
    );
    assert!(FiltroStato::Fallback.corrisponde(&RowStatus::Done, true));
    assert!(!FiltroStato::Fallback.corrisponde(&RowStatus::Done, false));
    assert!(FiltroStato::Queued.corrisponde(&RowStatus::Pending, false));
    assert!(
        FiltroStato::Queued.corrisponde(&RowStatus::Working, false),
        "queued = not touched yet"
    );
    assert!(!FiltroStato::Queued.corrisponde(&RowStatus::Done, false));
    assert!(FiltroStato::Failed.corrisponde(&RowStatus::Failed("x".to_owned()), false));
    assert!(!FiltroStato::Failed.corrisponde(&RowStatus::Done, false));
    // Skipped speaks with neither Done nor Failed: only All carries it.
    assert!(!FiltroStato::Done.corrisponde(&RowStatus::Skipped, false));
    assert!(!FiltroStato::Failed.corrisponde(&RowStatus::Skipped, false));
    assert!(FiltroStato::All.corrisponde(&RowStatus::Skipped, false));
}

#[test]
fn the_text_round_trips_a_chosen_theme() {
    let settings = Settings {
        lang: Lang::It,
        theme: Some(ThemeId::Dark),
        ..Settings::DEFAULT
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
        ..Settings::DEFAULT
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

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

//! T15s/T15y: the settings popup of the egui shell. The reviser's
//! law (20 nov 2026) abrogates the old draft law: the language and
//! the theme apply THE MOMENT the combo changes (a live preview - the
//! window wears the draft while the popup is open); OK keeps what is
//! worn and writes `settings.txt` (the path is injectable here, so
//! the test never touches the exe's own file); Cancel - and the X -
//! revert to what the window wore when the popup opened. Headless
//! pattern of `tests\finestra.rs` (`ctx.run`, no desktop).

use std::fs;
use std::path::PathBuf;

use eframe::egui::{Context, FullOutput, Pos2, RawInput, Rect, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::lang::Lang;
use gui::settings::Settings;
use gui::tema::ThemeId;

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: batch::ExistingFiles::Overwrite,
    }
}

/// One pass of the window, headless.
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

fn solo_testi(o: &FullOutput) -> Vec<String> {
    fn visita(s: &eframe::egui::Shape, v: &mut Vec<String>) {
        match s {
            eframe::egui::Shape::Text(t) => v.push(t.galley.text().to_string()),
            eframe::egui::Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, &mut v);
    }
    v
}

/// A scratch settings path of this test only (Sacra 2: isolation -
/// the exe's own settings.txt is never touched).
fn percorso_scratch(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("gui-impostazioni-{tag}-{}.txt", std::process::id()))
}

#[test]
fn the_settings_button_and_the_popup_speak() {
    // The surface carries the settings door (localized), and the
    // popup it opens speaks the whole law: the title, the two rows,
    // the OK and Cancel of the draft, the tip that says when they
    // apply. The captions come from the catalog, never hardcoded.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let out = giro(&mut f, &ctx);
    assert!(
        solo_testi(&out).iter().any(|t| t.contains("Settings")),
        "the surface carries the settings door"
    );
    f.apri_impostazioni();
    // The FIRST pass of a new egui Window is a sizing pass: the area
    // is measured but not painted (egui `Area::begin`, state.is_none
    // -> sizing_pass). The painted pass is the next one - pump it.
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    // The tip sentence left the body for the info tooltip
    // (T15-icone-ter): the popup carries the rows and the info
    // glyph, the sentence is pinned by `tests\informazione.rs`.
    for atteso in ["Settings", "Language:", "Theme:", "OK", "Cancel", "i"] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the popup carries {atteso:?}: {testi:?}"
        );
    }
    // The Italian popup speaks too (one door, T15k). The new title
    // is a new window id: one more sizing pass, then the painted one.
    f.set_language(Lang::It);
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in ["Impostazioni", "Lingua:", "Tema:", "Annulla", "i"] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the Italian popup carries {atteso:?}: {testi:?}"
        );
    }
    f.annulla_impostazioni();
}

#[test]
fn the_combos_apply_live_and_cancel_reverts() {
    // The reviser's law (T15y, 20 nov 2026): the theme and the
    // language apply THE MOMENT the combo changes - the window wears
    // the draft while the popup is open (a live preview). OK keeps
    // what is worn and saves it; Cancel (and the X) revert to what
    // the window wore when the popup opened.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    f.apri_impostazioni();
    // A combo change applies NOW - not at OK.
    f.bozza_tema(ThemeId::Light);
    giro(&mut f, &ctx);
    assert_eq!(
        f.tema(),
        ThemeId::Light,
        "the theme applies at the combo change"
    );
    f.bozza_lingua(Lang::It);
    giro(&mut f, &ctx);
    assert!(
        f.session().status_text().contains("Pronto"),
        "the language applies at the combo change: {}",
        f.session().status_text()
    );
    assert!(
        f.impostazioni_aperti(),
        "the popup stays open while previewing"
    );
    // Cancel reverts to what the window wore at open (Dark, English).
    f.annulla_impostazioni();
    giro(&mut f, &ctx);
    assert!(!f.impostazioni_aperti(), "the popup closed");
    assert_eq!(f.tema(), ThemeId::Dark, "the theme went back");
    assert!(
        f.session().status_text().contains("Ready"),
        "the language went back: {}",
        f.session().status_text()
    );
}

#[test]
fn ok_applies_the_draft_and_saves_the_file() {
    // OK applies the language and the theme together and writes
    // `settings.txt` to the injected path: the same tolerant file the
    // startup reads back.
    let percorso = percorso_scratch("ok");
    let _ = fs::remove_file(&percorso);
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    f.imposta_percorso_impostazioni(percorso.clone());
    f.apri_impostazioni();
    f.bozza_lingua(Lang::It);
    f.bozza_tema(ThemeId::Light);
    f.conferma_impostazioni();
    giro(&mut f, &ctx);
    assert!(!f.impostazioni_aperti(), "the popup closed on OK");
    assert_eq!(f.tema(), ThemeId::Light, "the theme applied");
    assert!(
        f.session().status_text().contains("Pronto"),
        "the language applied: {}",
        f.session().status_text()
    );
    // The file speaks the same settings the startup would read back:
    // a CHOSEN theme (Some) - the user picked one, it is remembered.
    let salvate = Settings::load(&percorso);
    assert_eq!(salvate.lang, Lang::It);
    assert_eq!(salvate.theme, Some(ThemeId::Light));
    let _ = fs::remove_file(&percorso);
}

#[test]
fn cancel_writes_nothing() {
    // Cancel discards the draft AND writes no file: the disk only
    // ever sees a deliberate OK.
    let percorso = percorso_scratch("cancel");
    let _ = fs::remove_file(&percorso);
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    f.imposta_percorso_impostazioni(percorso.clone());
    f.apri_impostazioni();
    f.bozza_lingua(Lang::It);
    f.annulla_impostazioni();
    giro(&mut f, &ctx);
    assert!(!percorso.exists(), "no file was written");
    let _ = fs::remove_file(&percorso);
}

#[test]
fn the_draft_reopens_from_the_current() {
    // Reopening starts the draft from what the window wears NOW -
    // not from what the last session drafted and threw away.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    f.set_language(Lang::It);
    giro(&mut f, &ctx);
    f.apri_impostazioni();
    f.bozza_tema(ThemeId::Light);
    f.annulla_impostazioni();
    f.apri_impostazioni();
    // The sizing pass of the window, then the painted one.
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    // The combos speak the CURRENT values (Italian surface, Dark
    // theme name) - the drafted Light is gone.
    assert!(
        testi.iter().any(|t| t.contains("Scuro")),
        "the theme combo starts from the current theme: {testi:?}"
    );
    assert!(
        testi.iter().any(|t| t.contains("Italiano")),
        "the language combo starts from the current language: {testi:?}"
    );
    f.annulla_impostazioni();
}

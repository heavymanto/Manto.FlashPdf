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

//! T15-icone RED (reviser request, 20 nov 2026; passo 0 ratified
//! Q1-Q4): the window can wear ICONS instead of written buttons -
//! both styles stay in the exe, the settings popup carries the
//! choice (live like T15y, saved in `settings.txt`).
//!
//! The laws under test (visible behavior of the painted pass):
//!
//! * Q2: the icons speak a DEDICATED egui font family that carries
//!   only the bundled `emoji-icon-font` (MIT, already in the tree
//!   through eframe's `default_fonts`) - no fallback race, the solid
//!   glyph is the one the cmap promised (passo 0, sonda-glyphs.txt).
//! * Q4: the glyph map is the ratified one (verbale §4) and the
//!   glyphs are "un po' grandi" (reviser Q3): as big as the CONVERTI
//!   door (18 px vs the 12.5 body).
//! * Q3: the doors that become icons are the input row (add
//!   documents, add folder, refresh, settings) and the destination
//!   doors (Choose..., Open folder); CONVERTI stays TEXT (it is the
//!   big door of the window); filter, checkbox and OK/Cancel stay
//!   textual. The written labels step aside - the T15v tooltip
//!   speaks them.
//! * default: TEXT (a fresh install keeps the design the reviser
//!   already approved).
//!
//! RED: `gui::icone` does not exist yet (E0432), `StilePulsanti`
//! does not exist yet, `Finestra::set_stile` does not exist yet.

use std::fs;
use std::path::PathBuf;

use batch::ExistingFiles;
use eframe::egui::{Context, FontFamily, FontId, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::icone;
use gui::settings::{Settings, StilePulsanti};
use gui::temi::term::ThemeId;

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

/// One pass of the window, headless (the `tests\finestra.rs` pattern).
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

fn solo_testi(o: &FullOutput) -> Vec<String> {
    fn visita(s: &Shape, v: &mut Vec<String>) {
        match s {
            Shape::Text(t) => v.push(t.galley.text().to_string()),
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, &mut v);
    }
    v
}

/// The (text, font) pairs of everything the pass painted: the family
/// and the body of a glyph are the visible behavior of the icon law.
fn fonti_testo(o: &FullOutput) -> Vec<(String, FontId)> {
    fn visita(s: &Shape, v: &mut Vec<(String, FontId)>) {
        match s {
            Shape::Text(t) => {
                for sezione in &t.galley.job.sections {
                    let testo = t.galley.job.text[sezione.byte_range.clone()].to_string();
                    v.push((testo, sezione.format.font_id.clone()));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, v)),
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
    std::env::temp_dir().join(format!("gui-icone-{tag}-{}.txt", std::process::id()))
}

#[test]
fn the_ratified_map_of_glyphs_and_the_icon_body() {
    // Q4: the glyph map the reviser ratified (passo 0 verbale §4,
    // verified on the real font by the haiku subagent,
    // `TMP\t15-icone\passo0\glifi-strip2.png`).
    assert_eq!(icone::ADD_FILES, "\u{1F4E5}"); // the inbox tray
    assert_eq!(icone::ADD_FOLDER, "\u{1F5C0}"); // the closed folder
    assert_eq!(icone::REFRESH, "\u{1F503}"); // the circular arrows
    assert_eq!(icone::SETTINGS, "\u{2699}"); // the gear
    assert_eq!(icone::CHOOSE_OUTPUT, "\u{1F5C1}"); // the open folder
    assert_eq!(icone::OPEN_OUTPUT, "\u{1F4E4}"); // the outbox tray
    // "icone un po' grandi" (reviser Q3): bigger than the 12.5 body,
    // as big as the CONVERTI door (FONTE_CONVERTI).
    assert_eq!(icone::CORPO, 18.0);
}

#[test]
fn the_icon_family_is_the_bundled_font() {
    // Q2: the family carries ONLY the bundled emoji-icon-font - the
    // glyph cannot lose the fallback race, there is no race.
    let defs = icone::definizioni();
    assert!(
        defs.font_data.contains_key("emoji-icon-font"),
        "the bundled font stays registered"
    );
    let famiglia = FontFamily::Name(icone::FAMIGLIA.into());
    assert_eq!(
        defs.families.get(&famiglia),
        Some(&vec!["emoji-icon-font".to_owned()]),
        "the icon family speaks only the bundled font"
    );
}

#[test]
fn the_default_window_wears_text_buttons() {
    // A fresh install keeps the design the reviser approved: the
    // written labels are the default, the icons are the choice.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    assert_eq!(f.stile(), StilePulsanti::Testo);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t == "Add documents"),
        "the written label is the default: {testi:?}"
    );
    assert!(
        testi.iter().any(|t| t == "Settings"),
        "the settings door speaks: {testi:?}"
    );
}

#[test]
fn the_icon_style_paints_the_glyphs_in_the_icon_family() {
    // The composition of `main`: the family is registered on the
    // context at creation, so it is active from the FIRST pass.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    f.set_stile(StilePulsanti::Icone);
    let ctx = Context::default();
    ctx.set_fonts(icone::definizioni());
    // The FIRST pass of a fresh context is a sizing pass: the bottom
    // panels (the destination row, CONVERTI) are not painted yet -
    // in either style (verified while writing the test: a fresh
    // TEXT window misses them too). Pump one pass, then measure.
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    // Every ratified glyph is painted - in the icon family, at the
    // icon body ("un po' grandi").
    let fonti = fonti_testo(&out);
    for glifo in [
        icone::ADD_FILES,
        icone::ADD_FOLDER,
        icone::REFRESH,
        icone::SETTINGS,
        icone::CHOOSE_OUTPUT,
        icone::OPEN_OUTPUT,
    ] {
        let parlato = fonti
            .iter()
            .find(|(t, _)| t == glifo)
            .unwrap_or_else(|| panic!("the glyph {glifo:?} is painted: {fonti:?}"));
        assert_eq!(
            parlato.1.family,
            FontFamily::Name(icone::FAMIGLIA.into()),
            "{glifo:?} speaks in the icon family"
        );
        assert_eq!(parlato.1.size, icone::CORPO, "{glifo:?} is big");
    }
    // The written labels stepped aside (the T15v tooltip speaks
    // them - a plain pass paints no tooltip).
    let testi = solo_testi(&out);
    for assente in [
        "Add documents",
        "Add folder",
        "Refresh",
        "Settings",
        "Choose...",
        "Open folder",
    ] {
        assert!(
            !testi.iter().any(|t| t.contains(assente)),
            "{assente:?} is not painted in icon style: {testi:?}"
        );
    }
    // CONVERTI stays the TEXT door of the window (Q3), and the
    // filter row stays textual.
    assert!(
        testi.iter().any(|t| t.contains("Convert")),
        "CONVERTI keeps its word: {testi:?}"
    );
    assert!(
        testi.iter().any(|t| t.contains("Name filter:")),
        "the filter row stays textual: {testi:?}"
    );
}

#[test]
fn the_settings_popup_carries_the_button_style_row() {
    // The Q1 door: the popup speaks the choice - and it is
    // bilingual, like every caption of the catalog.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    giro(&mut f, &ctx);
    f.apri_impostazioni();
    // The FIRST pass of a new egui Window is a sizing pass: pump it.
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    // The row speaks its label and its selected value (the options
    // speak only inside the open dropdown - the closed combo paints
    // the choice alone; their wording is pinned by the catalog
    // suite, `tests\texts.rs`).
    for atteso in ["Button style:", "Text"] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the popup carries {atteso:?}: {testi:?}"
        );
    }
    f.set_language(gui::lang::Lang::It);
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in ["Stile pulsanti:", "Testo"] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the Italian popup carries {atteso:?}: {testi:?}"
        );
    }
    f.annulla_impostazioni();
}

#[test]
fn the_style_applies_live_and_cancel_reverts() {
    // The T15y law, extended to the third combo: the style applies
    // THE MOMENT the combo changes; Cancel goes back to what the
    // window wore when the popup opened.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    giro(&mut f, &ctx);
    f.apri_impostazioni();
    // A combo change applies NOW - not at OK.
    f.bozza_stile(StilePulsanti::Icone);
    assert_eq!(f.stile(), StilePulsanti::Icone, "the style applies live");
    assert!(f.impostazioni_aperti(), "the popup stays open");
    // The next pass already wears the icons.
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t == icone::SETTINGS),
        "the pass wears the gear: {testi:?}"
    );
    // Cancel reverts to what the window wore at open (text).
    f.annulla_impostazioni();
    assert_eq!(f.stile(), StilePulsanti::Testo, "cancel goes back");
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t == "Settings"),
        "the written door is back: {testi:?}"
    );
}

#[test]
fn ok_saves_the_style_and_the_default_is_text() {
    // OK writes `settings.txt` with the choice; a fresh install (and
    // an unknown value) keeps the text buttons.
    let percorso = percorso_scratch("ok");
    let _ = fs::remove_file(&percorso);
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    f.imposta_percorso_impostazioni(percorso.clone());
    let ctx = Context::default();
    giro(&mut f, &ctx);
    f.apri_impostazioni();
    f.bozza_stile(StilePulsanti::Icone);
    f.conferma_impostazioni();
    let salvate = Settings::load(&percorso);
    assert_eq!(salvate.stile, StilePulsanti::Icone, "OK kept the icons");
    let testo = fs::read_to_string(&percorso).expect("OK wrote the file");
    assert!(
        testo.contains("buttons=icons"),
        "the file speaks the key: {testo}"
    );
    assert_eq!(
        Settings::from_text("buttons=text\n").stile,
        StilePulsanti::Testo
    );
    assert_eq!(
        Settings::from_text("buttons=??\n").stile,
        StilePulsanti::Testo,
        "an unknown value leaves the default"
    );
    assert_eq!(Settings::DEFAULT.stile, StilePulsanti::Testo);
    let _ = fs::remove_file(&percorso);
}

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

//! UX03 RED: the title bar of the redesign (REDESIGN_UI.md §3) - the
//! window drops the system decorations and wears its own chrome: the
//! logo (the About popover door), the layout selector, the step
//! indicator of the wizard (or the drag zone of the Single screen),
//! the language menu, the theme toggle and the window commands. The
//! Settings popup is GONE (§11): its rows live here now, applied the
//! moment they change and persisted on the spot. The first view
//! switch speaks the toast once (§7). Headless pattern of
//! `tests\finestra.rs`.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use batch::ExistingFiles;
use eframe::egui::{Context, Event, FullOutput, PointerButton, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::lang::Lang;
use gui::settings::{Layout, Settings};
use gui::tema::ThemeId;

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

/// A scratch directory of this test only (Sacra 2: isolation).
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("gui-barra-{}-{}-{}", tag, std::process::id(), n));
        fs::create_dir_all(&root).expect("the scratch directory builds");
        Scratch { root }
    }

    fn docx(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, b"placeholder").expect("the seed writes");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn finestra(session: Session, theme: ThemeId) -> (Finestra, Context) {
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    (Finestra::nuova(session, theme), ctx)
}

/// One pass of the window, headless.
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// The visible texts of a pass.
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

/// The visible texts of a pass with their rects.
fn testi(o: &FullOutput) -> Vec<(String, Rect)> {
    fn visita(s: &Shape, v: &mut Vec<(String, Rect)>) {
        match s {
            Shape::Text(t) => {
                let rett = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                v.push((t.galley.text().to_string(), rett));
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

/// The texts painted in the title bar (the top 56 px of the window).
fn testi_della_barra(o: &FullOutput) -> Vec<String> {
    testi(o)
        .into_iter()
        .filter(|(_, r)| r.top() < 56.0)
        .map(|(t, _)| t)
        .collect()
}

/// A drag over the title bar, in TWO passes (egui starts a drag when
/// an already-held pointer moves: the press lands in one pass, the
/// move in the next one - a press and a move in the same batch read
/// as a click). Returns the viewport commands of BOTH passes (the
/// drag can speak in either).
fn comandi_del_trascinamento(f: &mut Finestra, ctx: &Context, da: Pos2, a: Pos2) -> Vec<String> {
    let mut tutti = Vec::new();
    let premere = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: vec![Event::PointerButton {
            pos: da,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }],
        ..Default::default()
    };
    let out = ctx.run(premere, |ctx| f.giro(ctx));
    tutti.append(&mut comandi(&out));
    let muovere = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: vec![Event::PointerMoved(a)],
        ..Default::default()
    };
    let out = ctx.run(muovere, |ctx| f.giro(ctx));
    tutti.append(&mut comandi(&out));
    tutti
}

/// One pass with a click on `pos`.
fn giro_con_click(f: &mut Finestra, ctx: &Context, pos: Pos2) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: vec![
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ],
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// A double click on `pos`, in two passes (egui pairs the clicks
/// across passes; two clicks in one batch read as one).
fn giro_con_doppio_click(f: &mut Finestra, ctx: &Context, pos: Pos2) -> FullOutput {
    let click = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: vec![
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ],
        ..Default::default()
    };
    let _ = ctx.run(click.clone(), |ctx| f.giro(ctx));
    ctx.run(click, |ctx| f.giro(ctx))
}

/// The viewport commands a pass asked for.
fn comandi(o: &FullOutput) -> Vec<String> {
    let mut v = Vec::new();
    for viewport in o.viewport_output.values() {
        for comando in &viewport.commands {
            v.push(format!("{comando:?}"));
        }
    }
    v
}

/// A scratch settings path of this test only.
fn percorso_scratch(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("gui-barra-{tag}-{}.txt", std::process::id()))
}

#[test]
fn the_title_bar_speaks_the_chrome_of_the_window() {
    // §3: logo + name, the layout selector, the step indicator of the
    // wizard, the language button, the theme toggle and the three
    // window commands - all in the top bar, on both themes.
    for theme in ThemeId::ALL {
        let (mut f, ctx) = finestra(Session::new(options()), theme);
        let _ = giro(&mut f, &ctx);
        let out = giro(&mut f, &ctx);
        let barra = testi_della_barra(&out);
        for atteso in ["MantoFlashPdf", "Step by step", "Single screen", "EN"] {
            assert!(
                barra.iter().any(|t| t.contains(atteso)),
                "{theme:?}: the bar carries {atteso:?}: {barra:?}"
            );
        }
        // The theme toggle and the window commands are STROKE ICONS
        // now (the mockup-fidelity skill §4.11: no emoji glyphs) -
        // they speak as painted lines, not text. The oracle: the
        // stroke shapes of the bar exist (the moon/sun arcs, the
        // minimize dash, the close cross) in the right band - the
        // icons speak `Shape::Path` in this egui (`Shape::line` is a
        // Path, the two-point `line_segment` a LineSegment).
        let linee_barra = out
            .shapes
            .iter()
            .filter(|c| c.clip_rect.top() < 56.0)
            .filter(|c| {
                matches!(
                    &c.shape,
                    Shape::Path { .. } | Shape::LineSegment { .. } | Shape::Vec(_)
                )
            })
            .count();
        assert!(
            linee_barra >= 4,
            "{theme:?}: the stroke icons of the bar are painted ({linee_barra} shapes)"
        );
        // And the glyphs they replaced are gone from the text.
        for glifo_vieciù in ["🌙", "☀", "–", "□", "×"] {
            assert!(
                !barra.iter().any(|t| t.contains(glifo_vieciù)),
                "{theme:?}: the emoji glyph {glifo_vieciù:?} left the bar: {barra:?}"
            );
        }
    }
}

#[test]
fn the_step_indicator_of_the_wizard_lives_in_the_bar() {
    // §3: in the wizard the center of the bar carries the step
    // indicator (1 Documents - 2 Convert - 3 Summary); the Single
    // screen has no indicator - the center is drag space. The labels
    // speak EXACT equality: the product name itself carries
    // "Convert". The bar is probed at the MOCKUP width (1280): on a
    // narrow window the indicator adapts to bare circles (the
    // adaptive law below).
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    let largo = |f: &mut Finestra, ctx: &Context| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
            ..Default::default()
        };
        ctx.run(raw, |ctx| f.giro(ctx))
    };
    let _ = largo(&mut f, &ctx);
    let out = largo(&mut f, &ctx);
    let barra = testi_della_barra(&out);
    for passo in ["1", "Documents", "2", "Convert", "3", "Summary"] {
        assert!(
            barra.iter().any(|t| t == passo),
            "the wizard bar carries {passo:?}: {barra:?}"
        );
    }
    // The Single screen drops the indicator.
    f.scegli_layout(Layout::SingleScreen);
    let _ = largo(&mut f, &ctx);
    let out = largo(&mut f, &ctx);
    let barra = testi_della_barra(&out);
    for passo in ["1", "Documents", "2", "Convert", "3", "Summary"] {
        assert!(
            !barra.iter().any(|t| t == passo),
            "the single-screen bar carries no {passo:?}: {barra:?}"
        );
    }
    // The adaptive law: on a NARROW window the words leave and the
    // circles stay - the indicator never overflows into the cluster.
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let barra = testi_della_barra(&out);
    for numero in ["1", "2", "3"] {
        assert!(
            barra.iter().any(|t| t == numero),
            "the narrow bar keeps the circle {numero:?}: {barra:?}"
        );
    }
    assert!(
        !barra.iter().any(|t| t == "Documents"),
        "the narrow bar drops the words: {barra:?}"
    );
}

#[test]
fn the_settings_door_is_gone_the_preferences_live_in_the_bar() {
    // §11: no Settings window, no settings door - the language and
    // the theme speak from the bar, applied the moment they change.
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        !testi.iter().any(|t| t == "Settings"),
        "no settings door speaks: {testi:?}"
    );
}

#[test]
fn the_theme_toggle_swaps_and_persists() {
    // §3/§9.2: the sun/moon button swaps the theme instantly and the
    // choice is remembered (a theme picked from the bar is a CHOSEN
    // theme - Some).
    let percorso = percorso_scratch("tema");
    let _ = fs::remove_file(&percorso);
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    f.imposta_percorso_impostazioni(percorso.clone());
    let _ = giro(&mut f, &ctx);
    f.commuta_tema();
    giro(&mut f, &ctx);
    assert_eq!(f.tema(), ThemeId::Light, "the toggle swapped to light");
    let salvate = Settings::load(&percorso);
    assert_eq!(salvate.theme, Some(ThemeId::Light), "the choice persisted");
    // The painted visuals follow.
    assert!(!ctx.style().visuals.dark_mode, "the pass wears light");
    // And back.
    f.commuta_tema();
    giro(&mut f, &ctx);
    assert_eq!(f.tema(), ThemeId::Dark);
    assert_eq!(
        Settings::load(&percorso).theme,
        Some(ThemeId::Dark),
        "the second choice persisted"
    );
    let _ = fs::remove_file(&percorso);
}

#[test]
fn the_language_choice_applies_and_persists() {
    // §9.1: the language menu applies immediately, no restart, and
    // the choice is remembered.
    let percorso = percorso_scratch("lingua");
    let _ = fs::remove_file(&percorso);
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    f.imposta_percorso_impostazioni(percorso.clone());
    let _ = giro(&mut f, &ctx);
    f.scegli_lingua(Lang::It);
    giro(&mut f, &ctx);
    assert!(
        f.session().status_text().contains("Pronto"),
        "the language applied: {}",
        f.session().status_text()
    );
    assert_eq!(Settings::load(&percorso).lang, Lang::It);
    let _ = fs::remove_file(&percorso);
}

#[test]
fn the_layout_choice_persists() {
    // §1: the layout is remembered; the first run speaks the wizard.
    let percorso = percorso_scratch("layout");
    let _ = fs::remove_file(&percorso);
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    f.imposta_percorso_impostazioni(percorso.clone());
    let _ = giro(&mut f, &ctx);
    f.scegli_layout(Layout::SingleScreen);
    giro(&mut f, &ctx);
    assert_eq!(Settings::load(&percorso).layout, Layout::SingleScreen);
    let _ = fs::remove_file(&percorso);
}

#[test]
fn the_about_popover_speaks_from_the_logo() {
    // §9.3: the logo door opens the About popover - the version, the
    // description, the license, the source link and the third-party
    // licenses row. It closes with a click outside or Esc.
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    let _ = giro(&mut f, &ctx);
    f.apri_about();
    // The sizing pass of the popup, then the painted one.
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "MantoFlashPdf",
        "Version",
        "AGPL-3.0",
        "GitHub",
        "Third-party licenses",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the About popover carries {atteso:?}: {testi:?}"
        );
    }
    // Esc closes it.
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: vec![Event::Key {
            key: eframe::egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
        ..Default::default()
    };
    let _ = ctx.run(raw, |ctx| f.giro(ctx));
    let out = giro(&mut f, &ctx);
    assert!(
        !solo_testi(&out).iter().any(|t| t.contains("AGPL-3.0")),
        "Esc closed the About popover"
    );
}

#[test]
fn the_about_popover_closes_on_a_click_outside() {
    // The bug the user caught on the real window (28 nov 2026,
    // "non c'è modo di chiuderlo"): an interactive Area's layer spans
    // the WHOLE screen, so wants_pointer_input() was always true and
    // the click-outside never fired. The close now reads the REAL
    // rect of the popover: a click anywhere else - even over a live
    // widget like the theme toggle - closes it.
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    let _ = giro(&mut f, &ctx);
    f.apri_about();
    let _ = giro(&mut f, &ctx);
    let _ = giro(&mut f, &ctx);
    // A click over the theme toggle zone, far from the popover - a
    // live widget under the pointer (the exact shape of the bug).
    let posizione = Pos2::new(910.0, 24.0);
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: vec![
            Event::PointerMoved(posizione),
            Event::PointerButton {
                pos: posizione,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Default::default(),
            },
            Event::PointerButton {
                pos: posizione,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Default::default(),
            },
        ],
        ..Default::default()
    };
    let _ = ctx.run(raw, |ctx| f.giro(ctx));
    // The click pass closes the popover but painted it first - the
    // proof lives on the NEXT pass (the Esc precedent).
    let out = giro(&mut f, &ctx);
    assert!(
        !solo_testi(&out).iter().any(|t| t.contains("AGPL-3.0")),
        "a click outside the popover closes it: {:?}",
        solo_testi(&out)
    );
}

#[test]
fn the_first_view_switch_speaks_the_toast_once() {
    // §7: the FIRST time the user switches view a toast speaks at the
    // bottom center and dismisses itself; from then on it never comes
    // back (the flag persists). The toast lives five seconds - the
    // test dismisses it through its own door instead of waiting.
    let percorso = percorso_scratch("toast");
    let _ = fs::remove_file(&percorso);
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    f.imposta_percorso_impostazioni(percorso.clone());
    let _ = giro(&mut f, &ctx);
    f.scegli_layout(Layout::SingleScreen);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    assert!(
        solo_testi(&out)
            .iter()
            .any(|t| t.contains("Same documents, different view")),
        "the first switch speaks the toast: {:?}",
        solo_testi(&out)
    );
    assert!(
        Settings::load(&percorso).seen_view_switch_toast,
        "the seen flag persisted"
    );
    // Dismissed, a second switch never speaks it again.
    f.chiudi_toast();
    let _ = giro(&mut f, &ctx);
    f.scegli_layout(Layout::StepByStep);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    assert!(
        !solo_testi(&out)
            .iter()
            .any(|t| t.contains("Same documents, different view")),
        "the toast never comes back"
    );
    let _ = fs::remove_file(&percorso);
}

#[test]
fn dragging_the_empty_zone_of_the_bar_moves_the_window() {
    // The reviser's law (28 nov 2026): the window behaves like a
    // normal Windows one - dragging the free zone of the title bar
    // starts a window drag. The Single screen speaks the purest drag
    // zone (the wizard carries the step indicator in the center, its
    // buttons own their clicks).
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    let _ = giro(&mut f, &ctx);
    f.scegli_layout(Layout::SingleScreen);
    let _ = giro(&mut f, &ctx);
    let zona = Pos2::new(500.0, 24.0);
    let comandi = comandi_del_trascinamento(&mut f, &ctx, zona, zona + egui_shim_vec2(40.0, 0.0));
    assert!(
        comandi.iter().any(|c| c.contains("StartDrag")),
        "the drag of the bar moves the window: {comandi:?}"
    );
}

#[test]
fn the_double_click_on_the_bar_toggles_maximized() {
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    let _ = giro(&mut f, &ctx);
    f.scegli_layout(Layout::SingleScreen);
    let _ = giro(&mut f, &ctx);
    let zona = Pos2::new(500.0, 24.0);
    let out = giro_con_doppio_click(&mut f, &ctx, zona);
    assert!(
        comandi(&out).iter().any(|c| c.contains("Maximized")),
        "the double click maximizes: {:?}",
        comandi(&out)
    );
}

/// The rect of a painted text (exact match) - to click where a word
/// really is.
fn rettangolo_del_testo(o: &FullOutput, cercato: &str) -> Option<Rect> {
    fn visita(s: &Shape, cercato: &str, trovato: &mut Option<Rect>) {
        match s {
            Shape::Text(t) => {
                if t.galley.text() == cercato && trovato.is_none() {
                    *trovato = Some(Rect::from_min_size(t.pos, t.galley.size()));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, cercato, trovato)),
            _ => {}
        }
    }
    let mut r = None;
    for c in &o.shapes {
        visita(&c.shape, cercato, &mut r);
    }
    r
}

#[test]
fn the_language_menu_opens_and_picks() {
    // §9.1 and the user's report (29 nov 2026, "la combo della lingua
    // è bloccata"): the EN door opens its popup, the voices paint,
    // and a pick applies the language.
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let en = rettangolo_del_testo(&out, "EN").expect("the code speaks on the bar");
    // The click on the door opens the popup.
    let _ = giro_con_click(&mut f, &ctx, en.center());
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for voce in ["English", "Italiano"] {
        assert!(
            testi.iter().any(|t| t == voce),
            "the popup carries {voce:?}: {testi:?}"
        );
    }
    // Pick Italiano: the row of the voice, then the applied language.
    let it = rettangolo_del_testo(&out, "Italiano").expect("the voice paints");
    let _ = giro_con_click(&mut f, &ctx, it.center());
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t == "IT"),
        "the code turns IT after the pick: {testi:?}"
    );
    assert!(
        f.session().status_text().contains("Pronto"),
        "the language applied: {}",
        f.session().status_text()
    );
}

#[test]
fn the_window_commands_speak() {
    // The three hit areas of the bar ask the viewport for their
    // commands: close, minimize, maximize. The commands are STROKE
    // ICONS now (no text glyphs to find) - the hit areas speak the
    // mockup geometry: 46×48 each, right-to-left from the bar's
    // margin (14 px).
    let (mut f, ctx) = finestra(Session::new(options()), ThemeId::Dark);
    let _ = giro(&mut f, &ctx);
    let _ = giro(&mut f, &ctx);
    // Close: the rightmost 46 px.
    let out = giro_con_click(&mut f, &ctx, Pos2::new(963.0, 24.0));
    assert!(
        comandi(&out).iter().any(|c| c.contains("Close")),
        "the close button asks Close: {:?}",
        comandi(&out)
    );
    // Minimize: third from the right.
    let out = giro_con_click(&mut f, &ctx, Pos2::new(871.0, 24.0));
    assert!(
        comandi(&out).iter().any(|c| c.contains("Minimized(true)")),
        "the minimize button asks Minimized: {:?}",
        comandi(&out)
    );
    // Maximize: the middle one.
    let out = giro_con_click(&mut f, &ctx, Pos2::new(917.0, 24.0));
    assert!(
        comandi(&out).iter().any(|c| c.contains("Maximized")),
        "the maximize button asks Maximized: {:?}",
        comandi(&out)
    );
}

#[test]
fn the_drop_zone_of_the_welcome_step_survives_the_bar() {
    // The wizard step 1 (§5.1) is not painted yet (phase 5) - but the
    // DOCUMENTS still feed the session with the bar on top (the
    // drag&drop door keeps working under the new chrome).
    let d = Scratch::new("drop");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&alpha))
        .expect("the add plans");
    let (mut f, ctx) = finestra(session, ThemeId::Dark);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    assert!(
        solo_testi(&out).iter().any(|t| t.contains("alpha.docx")),
        "the list still paints under the new bar"
    );
}

/// A tiny shim so the drag test speaks plain egui vectors.
fn egui_shim_vec2(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

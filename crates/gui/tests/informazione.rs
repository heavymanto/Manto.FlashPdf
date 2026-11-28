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

//! T15-icone-ter RED (reviser on the real window, 20 nov 2026):
//! «io in release vedo ancora il tasto CONVERTI testuale e non icona»
//! (chosen: glyph AND word in the same door) and, on the settings
//! popup, «fai un icona in alto a dx la tipica I e metti il testo
//! come tool tip - in mezzo alla schermata è orribile, distribuisci
//! meglio il testo e le combo che sono allineate bene, ma ammassate
//! in mezza finestra».
//!
//! The laws under test (visible behavior of the painted pass):
//!
//! * in icon style the CONVERTI door wears its glyph BESIDE its
//!   word: one galley, the glyph in the icon family, both sections
//!   at the door body (20) - the Q3 «CONVERTI resta testo» grows
//!   into «glyph + word» (reviser, 20 nov).
//! * the settings tip leaves the popup BODY: the sentence is not
//!   painted in the middle of the window anymore, an info glyph
//!   takes its place in the TOP RIGHT corner of the popup.
//! * hovering the info glyph speaks the tip (the T15v tooltip
//!   mechanism carries the sentence).
//! * the label/combo rows DISTRIBUTE across the popup width: the
//!   combos reach the right margin of the frame (they were crammed
//!   on the left half, «ammassate in mezza finestra»), and they
//!   still start at the same x (the T15-icone-bis law).
//!
//! RED: all four are runtime failures - the door wears the word
//! alone, the tip still speaks in the body, no info glyph exists,
//! and the combos end right after their own value.

use batch::ExistingFiles;
use eframe::egui::{Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::tema::ThemeId;

/// The glyph of the CONVERTI door (the lightning bolt, `icone.rs`).
const FULMINE: &str = "\u{26A1}";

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

/// One pass with the pointer hovering `pos` (the `tests\hover.rs`
/// pattern: egui ingests the move before the pass runs). `time` is
/// the input clock: the tooltip waits `tooltip_delay` (0.5 s) of
/// STILL pointer, so the test advances the clock past it.
fn giro_con_puntatore(f: &mut Finestra, ctx: &Context, pos: Pos2, tempo: f64) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: vec![eframe::egui::Event::PointerMoved(pos)],
        time: Some(tempo),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// One pass with no events at all: the pointer keeps its position
/// and the input clock jumps to `tempo` (the tooltip opens once the
/// still pointer has outlasted the delay).
fn giro_a_tempo(f: &mut Finestra, ctx: &Context, tempo: f64) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        time: Some(tempo),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// The visible texts of a pass with their screen rects (ink bounds).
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

/// The text shapes of a pass (for the section inspection of the door).
fn forme_testo(o: &FullOutput) -> Vec<&eframe::egui::epaint::TextShape> {
    fn visita<'a>(s: &'a Shape, v: &mut Vec<&'a eframe::egui::epaint::TextShape>) {
        match s {
            Shape::Text(t) => v.push(t),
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

/// The sharp rect shapes of a pass (frames, buttons, combo boxes -
/// a blurred one is a shadow).
fn rettangoli(o: &FullOutput) -> Vec<(Rect, f32)> {
    fn visita(s: &Shape, v: &mut Vec<(Rect, f32)>) {
        match s {
            Shape::Rect(r) => v.push((r.rect, r.blur_width)),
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

/// A pass with the settings popup open and painted (the sizing pass
/// of the new window is pumped away).
fn popup_pass(f: &mut Finestra, ctx: &Context) -> FullOutput {
    giro(f, ctx);
    f.apri_impostazioni();
    let _ = giro(f, ctx);
    giro(f, ctx)
}

/// The popup frame: the painted SHARP rect that contains the
/// settings rows and is narrower than half the screen (the
/// `tests\ordine.rs` oracle).
fn cornice_popup(o: &FullOutput) -> Rect {
    let testi = testi(o);
    let (_, ancora) = testi
        .iter()
        .find(|(t, _)| t == "Language:")
        .expect("the pass paints the Language row");
    rettangoli(o)
        .into_iter()
        .find(|(r, blur)| *blur == 0.0 && r.contains(ancora.center()) && r.width() < 500.0)
        .map(|(r, _)| r)
        .expect("the popup window frame is painted")
}

#[test]
fn the_convert_door_wears_its_glyph_beside_the_word() {
    // UX01: the button style setting is gone - the door of the window
    // ALWAYS wears its bolt beside its word (the T15-icone-ter choice
    // becomes the design, REDESIGN_UI.md keeps the bolt on the
    // Convert action): one galley, the bolt in the icon family, both
    // sections at the door body (20).
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    // The icon family must be installed BEFORE the measured pass
    // (`set_fonts` applies from the NEXT pass) and the bottom panels
    // need a sizing pass on a fresh context.
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let porta = forme_testo(&out)
        .into_iter()
        .find(|t| t.galley.text().contains("Convert"))
        .expect("the icon-style pass paints the Convert door");
    let testo = porta.galley.text();
    assert!(
        testo.contains(FULMINE),
        "the door wears its bolt next to the word: {testo:?}"
    );
    // The bolt section speaks in the icon family at the door body.
    let mut glifo_trovato = false;
    for sezione in &porta.galley.job.sections {
        if sezione.format.font_id.family
            == eframe::egui::FontFamily::Name(gui::icone::FAMIGLIA.into())
        {
            assert_eq!(
                sezione.format.font_id.size, 20.0,
                "the bolt of the door wears the door body (20)"
            );
            glifo_trovato = true;
        }
    }
    assert!(
        glifo_trovato,
        "one section of the door speaks in the icon family: {testo:?}"
    );
}

#[test]
fn the_tip_leaves_the_body_the_info_button_takes_it() {
    // «in mezzo alla schermata è orribile»: the sentence is not
    // painted in the body anymore; a small info glyph takes the TOP
    // RIGHT corner of the popup.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let out = popup_pass(&mut f, &ctx);
    let testi = testi(&out);
    assert!(
        !testi
            .iter()
            .any(|(t, _)| t.starts_with("Language and theme")),
        "the tip does not speak in the middle of the popup: {testi:?}"
    );
    let cornice = cornice_popup(&out);
    // The info glyph: the painted text that is exactly "i", inside
    // the frame, in its right half and in its top quarter.
    let info = testi
        .iter()
        .find(|(t, r)| {
            t.as_str() == "i" && cornice.contains_rect(*r) && r.center().x > cornice.center().x
        })
        .expect("the info glyph speaks in the top right of the popup");
    assert!(
        info.1.center().y < cornice.top() + cornice.height() * 0.4,
        "the info glyph sits high: {info:?} in {cornice:?}"
    );
    f.annulla_impostazioni();
}

#[test]
fn the_info_button_speaks_the_tip_on_hover() {
    // «metti il testo come tool tip»: hovering the info glyph speaks
    // the sentence (the T15v mechanism carries it).
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let out = popup_pass(&mut f, &ctx);
    let testi_corpo = testi(&out);
    let (_, rett_info) = testi_corpo
        .iter()
        .find(|(t, _)| t.as_str() == "i")
        .expect("the info glyph is drawn");
    // The pointer lands on the glyph, then stays still while the
    // input clock outlasts the 0.5 s tooltip delay - and the tooltip
    // paints in the pass AFTER the one that outlasts it (egui opens
    // the tooltip popup one pass later; found with the scratch
    // probe, `TMP\t15-icone-ter\`).
    let _ = giro_con_puntatore(&mut f, &ctx, rett_info.center(), 10.0);
    let _ = giro_a_tempo(&mut f, &ctx, 10.6);
    let out = giro_a_tempo(&mut f, &ctx, 11.2);
    let testi_hover = testi(&out);
    assert!(
        testi_hover
            .iter()
            .any(|(t, _)| t.starts_with("Language and theme")),
        "the hovered info glyph speaks the tip: {testi_hover:?}"
    );
    f.annulla_impostazioni();
}

#[test]
fn the_combos_distribute_to_the_right_margin() {
    // «ammassate in mezza finestra»: the two combos REACH the right
    // margin of the popup frame (they end right after their own
    // value today) and still start at the same x (T15-icone-bis).
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let out = popup_pass(&mut f, &ctx);
    let testi = testi(&out);
    let cornice = cornice_popup(&out);
    let mut sinistre = Vec::new();
    for valore in ["English", "Dark"] {
        let (_, retto) = testi
            .iter()
            .find(|(t, _)| t == valore)
            .unwrap_or_else(|| panic!("the pass paints {valore:?}"));
        sinistre.push(retto.left());
        // The combo box of the value: the SMALLEST sharp rect that
        // contains the text (the frame contains it too, but bigger).
        let (combo, _) = rettangoli(&out)
            .into_iter()
            .filter(|(r, blur)| *blur == 0.0 && r.contains_rect(*retto))
            .min_by_key(|(r, _)| (r.width() * r.height()) as i32)
            .unwrap_or_else(|| panic!("the combo of {valore:?} is painted"));
        assert!(
            cornice.right() - combo.right() <= 20.0,
            "the combo of {valore:?} reaches the right margin: combo {combo:?}, frame {cornice:?}"
        );
    }
    let min = sinistre.iter().cloned().fold(f32::INFINITY, f32::min);
    let max = sinistre.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        max - min <= 1.5,
        "the combos still start at the same x: {sinistre:?}"
    );
    f.annulla_impostazioni();
}

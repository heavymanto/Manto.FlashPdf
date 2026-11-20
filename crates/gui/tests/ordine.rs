// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! T15-icone-bis RED (reviser on the real window, 20 nov 2026: «le
//! icone cambiano tutto, bellissime! … l'unica: un po' più grande il
//! tasto CONVERTI. In impostazioni le combo non sono allineate e è
//! tutto appiccicato. Metti OK/Annulla allineati al centro. Insomma
//! ordine»).
//!
//! The laws under test (visible geometry of the painted pass):
//!
//! * the CONVERTI door grows: body 20 (it was 18) and a floor of
//!   130x36 - it stays THE door of the window next to 18 px icons.
//! * the three settings combos start at the SAME x: the rows are a
//!   grid, the value column is a column (not "wherever the label
//!   happens to end").
//! * the rows breathe: the vertical stride between two consecutive
//!   setting rows is at least 26 px (the reviser's "appiccicato").
//! * the OK/Cancel group is centered in the popup: its center sits
//!   on the center of the popup content (it was left-aligned).
//!
//! RED: all four are runtime failures - the current popup lays the
//! rows as free `horizontal`s (each combo starts after its own
//! label) and the buttons row starts at the left edge; CONVERTI
//! still wears 18.

use batch::ExistingFiles;
use eframe::egui::{Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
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

/// The visible texts of a pass with their screen rects and the font
/// size of their first section (the `tests\layout.rs` helper).
fn testi(o: &FullOutput) -> Vec<(String, Rect, f32)> {
    fn visita(s: &Shape, clip: Rect, v: &mut Vec<(String, Rect, f32)>) {
        match s {
            Shape::Text(t) => {
                let rett = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                let inter = rett.intersect(clip);
                let corpo = t
                    .galley
                    .job
                    .sections
                    .first()
                    .map(|s| s.format.font_id.size)
                    .unwrap_or(0.0);
                if inter.width() > 1.0 && inter.height() > 1.0 {
                    v.push((t.galley.text().to_string(), rett, corpo));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, clip, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, c.clip_rect, &mut v);
    }
    v
}

/// The first rect of the exact text, when the pass painted it.
fn retto_di(testi: &[(String, Rect, f32)], testo: &str) -> Rect {
    let (_t, r, _) = testi
        .iter()
        .find(|(t, _, _)| t == testo)
        .unwrap_or_else(|| panic!("the pass paints {testo:?}"));
    *r
}

/// A pass with the settings popup open and painted (the sizing pass
/// of the new window is pumped away).
fn popup_dipinto(f: &mut Finestra, ctx: &Context) -> Vec<(String, Rect, f32)> {
    giro(f, ctx);
    f.apri_impostazioni();
    let _ = giro(f, ctx);
    let out = giro(f, ctx);
    testi(&out)
}

#[test]
fn the_convert_door_grew() {
    // «un po' più grande il tasto CONVERTI»: the body grows from 18
    // to 20 - bigger than the 18 px icons, still readable - and the
    // floor grows with it.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    // The bottom panels need a sizing pass on a fresh context.
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = testi(&out);
    let (_, _, corpo) = testi
        .iter()
        .find(|(t, _, _)| t == "Convert")
        .expect("the pass paints the Convert door");
    assert_eq!(*corpo, 20.0, "CONVERTI wears body 20 (was 18)");
}

#[test]
fn the_settings_combos_are_aligned() {
    // The selected values of the three combos speak from the SAME
    // left edge: the rows are a grid, the value column is a column.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    let testi = popup_dipinto(&mut f, &ctx);
    let lingua = retto_di(&testi, "English");
    let tema = retto_di(&testi, "Dark");
    let stile = retto_di(&testi, "Text");
    let min = lingua.left().min(tema.left()).min(stile.left());
    let max = lingua.left().max(tema.left()).max(stile.left());
    assert!(
        max - min <= 0.5,
        "the three combos start at the same x: English={lingua:?} Dark={tema:?} Text={stile:?}"
    );
    f.annulla_impostazioni();
}

#[test]
fn the_settings_rows_breathe() {
    // «tutto appiccicato»: two consecutive setting rows stand at
    // least 26 px apart (label center to label center) - a combo
    // (~18) plus air.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    let testi = popup_dipinto(&mut f, &ctx);
    let lingua = retto_di(&testi, "Language:").center();
    let tema = retto_di(&testi, "Theme:").center();
    let stile = retto_di(&testi, "Button style:").center();
    assert!(
        tema.y - lingua.y >= 26.0,
        "the language row breathes: {} px",
        tema.y - lingua.y
    );
    assert!(
        stile.y - tema.y >= 26.0,
        "the theme row breathes: {} px",
        stile.y - tema.y
    );
    f.annulla_impostazioni();
}

#[test]
fn the_ok_cancel_row_is_centered() {
    // «metti OK/Annulla allineati al centro»: the center of the
    // OK..Cancel group sits on the center of the popup content (the
    // content bbox is spoken by the popup's own texts - labels,
    // values, tip, buttons - none of which the main window paints).
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    let testi = popup_dipinto(&mut f, &ctx);
    let mut bbox = retto_di(&testi, "Language:");
    for chiave in [
        "Theme:",
        "Button style:",
        "English",
        "Dark",
        "Text",
        "OK",
        "Cancel",
    ] {
        bbox = bbox.union(retto_di(&testi, chiave));
    }
    // The tip line is the widest row of the popup: it carries the
    // true left and right edges of the content.
    let (tip, rett, _) = testi
        .iter()
        .find(|(t, _, _)| t.starts_with("Language, theme and button style"))
        .expect("the pass paints the settings tip");
    assert!(tip.contains("OK saves"), "the tip line: {tip:?}");
    bbox = bbox.union(*rett);

    let ok = retto_di(&testi, "OK");
    let annulla = retto_di(&testi, "Cancel");
    let gruppo = ok.union(annulla);
    let scarto = (gruppo.center().x - bbox.center().x).abs();
    assert!(
        scarto <= 1.5,
        "the OK/Cancel group is centered (scarto {scarto} px; group {gruppo:?}, content {bbox:?})"
    );
    f.annulla_impostazioni();
}

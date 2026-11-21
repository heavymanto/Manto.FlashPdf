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
fn popup_pass(f: &mut Finestra, ctx: &Context) -> FullOutput {
    giro(f, ctx);
    f.apri_impostazioni();
    let _ = giro(f, ctx);
    giro(f, ctx)
}

/// The popup texts of a pass, ink bounds and font size.
fn popup_dipinto(f: &mut Finestra, ctx: &Context) -> Vec<(String, Rect, f32)> {
    testi(&popup_pass(f, ctx))
}

/// The LAYOUT rects of the painted texts (origin + advance, not the
/// ink bounds): the geometry egui actually aligned. The ink bounds
/// bite off the trailing advance of a line (and the side bearings),
/// which biased the centering oracle by ~8 px.
fn rettangoli_layout(o: &FullOutput) -> Vec<(String, Rect)> {
    fn visita(s: &Shape, v: &mut Vec<(String, Rect)>) {
        match s {
            Shape::Text(t) => {
                let orig = t.pos;
                v.push((
                    t.galley.text().to_string(),
                    Rect::from_min_size(orig, t.galley.size()),
                ));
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

/// The rect shapes painted by a pass, with fill color and blur: a
/// blurred rect is a shadow (painted offset around the frame), a
/// sharp one is a frame, a button or a combo box.
fn rettangoli(o: &FullOutput) -> Vec<(Rect, eframe::epaint::Color32, f32)> {
    fn visita(s: &Shape, v: &mut Vec<(Rect, eframe::epaint::Color32, f32)>) {
        match s {
            Shape::Rect(r) => v.push((r.rect, r.fill, r.blur_width)),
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
    // The rect is the INK bounds: the left side bearing of the first
    // glyph ('E', 'D', 'T') jitters the ink-left by ~1 px even when
    // the layout origin is the same - the tolerance eats that, not a
    // real misalignment (which was 14-28 px before the grid).
    let min = lingua.left().min(tema.left()).min(stile.left());
    let max = lingua.left().max(tema.left()).max(stile.left());
    assert!(
        max - min <= 1.5,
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
    // OK..Cancel group sits on the center of the POPUP WINDOW - the
    // honest visual law. The reference is the painted window frame
    // FILL (the sharp rect that contains the settings rows and is
    // not the full-screen central panel; the blurred rect around it
    // is the shadow). Two oracle traps found while going GREEN, both
    // in the report: the ink bounds of a text bite off its trailing
    // advance, and the window used to open at its default width
    // (340) while the frame shrink-wrapped to the widest row - a
    // centered row then landed 2.6 px off the painted frame, which
    // is why the window now pins its min width (finestra.rs).
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    let out = popup_pass(&mut f, &ctx);
    let layout = rettangoli_layout(&out);
    let retto = |testo: &str| -> Rect {
        let (_, r) = layout
            .iter()
            .find(|(t, _)| t == testo)
            .unwrap_or_else(|| panic!("the pass paints {testo:?}"));
        *r
    };
    // The popup is painted: the tip used to speak here (T15-icone-bis
    // oracle) but it left the body for the info tooltip
    // (T15-icone-ter) - the Language row marks the painted popup now.
    assert!(
        layout.iter().any(|(t, _)| t == "Language:"),
        "the pass paints the settings rows"
    );

    // The frame: the painted SHARP rect (the blurred one is the
    // shadow, painted offset around it) that contains the settings
    // rows and is narrower than half the screen - the central panel
    // that also contains them spans the whole 1000 px screen.
    let ancora = retto("Language:").center();
    let cornice = rettangoli(&out)
        .into_iter()
        .find(|(r, _, blur)| *blur == 0.0 && r.contains(ancora) && r.width() < 500.0)
        .map(|(r, _, _)| r)
        .expect("the popup window frame is painted");

    // The button text is centered inside its own button frame, so
    // the union of the two text layout rects has the same center as
    // the union of the buttons themselves.
    let gruppo = retto("OK").union(retto("Cancel"));
    let scarto = (gruppo.center().x - cornice.center().x).abs();
    assert!(
        scarto <= 1.0,
        "the OK/Cancel group is centered on the popup frame (scarto {scarto} px; group {gruppo:?}, frame {cornice:?})"
    );
    f.annulla_impostazioni();
}

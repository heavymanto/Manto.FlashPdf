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

//! T15v RED: the hovered labels of the frame-less widgets (the reviser's
//! report on the real window, Chiaro theme: passing the mouse over the
//! radio button makes its label disappear).
//!
//! The law under test (visible behavior of the painted pass):
//!
//! * a widget that paints NO background of its own - egui's RadioButton
//!   and Checkbox allocate a transparent `Frame::default()` - must keep
//!   its label in the SCREEN text color while hovered. The MantoPad
//!   `colora()` reverses the hovered widget state to the risalto pair
//!   (bg fill + fg), which is correct for filled widgets (buttons paint
//!   their own risalto background) but paints the label of a frame-less
//!   widget in `risalto_fg` straight over the panel: WHITE on the
//!   Chiaro - the label vanishes.
//!
//! RED: the hovered label is currently painted in the risalto fg.

use batch::ExistingFiles;
use eframe::egui::epaint::TextShape;
use eframe::egui::{Color32, Context, Event, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::tema::{ThemeId, Tinta, Token};

/// The session the shell would build (the T15 shell's own options).
fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

fn finestra(session: Session, theme: ThemeId) -> (Finestra, Context) {
    {
        let ctx = Context::default();
        ctx.set_fonts(gui::fonti::definizioni());
        (Finestra::nuova(session, theme), ctx)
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

/// One pass with the pointer hovering `pos`: egui ingests the move
/// before the pass runs, so the widgets under the pointer are hovered
/// in the very pass that paints them.
fn giro_con_puntatore(f: &mut Finestra, ctx: &Context, pos: Pos2) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: vec![Event::PointerMoved(pos)],
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// The first text shape of the pass whose galley contains `needle`.
fn forma_testo<'a>(o: &'a FullOutput, needle: &str) -> Option<&'a TextShape> {
    fn visita<'a>(s: &'a Shape, needle: &str, v: &mut Vec<&'a TextShape>) {
        match s {
            Shape::Text(t) => {
                if t.galley.text().contains(needle) {
                    v.push(t);
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, needle, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, needle, &mut v);
    }
    v.into_iter().next()
}

/// The screen rect a text shape occupies (`tests\lista.rs` pattern).
fn rettangolo(t: &TextShape) -> Rect {
    t.galley.mesh_bounds.translate(t.pos.to_vec2())
}

/// The effective colors of a text shape (`tests\finestra.rs` pattern:
/// a PLACEHOLDER section color is replaced by the fallback at
/// tessellation time).
fn colori_effettivi(t: &TextShape) -> Vec<Color32> {
    t.galley
        .job
        .sections
        .iter()
        .map(|s| {
            if s.format.color == Color32::PLACEHOLDER {
                t.fallback_color
            } else {
                s.format.color
            }
        })
        .collect()
}

/// The law: `needle` (the label of a frame-less widget) keeps the
/// color the mockup paints while the pointer hovers it (the label
/// must not fall to a washed-out hover tint). UX05: the frame-less
/// labels of the wizard are the checkboxes of the drop zone (first
/// step - MUTED in the mockup, #4F5766) and of the Output panel
/// (review - the text color at 500/13). The session is built fresh
/// per theme (the seeds live on disk).
fn la_scritta_resta_leggibile(
    needle: &str,
    atteso: fn(&Token) -> Color32,
    costruisci: impl Fn() -> Session,
) {
    for theme in ThemeId::ALL {
        let (mut f, ctx) = finestra(costruisci(), theme);
        giro(&mut f, &ctx);
        let out = giro(&mut f, &ctx);
        let forma = forma_testo(&out, needle).expect("the label is drawn");
        let centro = rettangolo(forma).center();
        let out = giro_con_puntatore(&mut f, &ctx, centro);
        let forma = forma_testo(&out, needle).expect("the hovered label is still drawn");
        let tav = Token::di(theme, Tinta::Cool);
        for colore in colori_effettivi(forma) {
            assert_eq!(
                colore,
                atteso(&tav),
                "{theme:?}: the hovered label of {needle:?} keeps its mockup color",
            );
        }
    }
}

#[test]
fn the_hovered_checkbox_of_the_drop_zone_keeps_its_label_readable() {
    la_scritta_resta_leggibile(
        "Include subfolders when adding a folder",
        |t| t.muted,
        || Session::new(options()),
    );
}

#[test]
fn the_hovered_checkbox_of_the_output_panel_keeps_its_label_readable() {
    let dir = std::env::temp_dir().join(format!("gui-hover-{}-alpha", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the scratch builds");
    let seed = dir.join("alpha.docx");
    std::fs::write(&seed, b"placeholder").expect("the seed writes");
    la_scritta_resta_leggibile(
        "Overwrite existing PDFs",
        |t| t.text,
        || {
            let mut session = Session::new(options());
            session
                .add_paths(std::slice::from_ref(&seed))
                .expect("the add plans");
            session
        },
    );
}

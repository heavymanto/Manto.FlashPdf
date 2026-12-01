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
use eframe::egui::epaint::{RectShape, TextShape};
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

/// The filled rects of a pass (the tooltip pill hunt).
fn riquadri_pieni(o: &FullOutput) -> Vec<RectShape> {
    fn visita(s: &Shape, v: &mut Vec<RectShape>) {
        match s {
            Shape::Rect(r) => {
                if r.fill != Color32::TRANSPARENT {
                    v.push(r.clone());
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

#[test]
fn the_disabled_next_speaks_the_fixed_census_tooltip() {
    // D2 (CLAUDE 18:15): the hint over the disabled Next is a
    // FIXED-seat tooltip - frame, padding and colors of the census
    // 07 4.2.1.1: the dark #1F242C pill (same in Light and Dark),
    // radius 6, padding 6/10, Inter 400 12 in #F1F3F7, the soft
    // 0 4 12 shadow, right-aligned to the door's right edge with
    // 8 of air above it. It never chases the cursor.
    for theme in ThemeId::ALL {
        let (mut f, ctx) = finestra(Session::new(options()), theme);
        let out = giro(&mut f, &ctx);
        // The door: the 44-tall field rect that carries the word.
        let rett_parola = rettangolo(forma_testo(&out, "Next").expect("the Next word paints"));
        let porta = riquadri_pieni(&out)
            .into_iter()
            .find(|r| (r.rect.height() - 44.0).abs() < 2.0 && r.rect.contains(rett_parola.center()))
            .expect("the disabled Next door paints")
            .rect;
        // Quiet pass: no tooltip without the hover.
        assert!(
            !riquadri_pieni(&out)
                .iter()
                .any(|r| r.fill == Color32::from_rgb(31, 36, 44)),
            "{theme:?}: the tooltip stays hidden until the hover"
        );
        // The hover pass.
        let out = giro_con_puntatore(&mut f, &ctx, rett_parola.center());
        let tip = riquadri_pieni(&out)
            .into_iter()
            .find(|r| r.fill == Color32::from_rgb(31, 36, 44))
            .expect("{theme:?}: the census tooltip paints on hover")
            .clone();
        // The frame: radius 6, the door's right edge, 8 of air.
        assert_eq!(
            tip.corner_radius.nw, 6,
            "{theme:?}: the tooltip speaks the census radius"
        );
        assert!(
            (tip.rect.right() - porta.right()).abs() < 0.5,
            "{theme:?}: the tooltip right-aligns to the door ({} vs {})",
            tip.rect.right(),
            porta.right()
        );
        assert!(
            (tip.rect.bottom() - (porta.top() - 8.0)).abs() < 0.5,
            "{theme:?}: the tooltip floats 8 above the door ({} vs {})",
            tip.rect.bottom(),
            porta.top() - 8.0
        );
        // The word: Inter 400 12 in #F1F3F7 at the 6/10 padding.
        let forma_tip = forma_testo(&out, "Add documents to continue")
            .expect("{theme:?}: the tooltip word paints");
        // The census textRect speaks the DOM LINE BOX - our galley
        // row (the ink of the mesh runs ~2 lower than the row top).
        let box_parola = Rect::from_min_size(forma_tip.pos, forma_tip.galley.size());
        assert_eq!(
            forma_tip.galley.job.sections[0].format.font_id.size, 12.0,
            "{theme:?}: the tooltip word wears the census 12"
        );
        assert!(
            colori_effettivi(forma_tip)
                .into_iter()
                .all(|c| c == Color32::from_rgb(241, 243, 247)),
            "{theme:?}: the tooltip word speaks #F1F3F7"
        );
        assert!(
            (box_parola.left() - tip.rect.left() - 10.0).abs() < 1.0,
            "{theme:?}: the tooltip pads 10 left ({} vs {})",
            box_parola.left(),
            tip.rect.left()
        );
        assert!(
            (box_parola.top() - tip.rect.top() - 6.0).abs() < 1.0,
            "{theme:?}: the tooltip pads 6 top ({} vs {})",
            box_parola.top(),
            tip.rect.top()
        );
        assert!(
            (tip.rect.width() - box_parola.width() - 20.0).abs() < 1.5,
            "{theme:?}: the tooltip pads 10+10 around the word"
        );
        assert!(
            (tip.rect.height() - box_parola.height() - 12.0).abs() < 1.5,
            "{theme:?}: the tooltip pads 6+6 around the word"
        );
        // The soft shadow: 0 4 12 rgba(16,24,40,0.18).
        assert!(
            riquadri_pieni(&out).iter().any(|r| {
                (r.blur_width - 12.0).abs() < 0.5
                    && r.fill == Color32::from_rgba_unmultiplied(16, 24, 40, 46)
            }),
            "{theme:?}: the tooltip carries the census shadow"
        );
    }
}

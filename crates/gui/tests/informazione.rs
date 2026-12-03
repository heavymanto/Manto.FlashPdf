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

//! UX03 (rewrite of the T15-informazione suite): the Settings popup
//! is gone (§11) and its info-glyph laws went with it. What survives
//! is the Convert door oracle: the door always wears its bolt beside
//! its word, in the icon family, at the door body.

use batch::ExistingFiles;
use eframe::egui::{Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::tema::ThemeId;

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

/// A scratch seed: one `.docx` file (UX05: the Convert door lives in
/// the navigation bar of the REVIEW, never on the empty drop zone).
fn session_con_documento() -> Session {
    let dir = std::env::temp_dir().join(format!("gui-informazione-{}-alpha", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the scratch builds");
    let seed = dir.join("alpha.docx");
    std::fs::write(&seed, b"placeholder").expect("the seed writes");
    let mut session = Session::new(options());
    session.add_paths(&[seed]).expect("the add plans");
    session
}

/// The text shapes of a pass.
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

#[test]
fn the_convert_door_wears_its_glyph_beside_the_word() {
    // The door of the window ALWAYS wears its bolt beside its word
    // (T15-icone-ter, and UX01 made it the design). Since the
    // mockup-fidelity work the bolt is a STROKE ICON (§4.11): the
    // word is a galley, the bolt a painted path at its left - the
    // oracle finds the word and the stroke lines that ride with it.
    // UX05: the door lives in the navigation bar of the review
    // (§5.2), the primary of the step.
    let mut f = Finestra::nuova(session_con_documento(), ThemeId::Dark);
    let ctx = Context::default();
    // The icon family must be installed BEFORE the measured pass
    // (`set_fonts` applies from the NEXT pass) and the bottom panels
    // need a sizing pass on a fresh context.
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    // The word.
    let porta = forme_testo(&out)
        .into_iter()
        .find(|t| t.galley.text().contains("Convert 1 document"))
        .expect("the pass paints the Convert door with its word");
    let rett_parola = porta.galley.mesh_bounds.translate(porta.pos.to_vec2());
    // The bolt: stroke lines close to the left of the word, in the
    // same vertical band (the icons speak PathShape - `Shape::line`
    // builds a path, not segments).
    let mut linee_vicine = 0;
    fn visita(s: &Shape, rett_parola: &Rect, v: &mut usize) {
        match s {
            Shape::Path(percorso) => {
                let dentro = percorso.points.iter().any(|p| {
                    (p.x - rett_parola.left()).abs() < 44.0
                        && (p.y - rett_parola.center().y).abs() < 24.0
                });
                if dentro {
                    *v += 1;
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, rett_parola, v)),
            _ => {}
        }
    }
    for c in &out.shapes {
        visita(&c.shape, &rett_parola, &mut linee_vicine);
    }
    assert!(
        linee_vicine >= 1,
        "the painted bolt rides beside the word ({linee_vicine} paths near {rett_parola:?})"
    );
}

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

//! UX03 (rewrite of the T15-ordine suite): the Settings popup is gone
//! (§11) and its layout laws went with it - the language and the
//! theme speak from the title bar now (`tests\barra.rs`). What
//! survives here is the Convert door oracle: the door of the window
//! kept its size through the redesign.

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

/// A scratch seed: one `.docx` file (UX05: the Convert door lives in
/// the navigation bar of the REVIEW, never on the empty drop zone).
fn session_con_documento() -> Session {
    let dir = std::env::temp_dir().join(format!("gui-ordine-{}-alpha", std::process::id()));
    std::fs::create_dir_all(&dir).expect("the scratch builds");
    let seed = dir.join("alpha.docx");
    std::fs::write(&seed, b"placeholder").expect("the seed writes");
    let mut session = Session::new(options());
    session.add_paths(&[seed]).expect("the add plans");
    session
}

/// One pass of the window, headless (the `tests\finestra.rs` pattern).
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// The visible texts of a pass with their font sizes.
fn testi(o: &FullOutput) -> Vec<(String, Rect, f32)> {
    fn visita(s: &Shape, v: &mut Vec<(String, Rect, f32)>) {
        match s {
            Shape::Text(t) => {
                let rett = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                v.push((
                    t.galley.text().to_string(),
                    rett,
                    t.galley.job.sections[0].format.font_id.size,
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

#[test]
fn the_convert_door_grew() {
    // «un po' più grande il tasto CONVERTI» - the reviser's ask lives
    // on in the mockup scale: the door body is 14/600 with the 44 px
    // hit area (the bolt is a painted stroke at its left, the word
    // speaks the door body).
    let mut f = Finestra::nuova(session_con_documento(), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    // The bottom panels need a sizing pass on a fresh context.
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = testi(&out);
    let corpo = testi
        .iter()
        .find(|(t, _, _)| t.contains("Convert 1 document"))
        .map(|(_, _, s)| *s)
        .expect("the pass paints the Convert door");
    assert_eq!(corpo, 14.0, "the Convert door wears the mockup body (14)");
}

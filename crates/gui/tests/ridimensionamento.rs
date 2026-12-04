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

//! The resize of the columns (Sprint B6): a REAL pointer drag on the
//! boundary between two header cells widens the column to its left,
//! and the width never sinks under the floor. The regression test of
//! the interaction, not just the stored state.

use batch::ExistingFiles;
use eframe::egui::{
    Context, Event, FullOutput, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
};
use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::settings::Layout;
use gui::tema::ThemeId;
use std::path::PathBuf;

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(nome: &str) -> Self {
        let root = std::env::temp_dir().join(format!("manto-colonne-{nome}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("root");
        Self { root }
    }
    fn docx(&self, nome: &str) -> PathBuf {
        let p = self.root.join(nome);
        std::fs::write(&p, b"seed").expect("seed");
        p
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn rettangolo_testo(o: &FullOutput, cercato: &str) -> Option<Rect> {
    fn visita(s: &Shape, cercato: &str, out: &mut Option<Rect>) {
        match s {
            Shape::Text(t) => {
                if t.galley.text() == cercato && out.is_none() {
                    *out = Some(t.galley.mesh_bounds.translate(t.pos.to_vec2()));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, cercato, out)),
            _ => {}
        }
    }
    let mut out = None;
    for c in &o.shapes {
        visita(&c.shape, cercato, &mut out);
    }
    out
}

#[test]
fn un_drag_sul_bordo_allarga_la_colonna_e_una_seconda_la_stringe_al_pavimento() {
    let d = Scratch::new("reale");
    let percorsi = [d.docx("a.docx"), d.docx("b.docx"), d.docx("c.docx")];
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("add");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.scegli_layout(Layout::SingleScreen);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());

    let schermo = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0));
    let passo = |eventi: Vec<Event>, f: &mut Finestra, ctx: &Context| -> FullOutput {
        let raw = RawInput {
            screen_rect: Some(schermo),
            events: eventi,
            ..Default::default()
        };
        ctx.run(raw, |ctx| f.giro(ctx))
    };

    // Due giri a riposo per stabilizzare il layout.
    passo(vec![], &mut f, &ctx);
    let out = passo(vec![], &mut f, &ctx);

    // The # column edge does NOT drag anymore (CLAUDE's «voce 16»:
    // only the descriptive columns carry the notch). A full drag on
    // the boundary between # and Document leaves every pixel alone.
    let titolo = rettangolo_testo(&out, "Document").expect("la testata Document");
    let prima = titolo.left();
    let finto_bordo = Pos2::new(prima - 16.0, titolo.center().y);
    passo(vec![Event::PointerMoved(finto_bordo)], &mut f, &ctx);
    passo(
        vec![Event::PointerButton {
            pos: finto_bordo,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
        &mut f,
        &ctx,
    );
    for passo_i in 1..=4 {
        let t = passo_i as f32 / 4.0;
        passo(
            vec![Event::PointerMoved(Pos2::new(
                finto_bordo.x + 40.0 * t,
                finto_bordo.y,
            ))],
            &mut f,
            &ctx,
        );
    }
    passo(
        vec![Event::PointerButton {
            pos: Pos2::new(finto_bordo.x + 40.0, finto_bordo.y),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        &mut f,
        &ctx,
    );
    let out = passo(vec![], &mut f, &ctx);
    let immutato = rettangolo_testo(&out, "Document").expect("la testata dopo il drag finto");
    assert_eq!(
        immutato.left(),
        prima,
        "il bordo della colonna # non trascina piu'"
    );

    // The REAL drag: the boundary at the right of Document (the
    // Status header title sits one padding - 16 - right of it).
    let titolo_stato = rettangolo_testo(&out, "Status").expect("la testata Status");
    let bordo = Pos2::new(titolo_stato.left() - 16.0, titolo_stato.center().y);
    passo(vec![Event::PointerMoved(bordo)], &mut f, &ctx);
    passo(
        vec![Event::PointerButton {
            pos: bordo,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
        &mut f,
        &ctx,
    );
    for passo_i in 1..=8 {
        let t = passo_i as f32 / 8.0;
        passo(
            vec![Event::PointerMoved(Pos2::new(bordo.x + 40.0 * t, bordo.y))],
            &mut f,
            &ctx,
        );
    }
    passo(
        vec![Event::PointerButton {
            pos: Pos2::new(bordo.x + 40.0, bordo.y),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        &mut f,
        &ctx,
    );
    let out = passo(vec![], &mut f, &ctx);
    let allargato = rettangolo_testo(&out, "Status").expect("la testata dopo l'allargamento");
    println!("ALLARGATO: {} -> {}", titolo_stato.left(), allargato.left());
    assert_eq!(
        allargato.left() - titolo_stato.left(),
        40.0,
        "la colonna Document e' cresciuta di 40"
    );

    // A second drag, far LEFT (-500): the width floors at 48, so the
    // Status title lands at the Document title's left + 48 + 16.
    let prima2 = allargato.left();
    let bordo2 = Pos2::new(prima2 - 16.0, titolo_stato.center().y);
    passo(vec![Event::PointerMoved(bordo2)], &mut f, &ctx);
    passo(
        vec![Event::PointerButton {
            pos: bordo2,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
        &mut f,
        &ctx,
    );
    for passo_i in 1..=8 {
        let t = passo_i as f32 / 8.0;
        passo(
            vec![Event::PointerMoved(Pos2::new(
                bordo2.x - 500.0 * t,
                bordo2.y,
            ))],
            &mut f,
            &ctx,
        );
    }
    passo(
        vec![Event::PointerButton {
            pos: Pos2::new(bordo2.x - 500.0, bordo2.y),
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        &mut f,
        &ctx,
    );
    let out = passo(vec![], &mut f, &ctx);
    let stretto = rettangolo_testo(&out, "Status").expect("la testata dopo il pavimento");
    let doc_fermo = rettangolo_testo(&out, "Document").expect("la testata Document e' ferma");
    println!("STRETTO: {} -> {}", prima2, stretto.left());
    // The floor lands the Status title one Document-width (48) right
    // of the Document title; the painted titles round to whole
    // pixels, so a sub-pixel tolerance guards the absolute check.
    assert!(
        (stretto.left() - doc_fermo.left() - 48.0).abs() <= 1.0,
        "la colonna Document e' scesa al pavimento 48 (misurato {})",
        stretto.left() - doc_fermo.left()
    );
}

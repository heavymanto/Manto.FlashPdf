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

//! The drag of a row (Sprint B4): a REAL pointer drag - press,\n//! move frame by frame, release - reorders the list. The regression\n//! test of the interaction, not just the session API.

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
        let root = std::env::temp_dir().join(format!("manto-trascinamento-{nome}"));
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
fn un_drag_reale_riordina_le_righe() {
    let d = Scratch::new("reale");
    let percorsi = [
        d.docx("a.docx"),
        d.docx("b.docx"),
        d.docx("c.docx"),
        d.docx("e.docx"),
    ];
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

    // La riga di d.docx (prima riga) e la riga di c.docx (terza).
    let riga_a = rettangolo_testo(&out, "a.docx").expect("a e' dipinta");
    let riga_c = rettangolo_testo(&out, "c.docx").expect("c e' dipinta");
    println!("riga a: {:?}, riga c: {:?}", riga_a, riga_c);

    // Un drag VERO: premi su a.docx (un frame), muovi verso c.docx
    // (un frame per passo), rilascia (un frame).
    let da = riga_a.center();
    let a = riga_c.center();
    passo(vec![Event::PointerMoved(da)], &mut f, &ctx);
    passo(
        vec![Event::PointerButton {
            pos: da,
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
                da.x + (a.x - da.x) * t,
                da.y + (a.y - da.y) * t,
            ))],
            &mut f,
            &ctx,
        );
    }

    // Rilascio.
    passo(
        vec![Event::PointerButton {
            pos: a,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
        &mut f,
        &ctx,
    );
    // Un giro di assestamento.
    let out = passo(vec![], &mut f, &ctx);

    // L'ordine dipinto: a.docx e' atterrato PRIMA di c.docx (il
    // rilascio sul centro di c chiede l'inserimento prima di c) ma
    // DOPO b.docx - si e' mosso di una posizione.
    let ra = rettangolo_testo(&out, "a.docx").expect("a dopo");
    let rc = rettangolo_testo(&out, "c.docx").expect("c dopo");
    let rb = rettangolo_testo(&out, "b.docx").expect("b dopo");
    println!(
        "FINE: a.docx y = {}, b.docx y = {}, c.docx y = {}",
        ra.min.y, rb.min.y, rc.min.y
    );
    assert!(
        rb.min.y < ra.min.y && ra.min.y < rc.min.y,
        "il drag ha spostato a.docx tra b e c (a y={}, b y={}, c y={})",
        ra.min.y,
        rb.min.y,
        rc.min.y
    );
}

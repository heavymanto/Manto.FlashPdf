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

//! The resize law of the columns (Sprint B6): a REAL pointer drag on
//! a header boundary grows the column to its left while NOTHING to
//! the left of the edge moves and the last column never moves - the
//! user's defects of the 4 dic («posso trascinare status sopra la
//! colonna precedente... non mi piace che la X si sposti»).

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

/// The rest notches of the header (CLAUDE's «voce 16»): the 1x14
/// filled rectangles painted on the draggable boundaries. The
/// rightmost one rides the boundary of the last notch column.
fn tacce_riposo(o: &FullOutput) -> Vec<Rect> {
    fn visita(s: &Shape, out: &mut Vec<Rect>) {
        match s {
            Shape::Rect(r) => {
                if (r.rect.width() - 1.0).abs() < 0.6 && (r.rect.height() - 14.0).abs() < 0.6 {
                    out.push(r.rect);
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, &mut out);
    }
    out.sort_by_key(|r| r.left() as i32);
    out
}

#[test]
fn il_drag_del_bordo_non_muove_niente_a_sinistra() {
    let d = Scratch::new("legge");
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

    // A full pointer drag: press at `da`, travel `delta` frame by
    // frame, release.
    let trascina = |f: &mut Finestra, da: Pos2, delta: f32| {
        passo(vec![Event::PointerMoved(da)], f, &ctx);
        passo(
            vec![Event::PointerButton {
                pos: da,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }],
            f,
            &ctx,
        );
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            passo(
                vec![Event::PointerMoved(Pos2::new(da.x + delta * t, da.y))],
                f,
                &ctx,
            );
        }
        passo(
            vec![Event::PointerButton {
                pos: Pos2::new(da.x + delta, da.y),
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            f,
            &ctx,
        );
    };

    // The user's defect: dragging the boundary between Status and
    // Time used to slide Status over Document (the pre-edge flex
    // absorbed). The law now: Document and Status stay pinned, only
    // Time (and the Reason flex behind it) travel.
    let doc_prima = rettangolo_testo(&out, "Document")
        .expect("la testata Document")
        .left();
    let stato_prima = rettangolo_testo(&out, "Status")
        .expect("la testata Status")
        .left();
    let tempo = rettangolo_testo(&out, "Time").expect("la testata Time");
    let tempo_prima = tempo.left();
    let y = tempo.center().y;
    // The boundary sits at the RIGHT edge of Status: its title is
    // left-aligned one padding in, and the column is Fissa(152). (The
    // Time title is RIGHT-aligned - it cannot betray the boundary.)
    let bordo = Pos2::new(stato_prima - 16.0 + 152.0, y);
    trascina(&mut f, bordo, 40.0);
    let out = passo(vec![], &mut f, &ctx);
    let doc_dopo = rettangolo_testo(&out, "Document")
        .expect("la testata Document dopo")
        .left();
    let stato_dopo = rettangolo_testo(&out, "Status")
        .expect("la testata Status dopo")
        .left();
    let tempo_dopo = rettangolo_testo(&out, "Time")
        .expect("la testata Time dopo")
        .left();
    println!(
        "STATUS: doc {} -> {}, stato {} -> {}, tempo {} -> {}",
        doc_prima, doc_dopo, stato_prima, stato_dopo, tempo_prima, tempo_dopo
    );
    assert_eq!(
        doc_dopo, doc_prima,
        "niente a sinistra del bordo si muove (Document)"
    );
    assert_eq!(
        stato_dopo, stato_prima,
        "Status non scivola piu' sulla colonna precedente"
    );
    assert_eq!(
        tempo_dopo - tempo_prima,
        40.0,
        "Time scorre di 40 (il flex Reason paga)"
    );

    // The rubber wall: a huge right drag exhausts the Reason room,
    // and a further drag moves NOTHING (the table never overflows,
    // the last column never moves). The boundary traveled +40 with
    // the first drag.
    trascina(
        &mut f,
        Pos2::new(stato_prima - 16.0 + 152.0 + 40.0, y),
        2000.0,
    );
    let out = passo(vec![], &mut f, &ctx);
    let tempo_muro = rettangolo_testo(&out, "Time")
        .expect("la testata Time al muro")
        .left();
    let corsa = tempo_muro - tempo_dopo;
    println!("MURO: corsa {corsa}");
    assert!(
        corsa > 40.0 && corsa < 2000.0,
        "il drag si ferma alla stanza del flex (corsa {corsa})"
    );
    trascina(
        &mut f,
        Pos2::new(stato_prima - 16.0 + 152.0 + 40.0 + corsa, y),
        30.0,
    );
    let out = passo(vec![], &mut f, &ctx);
    let tempo_fine = rettangolo_testo(&out, "Time")
        .expect("la testata Time oltre il muro")
        .left();
    assert_eq!(tempo_fine, tempo_muro, "oltre il muro non si muove nulla");

    // The floor: a far-left drag on the # boundary sinks the
    // position column to 48 (net -12 from its 60 default).
    let doc_ancora = rettangolo_testo(&out, "Document")
        .expect("la testata Document al pavimento")
        .left();
    trascina(&mut f, Pos2::new(doc_ancora - 16.0, y), -200.0);
    let out = passo(vec![], &mut f, &ctx);
    let doc_pavimento = rettangolo_testo(&out, "Document")
        .expect("la testata Document dopo il pavimento")
        .left();
    println!("PAVIMENTO: {doc_prima} -> {doc_pavimento}");
    assert!(
        (doc_pavimento - (doc_prima - 12.0)).abs() <= 1.0,
        "la colonna # e' scesa al pavimento 48 (da {doc_prima} a {doc_pavimento})"
    );
}

#[test]
fn sul_sbs_il_bordo_del_documento_segue_il_puntatore() {
    // The user's defects of the 4 dic on the SbS: «folder schiaccia
    // a sx e passa sopra al path» (voice 17 removed the Folder
    // column since) and «il divisore lo posso spostare fino a
    // coprire tutto document». The 1b columns are #, Document (the
    // only flex), Size and the Remove door: no free flex lives past
    // the Document/Size boundary, so Size itself pays - the boundary
    // follows the pointer, nothing to the left moves, the door
    // stays, and Document never narrows under its 120 floor.
    let d = Scratch::new("sbs");
    let percorsi = [d.docx("a.docx")];
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("add");
    // No layout choice: the default wizard opens the 1b review.
    let mut f = Finestra::nuova(session, ThemeId::Dark);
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
    let trascina = |f: &mut Finestra, da: Pos2, delta: f32| {
        passo(vec![Event::PointerMoved(da)], f, &ctx);
        passo(
            vec![Event::PointerButton {
                pos: da,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            }],
            f,
            &ctx,
        );
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            passo(
                vec![Event::PointerMoved(Pos2::new(da.x + delta * t, da.y))],
                f,
                &ctx,
            );
        }
        passo(
            vec![Event::PointerButton {
                pos: Pos2::new(da.x + delta, da.y),
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            }],
            f,
            &ctx,
        );
        // The pointer leaves the header, so the notch returns to its
        // rest size and the measurement reads it.
        passo(vec![Event::PointerMoved(Pos2::new(10.0, 400.0))], f, &ctx);
    };

    // Due giri a riposo per stabilizzare il layout.
    passo(vec![], &mut f, &ctx);
    let out = passo(vec![], &mut f, &ctx);

    // The notch of the 1b (CLAUDE's voice 17: Document only, Folder
    // is gone).
    let tacche = tacce_riposo(&out);
    assert!(
        !tacche.is_empty(),
        "la tacca dell'intestazione 1b ({})",
        tacche.len()
    );
    let tacca_doc = tacche[0];
    let doc_prima = rettangolo_testo(&out, "Document")
        .expect("la testata Document")
        .left();
    let misura_prima = rettangolo_testo(&out, "Size")
        .expect("la testata Size")
        .left();
    let bordo = Pos2::new(tacca_doc.right(), tacca_doc.center().y);

    // A rightward drag: Document grows, Size pays (it narrows), the
    // boundary follows the pointer.
    trascina(&mut f, bordo, 40.0);
    let out = passo(vec![], &mut f, &ctx);
    let tacche = tacce_riposo(&out);
    let tacca_dopo = tacche[0];
    println!(
        "SBS-DX: tacca {} -> {}",
        tacca_doc.right(),
        tacca_dopo.right()
    );
    assert!(
        (tacca_dopo.right() - tacca_doc.right() - 40.0).abs() <= 1.5,
        "il bordo Document/Size segue il puntatore di 40"
    );
    assert_eq!(
        rettangolo_testo(&out, "Document")
            .expect("la testata Document dopo")
            .left(),
        doc_prima,
        "Document non si muove a sinistra del suo bordo"
    );
    // Size is right-aligned and its right edge is pinned to the
    // Remove door: the narrowing only eats from its left.
    let misura_dopo = rettangolo_testo(&out, "Size")
        .expect("la testata Size dopo")
        .left();
    assert!(
        (misura_dopo - misura_prima).abs() <= 26.0,
        "il titolo Size segue solo l'assottigliarsi della colonna ({misura_prima} -> {misura_dopo})"
    );

    // A leftward drag gives the room back to Size - but never past
    // its census default (CLAUDE's reading of the user's screen: a
    // leftward drag fed Size ~480px, a desert before the
    // right-anchored columns). The boundary returns to its start and
    // the flex keeps its fill.
    let bordo2 = Pos2::new(tacca_dopo.right(), tacca_dopo.center().y);
    trascina(&mut f, bordo2, -100.0);
    let out = passo(vec![], &mut f, &ctx);
    let tacche = tacce_riposo(&out);
    let tacca_fine = tacche[0];
    println!(
        "SBS-SX: tacca {} -> {}",
        tacca_dopo.right(),
        tacca_fine.right()
    );
    assert!(
        (tacca_fine.right() - tacca_doc.right()).abs() <= 1.5,
        "il bordo torna al via (Size ripristinata al suo default)"
    );
    assert_eq!(
        rettangolo_testo(&out, "Document")
            .expect("la testata Document alla fine")
            .left(),
        doc_prima,
        "Document resta piantato"
    );

    // The rubber wall: a far-left drag moves NOTHING - the sole flex
    // column of the table always keeps its fill, no desert ever
    // opens before the right-anchored columns.
    let bordo3 = Pos2::new(tacca_fine.right(), tacca_fine.center().y);
    trascina(&mut f, bordo3, -2000.0);
    let out = passo(vec![], &mut f, &ctx);
    let tacche = tacce_riposo(&out);
    let tacca_muro = tacche[0];
    println!(
        "SBS-MURO: tacca {} -> {}",
        tacca_fine.right(),
        tacca_muro.right()
    );
    assert_eq!(
        tacca_muro.right(),
        tacca_fine.right(),
        "oltre il muro non si muove nulla (niente banda vuota)"
    );
}

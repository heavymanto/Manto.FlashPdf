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

//! The auto-scroll of the Single list during a run (CLAUDE's voice
//! 19, the user: «durante l'elaborazione la lista scorresse a mano
//! che vengono processati»): the FRONT of the run - the first row
//! not yet finished - rides a dead zone up to two thirds of the
//! view; past it the view chases the anchor at one third. The user's
//! hand suspends the chase.

use std::path::PathBuf;
use std::sync::Arc;

use batch::{BatchEvent, BatchPlan, ExistingFiles};
use eframe::egui::{Context, Event, FullOutput, MouseWheelUnit, Pos2, RawInput, Rect, Shape, Vec2};
use gui::core::{Session, SessionOptions};
use gui::finestra::{CorpoDelWorker, Finestra, ToUi};
use gui::settings::Layout;
use gui::tema::ThemeId;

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
    fn new() -> Self {
        let root = std::env::temp_dir().join("manto-scorrimento");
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

/// Whether the pass paints any list row at all (the B5 sanity: a
/// view that paints nothing is a broken render, not a law).
fn qualche_riga_dipinta(o: &FullOutput) -> bool {
    fn visita(s: &Shape, esito: &mut bool) {
        match s {
            Shape::Text(t) => {
                if t.galley.text().starts_with("file-") {
                    *esito = true;
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, esito)),
            _ => {}
        }
    }
    let mut esito = false;
    for c in &o.shapes {
        visita(&c.shape, &mut esito);
    }
    esito
}

/// The visible rect of the one text that equals `cercato`, with the
/// clip it was painted under (the list viewport).
fn rettangolo_visibile(o: &FullOutput, cercato: &str) -> Option<(Rect, Rect)> {
    fn visita(s: &Shape, clip: Rect, cercato: &str, out: &mut Option<(Rect, Rect)>) {
        match s {
            Shape::Text(t) => {
                if t.galley.text() == cercato && out.is_none() {
                    let rett = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                    *out = Some((rett.intersect(clip), clip));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, clip, cercato, out)),
            _ => {}
        }
    }
    let mut out = None;
    for c in &o.shapes {
        visita(&c.shape, c.clip_rect, cercato, &mut out);
    }
    out
}

#[test]
fn la_lista_single_segue_il_fronte_della_corsa() {
    let d = Scratch::new();
    let percorsi: Vec<PathBuf> = (0..60)
        .map(|i| d.docx(&format!("file-{i:02}.docx")))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("add");

    // A scripted worker (the design's own law: «the tests inject a
    // scripted one»): it converts the first 40 entries at once, then
    // stays silent - the run stays open, the front is row 40.
    let corpo: CorpoDelWorker = Arc::new(|rx, a_casa, ctx| {
        if let Ok(piano) = rx.recv() {
            let piano: BatchPlan = piano;
            for (i, entry) in piano.entries.iter().enumerate().take(40) {
                let _ = a_casa.send(ToUi::Event(BatchEvent::Started {
                    index: i,
                    total: piano.entries.len(),
                    input: entry.input.clone(),
                }));
                let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                    index: i,
                    pages: 2,
                    ms: 5,
                }));
            }
            ctx.request_repaint();
        }
    });
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo);
    f.scegli_layout(Layout::SingleScreen);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());

    let schermo = Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0));
    let passo = |eventi: Vec<Event>, f: &mut Finestra| -> FullOutput {
        let raw = RawInput {
            screen_rect: Some(schermo),
            events: eventi,
            ..Default::default()
        };
        ctx.run(raw, |ctx| f.giro(ctx))
    };

    // The run starts; the worker floods its 40 conversions; the
    // frames drain them and the chase converges.
    f.converti(&ctx);
    let mut out = passo(vec![], &mut f);
    for _ in 0..40 {
        out = passo(vec![], &mut f);
    }

    // The front (file-40, the first not finished) sits at the
    // anchor: one third of the visible height of ITS viewport. The
    // law anchors the ROW's top; the name text rides ~9.5 into the
    // 50-tall row (centered two lines: 25 - 15.5).
    let (fronte, vista) = rettangolo_visibile(&out, "file-40.docx").expect("il fronte e' dipinto");
    let ancora_testo = vista.top() + vista.height() / 3.0 + 9.5;
    println!(
        "FRONTE: top {} in vista {:?} (ancora del testo attesa {ancora_testo})",
        fronte.top(),
        vista
    );
    assert!(
        (fronte.top() - ancora_testo).abs() <= 5.0,
        "il fronte riposa all'ancora a un terzo della vista ({} vs {ancora_testo})",
        fronte.top()
    );

    // The user's hand: wheel strokes over the list move the view,
    // and the chase STAYS SUSPENDED while the front is below the
    // dead zone (each stroke rides ~25 px of view).
    passo(vec![Event::PointerMoved(Pos2::new(400.0, 400.0))], &mut f);
    for _ in 0..8 {
        passo(
            vec![Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: Vec2::new(0.0, 80.0),
                modifiers: Default::default(),
            }],
            &mut f,
        );
    }
    let out_dopo = passo(vec![], &mut f);
    // B5 (the virtualized rows): a front pushed past the fold is
    // not painted at all - the old painted-rect read rode the
    // paint-everything world. The wheel's law speaks either way:
    // the front left the anchor (painted well below it, or gone
    // from the view), and the list still paints its rows.
    assert!(
        qualche_riga_dipinta(&out_dopo),
        "la lista dipinge ancora righe dopo la rotella"
    );
    let fronte_dopo = rettangolo_visibile(&out_dopo, "file-40.docx");
    println!(
        "ROTELLA: fronte {} -> {}",
        fronte.top(),
        fronte_dopo.map_or("fuori vista".to_owned(), |(r, _)| format!("{}", r.top()))
    );
    // The wheel moved the view up: the front slid DOWN the view, out
    // of the dead zone - and the suspended chase leaves it there.
    assert!(
        fronte_dopo.is_none_or(|(r, _)| r.top() > fronte.top() + 40.0),
        "la rotella ha portato il fronte via dall'ancora ({fronte_dopo:?})",
    );
    let mut out_fermo = out_dopo;
    for _ in 0..10 {
        out_fermo = passo(vec![], &mut f);
    }
    let fronte_fermo = rettangolo_visibile(&out_fermo, "file-40.docx");
    println!(
        "FERMO: fronte {} -> {} (ancora {ancora_testo})",
        fronte.top(),
        fronte_fermo.map_or("fuori vista".to_owned(), |(r, _)| format!("{}", r.top()))
    );
    // The wheel's kinetic tail may keep gliding the view - but the
    // SUSPENDED chase never pulls the front back to the anchor: a
    // live chase would scroll home and repaint the front AT the
    // anchor within these quiet frames.
    assert!(
        fronte_fermo.is_none_or(|(r, _)| (r.top() - ancora_testo).abs() > 40.0),
        "il seguito sospeso non riporta il fronte all'ancora ({fronte_fermo:?} vs {ancora_testo})",
    );
}

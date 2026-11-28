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

//! T15w RED: the layout reorganization of the window (ratified by the
//! reviser on 20 nov 2026, his ASCII proposal with my variant). The
//! four zones, all pinned on the VISIBLE geometry of a painted pass
//! (the `tests\finestra.rs` headless pattern - no internals):
//!
//! * INPUT (the top row): every input door - add documents, add
//!   folder, filter, refresh, settings;
//! * DOCUMENTS (the central list, T15u invariata): scrolls under its
//!   fixed header, no per-row progress;
//! * OUTPUT (the bottom zone under the list): the mode radios, the
//!   do-not-overwrite checkbox, the destination row with Choose...
//!   and Open folder, and a BIG Convert at the right;
//! * STATUS (the bottom-most row, FUSED): the current message, the
//!   processed counter ("Elaborati: 12/50 | 24%"), the progress bar
//!   and the elapsed time, all in ONE strip.
//!
//! RED: today the radios and Convert live in the TOP action row, the
//! bar lives in the output panel, no counter is painted and no
//! elapsed speaks while a run is open.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use batch::{BatchEvent, BatchPlan, ExistingFiles};
use eframe::egui::{Color32, Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::{CorpoDelWorker, Finestra, ToUi};
use gui::lang::Lang;
use gui::tema::ThemeId;

/// The session the shell would build (the T15 shell's own options).
fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

/// A scratch directory of this test only (Sacra 2: isolation), with
/// placeholder `.docx` seeds - the session never parses them.
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!("gui-layout-{tag}-{}", std::process::id()));
        fs::create_dir_all(&root).expect("the scratch directory builds");
        Scratch { root }
    }

    fn docx(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, b"placeholder").expect("the seed writes");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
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
/// size of their first section: a text counts only when its rectangle
/// actually intersects its clip rect (the `tests\lista.rs` law).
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

/// The rects of the FILLED shapes of a pass (the progress bar paints
/// its track and its fill this way). The panel backgrounds are full
/// width, the widget markers are tiny: the caller filters by size.
fn rettangoli_pieni(o: &FullOutput) -> Vec<Rect> {
    fn visita(s: &Shape, v: &mut Vec<Rect>) {
        match s {
            Shape::Rect(r) => {
                if r.fill != Color32::TRANSPARENT {
                    v.push(r.rect);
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

/// The rect and font size of the one text that equals `atteso`.
fn esatto(testi: &[(String, Rect, f32)], atteso: &str) -> (Rect, f32) {
    testi
        .iter()
        .find(|(t, _, _)| t == atteso)
        .map(|(_, r, s)| (*r, *s))
        .unwrap_or_else(|| panic!("the text {atteso:?} is not painted: {testi:?}"))
}

/// The rect of the first text that contains `atteso`.
fn contiene(testi: &[(String, Rect, f32)], atteso: &str) -> Rect {
    testi
        .iter()
        .find(|(t, _, _)| t.contains(atteso))
        .map(|(_, r, _)| *r)
        .unwrap_or_else(|| panic!("no text carries {atteso:?}: {testi:?}"))
}

/// The rect and font size of the first text that contains `atteso`
/// (the Convert door wears its bolt beside its word in one galley,
/// UX01).
fn contiene_con_corpo(testi: &[(String, Rect, f32)], atteso: &str) -> (Rect, f32) {
    testi
        .iter()
        .find(|(t, _, _)| t.contains(atteso))
        .map(|(_, r, s)| (*r, *s))
        .unwrap_or_else(|| panic!("no text carries {atteso:?}: {testi:?}"))
}

#[test]
fn the_input_zone_stays_above_the_list_and_the_output_zone_below() {
    // The ratified zoning: every input door on the top row, the queue
    // in the middle, the output decisions UNDER the list. Today the
    // radios (and Convert) live in the top action row: this pins the
    // move.
    let d = Scratch::new("zone");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = testi(&out);
    let (ingresso, _) = esatto(&testi, "Add documents");
    let (intestazione, _) = esatto(&testi, "Document");
    let (radio, _) = esatto(&testi, "One PDF per document");
    assert!(
        ingresso.top() < intestazione.top(),
        "the input row sits above the list (ingresso {} vs intestazione {})",
        ingresso.top(),
        intestazione.top()
    );
    assert!(
        radio.top() > intestazione.top(),
        "the output mode sits below the list (radio {} vs intestazione {})",
        radio.top(),
        intestazione.top()
    );
}

#[test]
fn the_convert_button_is_big_and_centered_below_the_output_choice() {
    // The reviser's correction on the real window (20 nov 2026): the
    // OUTPUT zone is a stack - the mode choice and the destination
    // row speak FIRST, and the BIG Convert door stands BELOW them,
    // horizontally CENTERED (not at the right of the radios): the
    // door of the whole window, in the middle of it.
    let d = Scratch::new("grande");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = testi(&out);
    // UX01: the door always wears its bolt beside its word - one
    // galley ("⚡ Convert"), the door body unchanged (20).
    let (converti, corpo_converti) = contiene_con_corpo(&testi, "Convert");
    let (_, corpo_aggiungi) = esatto(&testi, "Add documents");
    let (radio, _) = esatto(&testi, "One PDF per document");
    let destinazione = contiene(&testi, "Destination:");
    let (intestazione, _) = esatto(&testi, "Document");
    assert!(
        corpo_converti >= corpo_aggiungi + 4.0,
        "the Convert label is bigger ({corpo_converti} vs {corpo_aggiungi})"
    );
    assert!(
        converti.top() > radio.top(),
        "Convert sits BELOW the output choice ({} vs {})",
        converti.top(),
        radio.top()
    );
    assert!(
        converti.top() > destinazione.top(),
        "Convert sits below the destination row ({} vs {})",
        converti.top(),
        destinazione.top()
    );
    // Centered: the screen is 1000 px wide, the door stands in the
    // middle of it (the label is ~50 px wide, the tolerance absorbs
    // the sizing).
    let centro = converti.left() + converti.width() / 2.0;
    assert!(
        (centro - 500.0).abs() < 80.0,
        "Convert is centered in the output zone (center {centro} vs 500)"
    );
    assert!(
        converti.top() > intestazione.top(),
        "Convert sits below the list, in the output zone ({} vs {})",
        converti.top(),
        intestazione.top()
    );
}

#[test]
fn the_destination_row_carries_the_choose_and_open_doors() {
    // The destination line of the output zone carries its own two
    // doors on the same row: Choose... and Open folder, under the
    // list (today Choose... lives in the top action row).
    let d = Scratch::new("destinazione");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = testi(&out);
    let destinazione = contiene(&testi, "Destination:");
    let scegli = contiene(&testi, "Choose...");
    let apri = contiene(&testi, "Open folder");
    let (intestazione, _) = esatto(&testi, "Document");
    for (nome, rett) in [("Choose...", scegli), ("Open folder", apri)] {
        assert!(
            rett.top() > intestazione.top(),
            "{nome} sits below the list ({} vs {})",
            rett.top(),
            intestazione.top()
        );
        assert!(
            (rett.top() - destinazione.top()).abs() < 20.0,
            "{nome} shares the destination row ({} vs {})",
            rett.top(),
            destinazione.top()
        );
    }
}

#[test]
fn the_destination_text_starts_at_the_left_of_the_zone() {
    // The reviser's last design correction (20 nov 2026, the real
    // window): the destination line SPEAKS FROM THE LEFT - the text
    // starts where the row starts, the Choose.../Open doors stay at
    // the far right. Today the right-to-left layout of the row
    // right-justifies the text against the doors.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = testi(&out);
    // An empty session anchors no destination: the short text makes
    // the slack visible, so WHERE it starts is a choice, not a full
    // row.
    let destinazione = contiene(&testi, "Destination:");
    let scegli = contiene(&testi, "Choose...");
    assert!(
        destinazione.left() < 60.0,
        "the destination text starts at the left of the zone ({} vs ~6)",
        destinazione.left()
    );
    assert!(
        destinazione.right() < scegli.left(),
        "the destination text stays left of the doors ({} vs {})",
        destinazione.right(),
        scegli.left()
    );
}

#[test]
fn the_status_row_is_fused_message_counter_bar_and_elapsed_strip() {
    // The bottom-most strip carries EVERYTHING about the run in one
    // row: the current message (painted in the state color, the T15q
    // law), the processed counter "Processed: 1/2 | 50%", and the
    // progress bar - which moves here from the output panel. The
    // counter is a NEW caption: it must also speak Italian.
    let d = Scratch::new("fusa");
    let alpha = d.docx("alpha.docx");
    let beta = d.docx("beta.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha, beta]).expect("the add plans");
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 3,
        ms: 120,
    });
    let attesa = session.status_text();
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi_passo = testi(&out);
    // The counter is painted, next to the bar, below the output zone.
    let didascalia = contiene(&testi_passo, "Processed: 1/2 | 50%");
    let destinazione = contiene(&testi_passo, "Destination:");
    assert!(
        didascalia.top() > destinazione.top(),
        "the counter sits below the output zone ({} vs {})",
        didascalia.top(),
        destinazione.top()
    );
    // The message shares the fused strip with the counter.
    let messaggio = contiene(&testi_passo, &attesa);
    assert!(
        (messaggio.top() - didascalia.top()).abs() < 20.0,
        "the message shares the fused row ({} vs {})",
        messaggio.top(),
        didascalia.top()
    );
    // The bar moved to the fused strip: a filled rect of bar size in
    // the vertical band of the counter (the track and the fill are
    // both ~140 px wide; the panel backgrounds are full width, the
    // widget markers tiny).
    let banda = rettangoli_pieni(&out)
        .into_iter()
        .filter(|r| (40.0..500.0).contains(&r.width()))
        .find(|r| (r.center().y - didascalia.center().y).abs() < 12.0);
    assert!(
        banda.is_some(),
        "the progress bar paints in the fused status strip: {:?}",
        rettangoli_pieni(&out)
            .into_iter()
            .filter(|r| (40.0..500.0).contains(&r.width()))
            .collect::<Vec<_>>()
    );
    // The counter speaks Italian too (one door, T15k).
    f.set_language(Lang::It);
    let out = giro(&mut f, &ctx);
    let testi_it = testi(&out);
    contiene(&testi_it, "Elaborati: 1/2 | 50%");
}

#[test]
fn the_elapsed_time_speaks_while_the_run_is_open() {
    // The fused strip carries the elapsed time of the run LIVE: while
    // the run is open (the message still speaks "Converting"), a
    // seconds label paints next to the counter. Today nothing speaks
    // the elapsed until the summary line of a CLOSED run.
    let d = Scratch::new("trascorso");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    // The copione opens the run and never resolves it: the window
    // stays in flight, the live elapsed is the only elapsed there
    // is.
    let copione: Copione = Arc::new(
        |piano: BatchPlan, a_ui: &std::sync::mpsc::Sender<ToUi>, _ctx: &Context| {
            let Some(voce) = piano.entries.first() else {
                return;
            };
            let _ = a_ui.send(ToUi::Event(BatchEvent::Started {
                index: 0,
                total: piano.entries.len(),
                input: voce.input.clone(),
            }));
        },
    );
    let mut r = Recitato::nuovo(session, copione);
    r.gira();
    r.gira();
    r.finestra.converti(&r.ctx);
    let inizio = Instant::now();
    let out = loop {
        let out = r.gira();
        let del_passo = testi(&out);
        let trascorso = del_passo
            .iter()
            .find(|(t, _, _)| t.ends_with(" s") && t.starts_with(|c: char| c.is_ascii_digit()));
        if let Some((_, rett, _)) = trascorso {
            // The label sits in the fused strip, below the output zone.
            let destinazione = contiene(&del_passo, "Destination:");
            assert!(
                rett.top() > destinazione.top(),
                "the elapsed label sits in the fused strip ({} vs {})",
                rett.top(),
                destinazione.top()
            );
            break out;
        }
        assert!(
            inizio.elapsed() < Duration::from_secs(5),
            "no live elapsed speaks while the run is open: {:?}",
            del_passo.iter().map(|(t, _, _)| t).collect::<Vec<_>>()
        );
        std::thread::sleep(Duration::from_millis(5));
    };
    assert!(r.finestra.in_corsa(), "the run is still open");
    let _ = out;
}

#[test]
fn the_fused_strip_stays_silent_until_a_run_speaks() {
    // The probe on the real window (fase 1, 20 nov 2026) caught a
    // lone blue dot at rest: the zero-progress bar painting its
    // minimum fill with nothing to say. The law: the counter, the bar
    // and the elapsed speak about a RUN - at rest (queue loaded, no
    // run yet) the strip carries the message only.
    let d = Scratch::new("riposo");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi_passo = testi(&out);
    assert!(
        !testi_passo
            .iter()
            .any(|(t, _, _)| t.contains("Processed: 0/1")),
        "no counter speaks before a run: {:?}",
        testi_passo.iter().map(|(t, _, _)| t).collect::<Vec<_>>()
    );
    // And no bar paints in the status strip - the bottom-most ~30 px
    // of a 700 px screen (the filled rects above it are the BUTTONS
    // of the output zone: the big Convert, Choose... and Open folder
    // - the zero-progress pill is what must not be there).
    let striscia = rettangoli_pieni(&out)
        .into_iter()
        .filter(|r| (40.0..500.0).contains(&r.width()) && r.top() > 670.0)
        .collect::<Vec<_>>();
    assert!(
        striscia.is_empty(),
        "no bar speaks before a run: {striscia:?}"
    );
}

/// What a scripted worker plays for one plan: the messages it sends
/// home, in order (the `tests\azioni.rs` pattern, no engine).
type Copione = Arc<dyn Fn(BatchPlan, &std::sync::mpsc::Sender<ToUi>, &Context) + Send + Sync>;

/// The window with a scripted worker body (the `tests\azioni.rs`
/// harness, shrunk to what this suite needs).
struct Recitato {
    finestra: Finestra,
    ctx: Context,
}

impl Recitato {
    fn nuovo(session: Session, copione: Copione) -> Recitato {
        let corpo: CorpoDelWorker = Arc::new(move |rx, a_ui, ctx| {
            let copione = copione.clone();
            std::thread::spawn(move || {
                for piano in rx {
                    copione(piano, &a_ui, &ctx);
                    ctx.request_repaint();
                }
            });
        });
        Recitato {
            finestra: Finestra::con_corpo(session, ThemeId::Dark, corpo),
            ctx: {
                let ctx = Context::default();
                ctx.set_fonts(gui::fonti::definizioni());
                ctx
            },
        }
    }

    fn gira(&mut self) -> FullOutput {
        giro(&mut self.finestra, &self.ctx)
    }
}

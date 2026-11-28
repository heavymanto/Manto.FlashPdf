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

//! UX04a RED: the Single screen (REDESIGN_UI.md §6.1-§6.3): four
//! metric tiles, the pill row of the status filter with live counts,
//! and the list filtered by pill AND name. At the end of a run with
//! fallbacks the filter passes by itself to Fallback (§6.3). The
//! wizard keeps today's screen until UX05. Headless pattern of
//! `tests\finestra.rs`.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use batch::{BatchEvent, BatchPlan, ExistingFiles};
use eframe::egui::{Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use engine::EngineError;

use gui::core::{Session, SessionOptions};
use gui::finestra::{CorpoDelWorker, Finestra, ToUi};
use gui::stato::FiltroStato;
use gui::tema::ThemeId;

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

/// A scratch directory of this test only (Sacra 2: isolation).
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("gui-singola-{}-{}-{}", tag, std::process::id(), n));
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

fn finestra(session: Session) -> (Finestra, Context) {
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.scegli_layout(gui::settings::Layout::SingleScreen);
    (f, ctx)
}

/// One pass of the window, headless.
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// The visible texts of a pass.
fn solo_testi(o: &FullOutput) -> Vec<String> {
    fn visita(s: &Shape, v: &mut Vec<String>) {
        match s {
            Shape::Text(t) => v.push(t.galley.text().to_string()),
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

/// The first text shape that carries `needle`.
fn forma_testo<'a>(o: &'a FullOutput, needle: &str) -> Option<&'a eframe::egui::epaint::TextShape> {
    fn visita<'a>(s: &'a Shape, needle: &str) -> Option<&'a eframe::egui::epaint::TextShape> {
        match s {
            Shape::Text(t) if t.galley.text().contains(needle) => Some(t),
            Shape::Vec(tutte) => tutte.iter().find_map(|x| visita(x, needle)),
            _ => None,
        }
    }
    o.shapes.iter().find_map(|c| visita(&c.shape, needle))
}

/// A worker body that scripts one conversion per plan: the first
/// document converts clean, the second converts WITH a fallback
/// reason, the third fails (the census of the pill law).
fn corpo_misto(piani: Arc<Mutex<Vec<BatchPlan>>>) -> CorpoDelWorker {
    Arc::new(move |rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        let piani = piani.clone();
        std::thread::spawn(move || {
            for piano in rx {
                piani.lock().unwrap().push(piano.clone());
                for (i, _) in piano.entries.iter().enumerate() {
                    match i % 3 {
                        0 => {
                            let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                                index: i,
                                pages: 2,
                                ms: 100,
                            }));
                        }
                        1 => {
                            let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                                index: i,
                                pages: 2,
                                ms: 100,
                            }));
                        }
                        _ => {
                            let _ = a_casa.send(ToUi::Event(BatchEvent::Failed {
                                index: i,
                                error: EngineError::Io("the disk is full".to_owned()),
                            }));
                        }
                    }
                    ctx.request_repaint();
                }
                // The report closes the run: the middle row carries
                // the fallback reason the auto-filter law reads.
                let righe = piano
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, voce)| report_row(&voce.input, i % 3 == 1))
                    .collect();
                let _ = a_casa.send(ToUi::Report(batch::BatchReport {
                    rows: righe,
                    merged: None,
                }));
                ctx.request_repaint();
            }
        });
    })
}

#[test]
fn the_metric_tiles_speak_at_rest() {
    // §6.2: four tiles - Documents, Converted, Elapsed, Avg per
    // document - with the values that exist and "—" where nothing
    // applies yet.
    let (mut f, ctx) = finestra(Session::new(options()));
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for etichetta in ["Documents", "Converted", "Elapsed", "Avg per document"] {
        assert!(
            testi.iter().any(|t| t == etichetta),
            "the tile {etichetta:?} is painted: {testi:?}"
        );
    }
    // At rest the run tiles speak the em dash (§6.2: "Prima della
    // conversione mostrano — dove non applicabile").
    assert!(
        testi.iter().any(|t| t == "—"),
        "the not-applicable tiles speak the em dash: {testi:?}"
    );
    // The Documents tile carries the real count of the empty list.
    assert!(
        testi.iter().any(|t| t.contains("0")),
        "the documents count speaks zero: {testi:?}"
    );
}

#[test]
fn the_pills_carry_the_live_counts_and_filter_the_list() {
    // §6.3: the toolbar carries the five pills with their counts; the
    // active one filters the table (with the name filter on top of
    // it). Fallback is a Done row that carries a reason.
    let d = Scratch::new("pills");
    let mut session = Session::new(options());
    let percorsi: Vec<_> = ["a.docx", "b.docx", "c.docx", "d.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    session.add_paths(&percorsi).expect("the add plans");
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 2,
        ms: 10,
    });
    session.apply(BatchEvent::Converted {
        index: 1,
        pages: 2,
        ms: 10,
    });
    // b.docx carries a fallback reason (a Done row that speaks one).
    session.apply_report(&batch::BatchReport {
        rows: vec![
            report_row(&percorsi[0], false),
            report_row(&percorsi[1], true),
            report_row(&percorsi[2], false),
            report_row(&percorsi[3], false),
        ],
        merged: None,
    });
    session.apply(BatchEvent::Failed {
        index: 3,
        error: EngineError::Io("boom".to_owned()),
    });

    let (mut f, ctx) = finestra(session);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    // The five pills with their counts.
    for pill in ["All 4", "Done 1", "Fallback 1", "Queued 1", "Failed 1"] {
        assert!(
            testi.iter().any(|t| t.contains(pill)),
            "the pill {pill:?} is painted: {testi:?}"
        );
    }
    // All the rows are painted under All.
    for nome in ["a.docx", "b.docx", "c.docx", "d.docx"] {
        assert!(
            testi.iter().any(|t| t.contains(nome)),
            "the row {nome:?} is painted under All: {testi:?}"
        );
    }
    // The Fallback pill speaks only the row that carries a reason.
    // The rows speak as EXACT galleys: the status line legitimately
    // cites the failed name.
    f.imposta_filtro_stato(FiltroStato::Fallback);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t == "b.docx"),
        "the fallback row stays: {testi:?}"
    );
    for nome in ["a.docx", "c.docx", "d.docx"] {
        assert!(
            !testi.iter().any(|t| t == nome),
            "the row {nome:?} left the Fallback view: {testi:?}"
        );
    }
    // Done speaks only the clean conversions (c.docx is still
    // queued - it belongs to the Queued pill).
    f.imposta_filtro_stato(FiltroStato::Done);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(testi.iter().any(|t| t == "a.docx"), "{testi:?}");
    assert!(
        !testi.iter().any(|t| t == "b.docx"),
        "the fallback row is not Done: {testi:?}"
    );
    assert!(
        !testi.iter().any(|t| t == "c.docx"),
        "the queued row is not Done: {testi:?}"
    );
    assert!(
        !testi.iter().any(|t| t == "d.docx"),
        "the failed row is not Done: {testi:?}"
    );
    // Queued speaks what the run has not touched.
    f.imposta_filtro_stato(FiltroStato::Queued);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t == "c.docx"),
        "the untouched row stays under Queued: {testi:?}"
    );
    assert!(
        !testi.iter().any(|t| t == "a.docx"),
        "the converted row left the Queued view: {testi:?}"
    );
}

/// One report row: the input, the pages and the optional fallback
/// decision (a Done row that speaks a reason).
fn report_row(percorso: &std::path::Path, motivo: bool) -> batch::FileReport {
    batch::FileReport {
        input: percorso.to_path_buf(),
        status: batch::FileStatus::Converted { pages: 2, ms: 10 },
        decision: if motivo {
            engine::FallbackDecision::Fallback(vec![engine::FallbackReason {
                feature: docx_model::Feature::Table,
                location: "body[0]".to_owned(),
            }])
        } else {
            engine::FallbackDecision::Convert
        },
    }
}

#[test]
fn the_filter_passes_to_fallback_by_itself_at_the_end() {
    // §6.3: "A fine conversione il filtro passa automaticamente a
    // Fallback se ci sono fallback (altrimenti resta All)". The
    // scripted worker converts three documents, the middle one with
    // a fallback reason.
    let d = Scratch::new("auto");
    let piani: Arc<Mutex<Vec<BatchPlan>>> = Arc::new(Mutex::new(Vec::new()));
    let corpo = corpo_misto(piani.clone());
    let mut session = Session::new(options());
    let percorsi: Vec<_> = ["a.docx", "b.docx", "c.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    session.add_paths(&percorsi).expect("the add plans");
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo);
    f.scegli_layout(gui::settings::Layout::SingleScreen);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    f.converti(&ctx);
    // Pump until the run resolves.
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < Duration::from_secs(10),
            "the scripted run resolved"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    // The filter moved by itself: the Fallback pill is the ACTIVE
    // one - the fallback row is painted and the clean ones are not
    // (exact galleys: the status line cites the failed name).
    assert!(
        testi.iter().any(|t| t == "b.docx"),
        "the fallback row is painted under the automatic filter: {testi:?}"
    );
    assert!(
        !testi.iter().any(|t| t == "a.docx"),
        "the clean row left the automatic Fallback view: {testi:?}"
    );
}

// --- UX04b: the Output panel (§5.2/§6.4) and the bottom bar (§6.5) ---

#[test]
fn the_output_panel_speaks_on_the_right() {
    // §5.2: the card carries the mode choice (two selectable cards
    // with their descriptions), the destination row (with the
    // same-folder value and the Choose door) and the two
    // existing-files flags with their descriptions.
    let d = Scratch::new("uscita");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&d.docx("a.docx")))
        .expect("the add plans");
    let (mut f, ctx) = finestra(session);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "Output",
        "Mode",
        "One PDF per document",
        "One merged PDF",
        "Destination",
        "Same folder as each document",
        "Choose…",
        "Existing files",
        "Overwrite existing PDFs",
        "Clear destination folder first",
    ] {
        assert!(
            testi.iter().any(|t| t == atteso),
            "the Output panel carries {atteso:?}: {testi:?}"
        );
    }
    // The descriptions speak ON HOVER only (the user's review, 28 nov
    // 2026): the static pass paints none of them.
    for assente in [
        "Keeps each file name",
        "All documents, in list order",
        "If off, files with the same name are skipped",
        "Existing PDFs are moved to the Recycle Bin",
    ] {
        assert!(
            !testi.iter().any(|t| t == assente),
            "the description {assente:?} left the static panel: {testi:?}"
        );
    }
    // The hover pass speaks them: the pointer rides the overwrite
    // checkbox and its tooltip answers (egui delays the tooltip, so
    // the passes carry a moving clock).
    let centro = forma_testo(&out, "Overwrite existing PDFs")
        .map(|t| {
            let rett = t.galley.mesh_bounds.translate(t.pos.to_vec2());
            rett.center()
        })
        .expect("the checkbox label is painted");
    let schermo = Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0));
    // The test speaks the wiring, not egui's timing: no delay, no
    // stillness requirement (the app keeps the honest defaults).
    ctx.style_mut(|s| {
        s.interaction.show_tooltips_only_when_still = false;
        s.interaction.tooltip_delay = 0.0;
    });
    let raw = RawInput {
        screen_rect: Some(schermo),
        time: Some(1.0),
        events: vec![eframe::egui::Event::PointerMoved(centro)],
        ..Default::default()
    };
    let _ = ctx.run(raw, |ctx| f.giro(ctx));
    // The pointer stays STILL (egui shows tooltips only when the
    // mouse is not moving) and the clock walks past the delay.
    let raw = RawInput {
        screen_rect: Some(schermo),
        time: Some(3.0),
        ..Default::default()
    };
    let out_al_passaggio = ctx.run(raw, |ctx| f.giro(ctx));
    let testi_al_passaggio = solo_testi(&out_al_passaggio);
    assert!(
        testi_al_passaggio
            .iter()
            .any(|t| t.contains("files with the same name are skipped")),
        "the overwrite description speaks on hover: {testi_al_passaggio:?}"
    );
}

#[test]
fn the_clear_flag_is_disabled_next_to_the_documents() {
    // §8.1: Clear destination folder first is disabled (gray, with
    // the info note) while the PDFs are saved next to their
    // documents; a separate destination folder re-enables it and the
    // choice sticks.
    let d = Scratch::new("clear");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&d.docx("a.docx")))
        .expect("the add plans");
    let (mut f, ctx) = finestra(session);
    let _ = giro(&mut f, &ctx);
    // The same-folder destination keeps the flag off, even when the
    // door is asked.
    f.imposta_svuota_destinazione(true);
    assert!(
        !f.svuota_destinazione(),
        "the flag refuses to stay on next to the documents"
    );
    let out = giro(&mut f, &ctx);
    assert!(
        solo_testi(&out)
            .iter()
            .any(|t| t.contains("Not available when PDFs are saved next to their documents")),
        "the disabled note speaks: {:?}",
        solo_testi(&out)
    );
    // A separate destination folder re-enables it.
    f.uscita_scelta(std::path::Path::new(r"C:\Out"));
    f.imposta_svuota_destinazione(true);
    assert!(
        f.svuota_destinazione(),
        "the flag stays on with a separate destination"
    );
    let out = giro(&mut f, &ctx);
    assert!(
        !solo_testi(&out)
            .iter()
            .any(|t| t.contains("Not available when PDFs are saved next to their documents")),
        "the disabled note left"
    );
}

#[test]
fn the_bottom_bar_speaks_the_phases() {
    // §6.5: Empty carries the engine line and a silent Convert;
    // Ready the summary and the Convert door; Done the completed
    // line with Open output folder and New batch.
    let (mut f, ctx) = finestra(Session::new(options()));
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("Ready · engine")),
        "the empty bar speaks the engine line: {testi:?}"
    );
    // Ready.
    let d = Scratch::new("barre");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&d.docx("a.docx")))
        .expect("the add plans");
    let (mut f, ctx) = finestra(session);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("1 document")),
        "the ready bar counts the list: {testi:?}"
    );
    // Done (a resolved scripted run).
    let piani: Arc<Mutex<Vec<BatchPlan>>> = Arc::new(Mutex::new(Vec::new()));
    let corpo = corpo_misto(piani.clone());
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&d.docx("a.docx")))
        .expect("the add plans");
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo);
    f.scegli_layout(gui::settings::Layout::SingleScreen);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    f.converti(&ctx);
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(inizio.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in ["Completed", "Open output folder", "New batch"] {
        assert!(
            testi.iter().any(|t| t == atteso),
            "the done bar carries {atteso:?}: {testi:?}"
        );
    }
    // New batch empties the list and the phase starts over.
    f.nuovo_batch();
    assert_eq!(f.session().rows().len(), 0, "the list is empty again");
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("Ready · engine")),
        "the empty bar is back: {testi:?}"
    );
}

#[test]
fn the_cancel_of_a_run_waits_for_the_backend() {
    // RB-3: the run cancellation is not in the backend yet - the
    // Converting bar paints the Cancel door disabled, the request is
    // open in RICHIESTE-BACKEND.md.
    let d = Scratch::new("cancel");
    let piani: Arc<Mutex<Vec<BatchPlan>>> = Arc::new(Mutex::new(Vec::new()));
    let corpo = corpo_misto(piani.clone());
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&d.docx("a.docx")))
        .expect("the add plans");
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo);
    f.scegli_layout(gui::settings::Layout::SingleScreen);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    f.converti(&ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t == "Cancel"),
        "the converting bar carries the Cancel door: {testi:?}"
    );
    // Pump the run out (the scripted body resolves quickly).
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(inizio.elapsed() < Duration::from_secs(10));
        std::thread::sleep(Duration::from_millis(5));
    }
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program.
// If not, see <https://www.gnu.org/licenses/>.

//! UX05 RED: the wizard speaks the screens of REDESIGN_UI.md §5 - one
//! step at a time over the SAME state of the Single screen. Step 1:
//! the drop zone (Empty). Step 1b: the review, list on the left and
//! the Output panel on the right (Ready). Step 2: the converting card
//! with the live counter, the four metrics and the "Just converted"
//! rows (Converting) - SKIPPED when the run resolves under the
//! threshold (the speed is the message). Step 3: the summary that
//! reuses the metric tiles (Done). The navigation bar closes every
//! step: Back, the state, the hint, the primary door. Headless
//! pattern of `tests\singola.rs`.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use batch::{BatchEvent, BatchPlan, ExistingFiles};
use eframe::egui::{Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::{CorpoDelWorker, Finestra, ToUi};
use gui::tema::ThemeId;

/// The run deadline of the pump loops: a HANG GUARD only (the scripted
/// runs resolve in milliseconds; under a loaded parallel suite the debug
/// GUI passes stretch, and a tight clock made the suite flaky - R6).
const ATTESA: Duration = Duration::from_secs(120);

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: true,
        existing: ExistingFiles::Overwrite,
    }
}

/// A scratch directory of this test only (Sacra 2: isolation).
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("gui-wizard-{}-{}-{}", tag, std::process::id(), n));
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

/// The wizard window over a session (the layout default is the
/// wizard; no switch, no toast).
fn finestra(session: Session) -> (Finestra, Context) {
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    (Finestra::nuova(session, ThemeId::Dark), ctx)
}

/// One pass of the window, headless.
fn giro(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// One pass of the window on the MOCKUP screen (1280x800).
fn giro_largo(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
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

/// A worker body that resolves the whole plan at once (a FAST run):
/// every document converts, the middle one carries a fallback reason.
fn corpo_veloce(piani: Arc<Mutex<Vec<BatchPlan>>>) -> CorpoDelWorker {
    Arc::new(move |rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        let piani = piani.clone();
        std::thread::spawn(move || {
            for piano in rx {
                piani.lock().unwrap().push(piano.clone());
                for (i, _) in piano.entries.iter().enumerate() {
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 2,
                        ms: 100,
                    }));
                }
                let righe = piano
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, voce)| report_row(&voce.input, i % 2 == 1))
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

/// A worker body that converts the first two documents of the plan
/// and then WAITS for the release flag before closing the run with
/// the report: the window stays in flight (step 2 on screen) for as
/// long as the test needs it.
fn corpo_in_sospeso(rilascio: Arc<AtomicBool>) -> CorpoDelWorker {
    Arc::new(move |rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        let rilascio = rilascio.clone();
        std::thread::spawn(move || {
            for piano in rx {
                for (i, _voce) in piano.entries.iter().enumerate().take(2) {
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 2,
                        ms: 40,
                    }));
                    ctx.request_repaint();
                }
                let _ = a_casa.send(ToUi::Event(BatchEvent::Started {
                    index: 2,
                    total: piano.entries.len(),
                    input: piano.entries[2].input.clone(),
                }));
                ctx.request_repaint();
                while !rilascio.load(Ordering::SeqCst) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                let righe = piano
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, voce)| report_row(&voce.input, i % 2 == 1))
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
fn the_first_step_paints_the_drop_zone() {
    // §5.1: with no documents the whole content is the drop zone -
    // the dashed card that invites the drop, its two doors and the
    // subfolders checkbox. The navigation bar speaks the state
    // ("Ready · engine <version>"), the hint ("Add documents to
    // continue") and keeps Back and Next disabled. The input row of
    // the Single screen does not live here.
    let (mut f, ctx) = finestra(Session::new(options()));
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "Drop Word documents here",
        "Single files or whole folders",
        "Add documents",
        "Add folder",
        "Include subfolders when adding a folder",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the drop zone carries {atteso:?}: {testi:?}"
        );
    }
    assert!(
        testi.iter().any(|t| t.contains("Ready · engine")),
        "the bar speaks the engine line: {testi:?}"
    );
    // The input row belongs to the Single screen only (§6.1): no
    // filter field, no refresh door in the wizard's first step.
    assert!(
        !testi.iter().any(|t| t.contains("Filter by name")),
        "no filter field in the first step: {testi:?}"
    );
    // C1 (CLAUDE 14:17): the empty first step paints NO Back door
    // («le porte che non fanno niente sono rumore») - only the
    // quiet Next remains.
    assert!(
        testi.iter().any(|t| t == "Next"),
        "the empty first step paints the quiet Next door: {testi:?}"
    );
    assert!(
        !testi.iter().any(|t| t == "Back"),
        "the empty first step carries no Back door (C1): {testi:?}"
    );
    // And no Convert door: with nothing to convert the primary stays
    // quiet (§5.1).
    assert!(
        !testi
            .iter()
            .any(|t| t.contains("Convert") && !t.contains("MantoFlashPdf")),
        "no Convert door before the documents: {testi:?}"
    );
}

#[test]
fn the_documents_move_the_wizard_to_the_review() {
    // §5.2: with documents aboard the content becomes the review -
    // the list card on the left (its header with the count, the
    // filter field, Add more, the refresh and Clear all; the table
    // Document/Folder/Size with the remove door per row; the drop
    // note at its foot) and the Output panel on the right. The
    // navigation bar speaks the summary and the primary Convert
    // door with its count.
    let d = Scratch::new("review");
    let alpha = d.docx("alpha.docx");
    let beta = d.docx("beta.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha, beta]).expect("the add plans");
    let (mut f, ctx) = finestra(session);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "2 documents",
        "Document",
        "Size",
        "alpha.docx",
        "beta.docx",
        "Filter by name",
        "Add more",
        "Clear all",
        "Drop more files or folders anywhere in this window",
        "Output",
        "One PDF per document",
        "One merged PDF",
        "Overwrite existing PDFs",
        "Back",
        "Convert 2 documents",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the review carries {atteso:?}: {testi:?}"
        );
    }
    // The remove door per row: a painted stroke × (§4.11 - no text
    // glyph anymore). The icons speak PathShape: a cross is two
    // 2-point paths, both diagonals of 4-16 px.
    let croci = out
        .shapes
        .iter()
        .filter(|c| c.clip_rect.top() > 150.0)
        .map(|c| {
            fn contatore(s: &Shape) -> usize {
                match s {
                    Shape::Path(percorso) => {
                        if percorso.points.len() == 2 {
                            let (a, b) = (percorso.points[0], percorso.points[1]);
                            let largo = (a.x - b.x).abs();
                            let alto = (a.y - b.y).abs();
                            if (4.0..16.0).contains(&largo) && (4.0..16.0).contains(&alto) {
                                return 1;
                            }
                        }
                        0
                    }
                    Shape::Vec(tutte) => tutte.iter().map(contatore).sum(),
                    _ => 0,
                }
            }
            contatore(&c.shape)
        })
        .sum::<usize>();
    assert!(
        croci >= 4,
        "every row carries its painted remove cross ({croci} strokes): {testi:?}"
    );
    // The size of a seed speaks (11 bytes of placeholder).
    assert!(
        testi.iter().any(|t| t.contains("11 bytes")),
        "the size column speaks the bytes: {testi:?}"
    );
}

#[test]
fn the_remove_door_takes_the_row_out_of_the_list() {
    // §5.2: the × of a row removes it from the list (and from the
    // plan). The removal survives a refresh: the file left the
    // input, not just the view.
    let d = Scratch::new("remove");
    let percorsi: Vec<_> = ["a.docx", "b.docx", "c.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let (mut f, ctx) = finestra(session);
    let _ = giro(&mut f, &ctx);
    f.rimuovi_documento(1);
    let righe = f.session().rows();
    assert_eq!(righe.len(), 2, "the row left the list");
    assert!(
        righe.iter().all(|r| r.name != "b.docx"),
        "the middle row is the one that left"
    );
    assert_eq!(
        f.session().plan().expect("the plan lives").entries.len(),
        2,
        "the plan follows the list"
    );
    // The removal survives a refresh.
    f.aggiorna();
    assert_eq!(
        f.session().rows().len(),
        2,
        "the removed file does not come back with the refresh"
    );
    // The paint follows: two rows, two remove doors.
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t == "2 documents"),
        "the header speaks the new count: {testi:?}"
    );
    assert!(
        !testi.iter().any(|t| t.contains("b.docx")),
        "the removed name left the screen: {testi:?}"
    );
}

#[test]
fn the_converting_step_paints_the_progress_card() {
    // §5.3: while a run is open (and past the skip threshold) the
    // content is the progress card - the Converting label, the big
    // mono counter with the total, the percentage, the four metrics
    // (Elapsed, Remaining, Avg per document, With fallback) - and
    // under it the "Just converted" card with the last resolved
    // rows. The navigation bar keeps Cancel (RB-3: disabled until
    // the backend speaks), the stopping note, the auto-advance note
    // and a disabled Next.
    let d = Scratch::new("converting");
    let percorsi: Vec<_> = ["alpha.docx", "beta.docx", "gamma.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let rilascio: Arc<AtomicBool> = Arc::new(AtomicBool::new(false));
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo_in_sospeso(rilascio.clone()));
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    // The threshold at zero: the converting screen speaks at once.
    f.imposta_soglia_passo_2(0);
    f.converti(&ctx);
    let inizio = std::time::Instant::now();
    while f.session().progress().done < 2 {
        giro(&mut f, &ctx);
        assert!(inizio.elapsed() < ATTESA, "the scripted events came home");
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(Duration::from_millis(300));
    // The mockup window (1280x800): the converting screen is taller
    // than the old 700 px test screen - the Just converted rows sat
    // below the fold.
    let out = giro_largo(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "Converting",
        " of ",
        "66%",
        "Converted",
        // The census value runs (screen 04): the number and its
        // tail speak as SEPARATE texts.
        "2",
        "/ 3",
        "Elapsed",
        "\u{2248}",
        "Avg per document",
        "worker threads",
        "With fallback",
        "0 failed",
        "Just converted",
        "alpha.docx",
        "beta.docx",
        "Cancel",
        "Stopping keeps the PDFs already written",
        "Next",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the converting step carries {atteso:?}: {testi:?}"
        );
    }
    // The run is still open: the summary has not spoken yet.
    assert!(f.in_corsa(), "the run waits for the release");
    assert!(
        !testi.iter().any(|t| t.contains("Conversion complete")),
        "no summary while the run is open: {testi:?}"
    );
    // Release: the run resolves and the wizard advances by itself.
    rilascio.store(true, Ordering::SeqCst);
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(inizio.elapsed() < ATTESA, "the scripted run resolved");
        std::thread::sleep(Duration::from_millis(2));
    }
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("Conversion complete")),
        "the wizard advanced to the summary by itself: {testi:?}"
    );
}

#[test]
fn a_fast_run_skips_the_converting_step() {
    // §5.3, "Lotti molto veloci": a run that resolves under the
    // threshold never shows the converting card - the wizard walks
    // from the review straight to the summary (the speed is the
    // message). The threshold is a constant the test can raise to
    // make the skip certain.
    let d = Scratch::new("skip");
    let percorsi: Vec<_> = ["alpha.docx", "beta.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let piani: Arc<Mutex<Vec<BatchPlan>>> = Arc::new(Mutex::new(Vec::new()));
    let corpo = corpo_veloce(piani.clone());
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    // The default threshold is the ~1 s of the spec.
    assert_eq!(
        f.soglia_passo_2(),
        1000,
        "the skip threshold defaults to the second of the spec"
    );
    // A threshold the machine cannot outrun: the skip is certain.
    f.imposta_soglia_passo_2(60_000);
    f.converti(&ctx);
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        let out = giro(&mut f, &ctx);
        let testi = solo_testi(&out);
        assert!(
            !testi.iter().any(|t| t.contains("Just converted")),
            "the converting card never speaks under the threshold: {testi:?}"
        );
        assert!(inizio.elapsed() < ATTESA, "the scripted run resolved");
        std::thread::sleep(Duration::from_millis(2));
    }
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("Conversion complete")),
        "the wizard landed on the summary: {testi:?}"
    );
}

#[test]
fn the_summary_shares_the_tiles_and_speaks_the_hero() {
    // §5.4: the summary reuses the metric tiles of the Single
    // screen (the two views must look alike) and opens with the hero
    // card: the completion line, the headline with the PDFs and the
    // time, the saved-to line and the Open output folder door. The
    // navigation bar speaks Back to list, Convert again and New
    // batch.
    let d = Scratch::new("summary");
    let percorsi: Vec<_> = ["alpha.docx", "beta.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let piani: Arc<Mutex<Vec<BatchPlan>>> = Arc::new(Mutex::new(Vec::new()));
    let corpo = corpo_veloce(piani.clone());
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    f.converti(&ctx);
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(inizio.elapsed() < ATTESA, "the scripted run resolved");
        std::thread::sleep(Duration::from_millis(2));
    }
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "Conversion complete",
        "PDFs",
        "Saved to",
        "Open output folder",
        // The census tiles of the summary (screen 05): the same four
        // of the converting screen - no Documents tile here.
        "Converted",
        "Elapsed",
        "Avg per document",
        "With fallback",
        "Back to list",
        "Convert again",
        "New batch",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the summary carries {atteso:?}: {testi:?}"
        );
    }
}

#[test]
fn back_returns_to_the_drop_zone_without_emptying() {
    // §5.2: Back from the review returns to the drop zone WITHOUT
    // touching the list; the Next door walks back to the review. The
    // list is the state, the step is the view.
    let d = Scratch::new("back");
    let alpha = d.docx("alpha.docx");
    let beta = d.docx("beta.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha, beta]).expect("the add plans");
    let (mut f, ctx) = finestra(session);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    assert!(
        solo_testi(&out).iter().any(|t| t.contains("2 documents")),
        "the review speaks first"
    );
    // Back: the drop zone again, the list intact.
    f.torna_al_passo_uno();
    assert_eq!(
        f.session().rows().len(),
        2,
        "Back never empties the list (§5.2)"
    );
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("Drop Word documents here")),
        "Back lands on the drop zone: {testi:?}"
    );
    assert!(
        !testi.iter().any(|t| t.contains("2 documents")),
        "the review left the screen: {testi:?}"
    );
    // Next: the review again, with its documents.
    f.torna_alla_revisione();
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("2 documents")),
        "Next returns to the review: {testi:?}"
    );
}

// --- UX07: the details of the summary (section 5.4) ---

/// A worker body that paints the census the cards read: two
/// documents with a Table fallback, one with a Field fallback, one
/// clean; the wall-clock times spread so the slowest speaks.
fn corpo_dettagli() -> CorpoDelWorker {
    Arc::new(move |rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        std::thread::spawn(move || {
            for piano in rx {
                for (i, _) in piano.entries.iter().enumerate() {
                    let ms = [100_u128, 500, 900, 50][i % 4];
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 1,
                        ms,
                    }));
                }
                let righe = piano
                    .entries
                    .iter()
                    .enumerate()
                    .map(|(i, voce)| {
                        let decisione = match i % 4 {
                            0 | 1 => {
                                engine::FallbackDecision::Fallback(vec![engine::FallbackReason {
                                    feature: docx_model::Feature::Table,
                                    location: "body[0]".to_owned(),
                                }])
                            }
                            2 => engine::FallbackDecision::Fallback(vec![engine::FallbackReason {
                                feature: docx_model::Feature::Field,
                                location: "p[3]".to_owned(),
                            }]),
                            _ => engine::FallbackDecision::Convert,
                        };
                        batch::FileReport {
                            input: voce.input.clone(),
                            status: batch::FileStatus::Converted {
                                pages: 1,
                                ms: [100_u128, 500, 900, 50][i % 4],
                            },
                            decision: decisione,
                        }
                    })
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

/// The window over a resolved run of `corpo_dettagli`, landed on the
/// summary. The mockup window (1280x800): the two detail cards need
/// the full height.
fn riepilogo_dettagli(tag: &str) -> (Finestra, Context) {
    let d = Scratch::new(tag);
    let percorsi: Vec<_> = ["a.docx", "b.docx", "c.docx", "d.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo_dettagli());
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let largo = |f: &mut Finestra, ctx: &Context| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
            ..Default::default()
        };
        ctx.run(raw, |ctx| f.giro(ctx))
    };
    let _ = largo(&mut f, &ctx);
    f.converti(&ctx);
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        largo(&mut f, &ctx);
        assert!(inizio.elapsed() < ATTESA, "the scripted run resolved");
        std::thread::sleep(Duration::from_millis(2));
    }
    (f, ctx)
}

#[test]
fn the_summary_groups_the_fallback_reasons_and_filters_the_list() {
    // §5.4: the Fallback reasons card groups the reasons by feature -
    // the count in warn mono, the feature, the locations in muted -
    // and the "Show <n> documents" link walks to the list filtered on
    // Fallback.
    let (mut f, ctx) = riepilogo_dettagli("fallback");
    let _ = giro_largo(&mut f, &ctx);
    let out = giro_largo(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in ["Fallback reasons", "Table", "Field", "Show 3 documents"] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the fallback card carries {atteso:?}: {testi:?}"
        );
    }
    // The groups carry their counts: Table speaks twice.
    assert!(
        testi.iter().any(|t| t == "2"),
        "the Table group counts its two documents: {testi:?}"
    );
    // The link walks to the review, filtered on the fallbacks. Voce
    // 16: the card title counts the WHOLE plan now (the filtered
    // count lives where the filter lives - the chips, or the "Show 3
    // documents" link that opened this view), so the title speaks 4
    // while the list shows only the three fallback rows.
    f.mostra_i_fallback();
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("4 documents")),
        "the review title counts the whole plan under the filter: {testi:?}"
    );
    for nome in ["a.docx", "b.docx", "c.docx"] {
        assert!(
            testi.iter().any(|t| t.contains(nome)),
            "the fallback row {nome:?} is painted: {testi:?}"
        );
    }
    assert!(
        !testi.iter().any(|t| t == "d.docx"),
        "the clean row left the filtered view: {testi:?}"
    );
}

#[test]
fn the_summary_lists_the_slowest_documents() {
    // §5.4: the Slowest documents card speaks the top of the
    // wall-clock times, the slowest first.
    let (mut f, ctx) = riepilogo_dettagli("lenti");
    let _ = giro_largo(&mut f, &ctx);
    let out = giro_largo(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("Slowest documents")),
        "the slowest card carries its title: {testi:?}"
    );
    // The list is SORTED, the slowest first (the mockup speaks a top
    // 3-5: with four documents all four show - the cap matters when
    // the batch is bigger).
    let pos = |nome: &str| testi.iter().position(|t| t == nome).unwrap_or(usize::MAX);
    assert!(
        pos("c.docx") < pos("b.docx")
            && pos("b.docx") < pos("a.docx")
            && pos("a.docx") < pos("d.docx"),
        "the slowest comes first, the fastest last: {testi:?}"
    );
    assert!(
        testi.iter().any(|t| t.contains("900.0 ms")),
        "the slowest time speaks: {testi:?}"
    );
}

// --- UX08: the refinements (section 5.2 stacking, 13 checklist) ---

/// One pass of the window on a NARROW screen, headless.
fn giro_stretto(f: &mut Finestra, ctx: &Context) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(980.0, 700.0))),
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

#[test]
fn a_narrow_window_keeps_the_panel_beside() {
    // The stacked variant is GONE (the user's verdict, 3 dic 2026: the
    // stacking was a surprise nobody understood). At the floor width
    // - 980, the narrowest the window allows - the Output panel still
    // rides BESIDE the list: its title shares the height with the
    // table header instead of landing under it.
    let d = Scratch::new("stretta");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let (mut f, ctx) = finestra(session);
    let _ = giro_stretto(&mut f, &ctx);
    let out = giro_stretto(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in ["1 document", "Document", "Output", "One PDF per document"] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the narrow review carries {atteso:?}: {testi:?}"
        );
    }
    // The stacking law: the Output title sits BELOW the table header
    // (on a wide screen they share the height, side by side).
    let mut documento = None;
    let mut uscita = None;
    fn visita(
        s: &Shape,
        documento: &mut Option<eframe::egui::Rect>,
        uscita: &mut Option<eframe::egui::Rect>,
    ) {
        match s {
            Shape::Text(t) => {
                let rett = t.galley.mesh_bounds.translate(t.pos.to_vec2());
                if t.galley.text() == "Document" && documento.is_none() {
                    *documento = Some(rett);
                }
                if t.galley.text() == "Output" && uscita.is_none() {
                    *uscita = Some(rett);
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, documento, uscita)),
            _ => {}
        }
    }
    for c in &out.shapes {
        visita(&c.shape, &mut documento, &mut uscita);
    }
    let (documento, uscita) = (
        documento.expect("the header is painted"),
        uscita.expect("the Output title is painted"),
    );
    assert!(
        uscita.top() <= documento.bottom(),
        "the Output panel stays beside the list at the floor width ({} vs {})",
        uscita.top(),
        documento.top()
    );
}

#[test]
fn the_italian_surface_carries_the_long_strings() {
    // §13: "Tutte le stringhe localizzate; con italiano/tedesco
    // nessun testo d'azione troncato". The Italian review speaks its
    // captions and a very long file name stays on the screen.
    let d = Scratch::new("italiano");
    let lungo = "Relazione_tecnica_impianto_di_produzione_versione_finale_2026.docx";
    let percorsi: Vec<_> = [lungo.to_owned(), "b.docx".to_owned()]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let (mut f, ctx) = finestra(session);
    f.scegli_lingua(gui::lang::Lang::It);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "2 documenti",
        "Documento",
        "Dimensione",
        "Filtra per nome",
        "Aggiungi altri",
        "Svuota elenco",
        "Un PDF per documento",
        "Sovrascrivi i PDF esistenti",
        "Indietro",
        "Converti 2 documenti",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the Italian review carries {atteso:?}: {testi:?}"
        );
    }
    assert!(
        testi.iter().any(|t| t.contains("Relazione_tecnica")),
        "the long name is painted: {testi:?}"
    );
}

// --- STEP 2, F4: the full wizard walk, door by door ---

/// The rect of a painted text (exact match) - the click SEAT of a
/// door (the galley rides inside the door, its center hits it).
fn rett_testo(o: &FullOutput, cercato: &str) -> Option<Rect> {
    fn visita(s: &Shape, cercato: &str, trovato: &mut Option<Rect>) {
        match s {
            Shape::Text(t) => {
                if t.galley.text() == cercato && trovato.is_none() {
                    *trovato = Some(Rect::from_min_size(t.pos, t.galley.size()));
                }
            }
            Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, cercato, trovato)),
            _ => {}
        }
    }
    let mut r = None;
    for c in &o.shapes {
        visita(&c.shape, cercato, &mut r);
    }
    r
}

/// One pass with a list of events.
fn giro_eventi(f: &mut Finestra, ctx: &Context, eventi: Vec<eframe::egui::Event>) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: eventi,
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// A full click at `pos`: the press pass, then the release.
fn click_su(f: &mut Finestra, ctx: &Context, pos: Pos2) {
    for premuto in [true, false] {
        let _ = giro_eventi(
            f,
            ctx,
            vec![
                eframe::egui::Event::PointerMoved(pos),
                eframe::egui::Event::PointerButton {
                    pos,
                    button: eframe::egui::PointerButton::Primary,
                    pressed: premuto,
                    modifiers: Default::default(),
                },
            ],
        );
    }
}

#[test]
fn the_wizard_walks_every_door_by_click() {
    // STEP 2, F4 of TEST-NRT.md: the whole wizard walk, click per
    // click - the review, the run, the summary, Back to list, Back
    // to the drop zone, Next back to the review, and New batch
    // starting over with an empty list.
    let d = Scratch::new("passeggiata");
    let percorsi: Vec<_> = ["alpha.docx", "beta.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let piani: Arc<Mutex<Vec<BatchPlan>>> = Arc::new(Mutex::new(Vec::new()));
    let corpo = corpo_veloce(piani.clone());
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    // The documents move the wizard to the review (1b); two passes
    // so the doors size and paint.
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    // 1b -> the run -> the summary (3).
    let porta =
        rett_testo(&out, "Convert 2 documents").expect("the Convert door paints on the review");
    click_su(&mut f, &ctx, porta.center());
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(inizio.elapsed() < ATTESA, "the scripted run resolved");
        std::thread::sleep(Duration::from_millis(2));
    }
    let out = giro(&mut f, &ctx);
    assert!(
        solo_testi(&out)
            .iter()
            .any(|t| t.contains("Conversion complete")),
        "the walk reached the summary"
    );
    // 3 -> Back to list -> the review (1b).
    let porta = rett_testo(&out, "Back to list").expect("the Back to list door paints");
    click_su(&mut f, &ctx, porta.center());
    let out = giro(&mut f, &ctx);
    assert!(
        rett_testo(&out, "Convert 2 documents").is_some(),
        "Back to list returned to the review"
    );
    // 1b -> Back -> the drop zone (1), the list intact.
    let porta = rett_testo(&out, "Back").expect("the Back door paints on the review");
    click_su(&mut f, &ctx, porta.center());
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("Drop Word documents here")),
        "Back returned to the drop zone: {testi:?}"
    );
    assert_eq!(f.session().rows().len(), 2, "the list survived the Back");
    // 1 -> Next -> the review again.
    let porta = rett_testo(&out, "Next").expect("the Next door paints");
    click_su(&mut f, &ctx, porta.center());
    let out = giro(&mut f, &ctx);
    assert!(
        rett_testo(&out, "Convert 2 documents").is_some(),
        "Next walked back to the review"
    );
    // 1b -> the run -> the summary, then New batch starts over.
    let porta = rett_testo(&out, "Convert 2 documents").unwrap();
    click_su(&mut f, &ctx, porta.center());
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < ATTESA,
            "the second scripted run resolved"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let out = giro(&mut f, &ctx);
    let porta = rett_testo(&out, "New batch").expect("the New batch door paints");
    click_su(&mut f, &ctx, porta.center());
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("Drop Word documents here")),
        "New batch returned to the drop zone: {testi:?}"
    );
    assert!(f.session().rows().is_empty(), "New batch emptied the list");
    assert_eq!(
        piani.lock().unwrap().len(),
        2,
        "both walked runs reached the worker"
    );
}

#[test]
fn the_review_title_counts_the_whole_plan_under_a_filter() {
    // Voce 16: the review card title counted the FILTERED rows while
    // the Convert door counted the plan - the user read «95
    // documents» on the card and «Convert 195 documents» on the door,
    // a hundred hidden rows between them and no word about it. The
    // header now speaks the whole plan (the subtitle size too); the
    // filtered count lives where the filter lives, in the chips.
    let d = Scratch::new("titolo-filtrato");
    let percorsi: Vec<_> = (0..30)
        .map(|i| d.docx(&format!("doc-{i:02}.docx")))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let (mut f, ctx) = finestra(session);
    // The name filter matches only ten of the thirty rows.
    f.imposta_filtro("doc-0");
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    // The card title counts ALL thirty (it painted ten rows).
    assert!(
        testi.iter().any(|t| t == "30 documents"),
        "the card title counts the whole plan under a filter: {testi:?}"
    );
    // The Convert door agrees - same plan, same number.
    assert!(
        testi.iter().any(|t| t.contains("Convert 30 documents")),
        "the Convert door counts the whole plan: {testi:?}"
    );
    // And the list really is filtered: only matching names paint
    // (B5 + CLAUDE's voice 22: the virtualized rows paint only what
    // the view holds - the narrowing speaks by WHAT paints, never by
    // how many off-screen rows the old world painted anyway).
    let dipinte = testi
        .iter()
        .filter(|t| t.starts_with("doc-") && t.ends_with(".docx"))
        .collect::<Vec<_>>();
    assert!(
        !dipinte.is_empty(),
        "the filtered rows still paint: {testi:?}"
    );
    assert!(
        dipinte.iter().all(|t| t.starts_with("doc-0")),
        "the filter still narrows the rows: {dipinte:?}"
    );
}

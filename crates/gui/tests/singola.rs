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
use eframe::egui::{
    Context, Event, FullOutput, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, Vec2,
};

use engine::EngineError;

use gui::core::{Session, SessionOptions};
use gui::finestra::{CorpoDelWorker, Finestra, ToUi};
use gui::stato::FiltroStato;
use gui::tema::ThemeId;

/// The run deadline of the pump loops: a HANG GUARD only (the scripted
/// runs resolve in milliseconds; under a loaded parallel suite the debug
/// GUI passes stretch, and a tight clock made the suite flaky - R6).
const ATTESA: Duration = Duration::from_secs(120);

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

    /// A separate destination folder (optionally carrying one PDF
    /// seed - the clear-destination cases).
    fn destinazione(&self, pdf: Option<&str>) -> PathBuf {
        let dir = self.root.join("dest");
        fs::create_dir_all(&dir).expect("the destination builds");
        if let Some(nome) = pdf {
            fs::write(dir.join(nome), b"pdf").expect("the seed writes");
        }
        dir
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

/// One pass carrying pointer events (the click of a door).
fn giro_con(f: &mut Finestra, ctx: &Context, eventi: Vec<Event>) -> FullOutput {
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        events: eventi,
        ..Default::default()
    };
    ctx.run(raw, |ctx| f.giro(ctx))
}

/// Clicks the painted text `etichetta` (the Filters toggle of the
/// drawer, CLAUDE's voice 21) and leaves the pointer elsewhere.
fn clicca(f: &mut Finestra, ctx: &Context, out: &FullOutput, etichetta: &str) {
    let rett = rettangolo_testo(out, etichetta).expect("il testo da cliccare e' dipinto");
    let centro = rett.center();
    giro_con(f, ctx, vec![Event::PointerMoved(centro)]);
    giro_con(
        f,
        ctx,
        vec![Event::PointerButton {
            pos: centro,
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        }],
    );
    giro_con(
        f,
        ctx,
        vec![Event::PointerButton {
            pos: centro,
            button: PointerButton::Primary,
            pressed: false,
            modifiers: Modifiers::NONE,
        }],
    );
    giro_con(f, ctx, vec![Event::PointerMoved(Pos2::new(10.0, 10.0))]);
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

/// The rect of a painted text (exact match).
fn rettangolo_testo(o: &FullOutput, cercato: &str) -> Option<Rect> {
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

#[test]
fn the_metric_tiles_follow_the_split_law() {
    // The census 06 (01/12/2026, the B1 redistribution): THREE tiles
    // divide the list width evenly, the FOURTH rides OVER the Output
    // panel - the tile row follows the same law of the row below, no
    // shift between them (the user's review: "i box sopra sembrano
    // fissi, se la griglia si allarga i box no"). On a NARROW window
    // (the panel stacks below) the row falls back to four equal
    // columns.
    let d = Scratch::new("tile-allineate");
    let percorsi: Vec<_> = ["a.docx", "b.docx"].iter().map(|n| d.docx(n)).collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let (mut f, ctx) = finestra(session);
    // The WIDE pass: the split law (the panel rides beside).
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
        ..Default::default()
    };
    let _ = ctx.run(raw.clone(), |ctx| f.giro(ctx));
    let out = ctx.run(raw, |ctx| f.giro(ctx));
    let etichette = ["Documents", "Converted", "Elapsed", "Avg per document"];
    let retti: Vec<Rect> = etichette
        .iter()
        .map(|nome| rettangolo_testo(&out, nome).expect("the tile label paints"))
        .collect();
    // The tops still align.
    for r in &retti {
        assert!(
            (r.top() - retti[0].top()).abs() < 1.5,
            "the tile tops align: {:?}",
            retti
        );
    }
    // The first THREE divide the list evenly.
    for i in 1..3 {
        let passo = retti[i].left() - retti[i - 1].left();
        let primo = retti[1].left() - retti[0].left();
        assert!(
            (passo - primo).abs() < 2.0,
            "the first three tiles are evenly spaced ({passo} vs {primo}): {:?}",
            retti
        );
    }
    // The FOURTH rides over the Output panel, past the list, and
    // stays inside the window.
    assert!(
        retti[3].left() > 950.0,
        "the fourth tile sits over the panel: {:?}",
        retti
    );
    assert!(
        retti[3].right() < 1260.0,
        "the fourth tile stays inside the window: {:?}",
        retti
    );
    // The NARROW pass: the panel stacks below and the row falls back
    // to four equal columns.
    let stretto = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(900.0, 700.0))),
        ..Default::default()
    };
    let _ = ctx.run(stretto.clone(), |ctx| f.giro(ctx));
    let out = ctx.run(stretto, |ctx| f.giro(ctx));
    let retti: Vec<Rect> = etichette
        .iter()
        .map(|nome| rettangolo_testo(&out, nome).expect("the tile label paints"))
        .collect();
    for i in 1..retti.len() {
        let passo = retti[i].left() - retti[i - 1].left();
        let primo = retti[1].left() - retti[0].left();
        assert!(
            (passo - primo).abs() < 2.0,
            "the narrow row speaks four equal columns ({passo} vs {primo}): {:?}",
            retti
        );
    }
}

#[test]
fn the_table_header_aligns_with_the_rows() {
    // The mockup table (§6.3): the header labels speak the SAME x as
    // the columns below - `add_sized` centers its widget and the
    // labels drifted right of the names (the user's review, 30 nov
    // 2026).
    let d = Scratch::new("header-allineato");
    let percorsi: Vec<_> = ["alpha.docx", "beta.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let (mut f, ctx) = finestra(session);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let header = rettangolo_testo(&out, "Document").expect("the header paints");
    let nome = rettangolo_testo(&out, "alpha.docx").expect("the row paints");
    assert!(
        (header.left() - nome.left()).abs() < 6.0,
        "the Document header sits over the names ({} vs {}): {:?} {:?}",
        header.left(),
        nome.left(),
        header,
        nome
    );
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
    // CLAUDE's voice 21: the pills live in the FILTERS DRAWER -
    // closed by default. Open it, let the animation ride.
    clicca(&mut f, &ctx, &out, "Filters");
    for _ in 0..12 {
        let _ = giro(&mut f, &ctx);
    }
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
        assert!(inizio.elapsed() < ATTESA, "the scripted run resolved");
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

#[test]
fn the_users_touch_wins_over_the_end_of_run_automations() {
    // CLAUDE's verdict, 5 dic 16:25 (the §6.3 conflict): the
    // Fallback pass and the drawer's auto-open ride together at the
    // run's end - UNLESS the user touched the Filters toggle or a
    // pill during the run. Then the user's choice wins over BOTH:
    // the pill stays where it was left, the drawer stays closed.
    let d = Scratch::new("tocco");
    let piani: Arc<Mutex<Vec<BatchPlan>>> = Arc::new(Mutex::new(Vec::new()));
    // The run is HELD until the touch lands (a gate, not a clock):
    // the scripted body would otherwise close the run before the
    // drawer opens.
    let (apri, cancello) = std::sync::mpsc::channel::<()>();
    let cancello = Arc::new(Mutex::new(cancello));
    let interno = corpo_misto(piani.clone());
    let corpo: CorpoDelWorker = Arc::new(move |rx, a_casa, ctx| {
        let (avanti, piani_trattenuti) = std::sync::mpsc::channel();
        let cancello = cancello.clone();
        std::thread::spawn(move || {
            for piano in rx {
                let _ = cancello.lock().unwrap().recv();
                let _ = avanti.send(piano);
            }
        });
        interno(piani_trattenuti, a_casa, ctx)
    });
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
    let out = giro(&mut f, &ctx);
    assert!(f.in_corsa(), "the held run is still open");
    // The touch, DURING the run: open the drawer, press the All
    // pill (a click is a touch - the filter itself does not move,
    // it already sits on All), close the drawer.
    clicca(&mut f, &ctx, &out, "Filters");
    for _ in 0..12 {
        let _ = giro(&mut f, &ctx);
    }
    let out_aperto = giro(&mut f, &ctx);
    let testi_aperti = solo_testi(&out_aperto);
    assert!(
        testi_aperti.iter().any(|t| t == "All 3"),
        "the pills ride the open drawer mid-run: {testi_aperti:?}"
    );
    clicca(&mut f, &ctx, &out_aperto, "All 3");
    clicca(&mut f, &ctx, &out_aperto, "Filters");
    for _ in 0..12 {
        let _ = giro(&mut f, &ctx);
    }
    // Release the gate and let the run resolve (the middle document
    // carries a fallback reason, the §6.3 trigger).
    let _ = apri.send(());
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(inizio.elapsed() < ATTESA, "the scripted run resolved");
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    // The drawer did NOT reopen: the pills stay hidden.
    assert!(
        !testi.iter().any(|t| t == "All 3"),
        "the touched drawer stays closed at the run's end: {testi:?}"
    );
    // The filter did NOT pass to Fallback: the All view still
    // paints the clean row (under Fallback only b.docx would stay).
    assert!(
        testi.iter().any(|t| t == "a.docx"),
        "the user's All choice survives the run's end: {testi:?}"
    );
    assert!(
        testi.iter().any(|t| t == "b.docx"),
        "the fallback row stays under the user's All: {testi:?}"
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
    // The mockup window (1280x800): the panel with the descriptions
    // and the flags fits whole; on the old 700 px test screen the
    // bottom rows sat below the scroll fold.
    let largo = |f: &mut Finestra, ctx: &Context| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
            ..Default::default()
        };
        ctx.run(raw, |ctx| f.giro(ctx))
    };
    let _ = largo(&mut f, &ctx);
    let out = largo(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "Output",
        "Mode",
        "One PDF per document",
        "Keeps each file name",
        "One merged PDF",
        "All documents, in list order",
        "Destination",
        "Same folder as each document",
        "Choose…",
        "Existing files",
        "Overwrite existing PDFs",
        "If off, files with the same name are skipped",
        "Clear destination folder first",
        // CLAUDE's voice 20: the subfolders flag rides the toolbar.
        "Include subfolders",
        // §8.1/light-07: next to the documents the DESCRIPTION gives
        // way to the info note (the oracle follows the mockup).
        "Not available when PDFs are saved next to their documents.",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the Output panel carries {atteso:?}: {testi:?}"
        );
    }
    // The separate destination brings the description BACK (the
    // options speak in their cases - the user's review, 29 nov 2026).
    let destinazione = d.destinazione(Some("vecchio.pdf"));
    f.uscita_scelta(&destinazione);
    let out = largo(&mut f, &ctx);
    let testi = solo_testi(&out);
    let descrizione = testi
        .iter()
        .any(|t| t.contains("Old PDFs go to the Recycle Bin"));
    assert!(
        descrizione,
        "a separate destination speaks the clear description: {testi:?}"
    );
    assert!(
        !testi.iter().any(|t| t.contains("Not available when")),
        "the note leaves when the flag can speak: {testi:?}"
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
    // The mockup window: the note at the bottom of the panel needs
    // the full height (the 700 px screen scrolled it under the
    // fold).
    let largo = |f: &mut Finestra, ctx: &Context| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 800.0))),
            ..Default::default()
        };
        ctx.run(raw, |ctx| f.giro(ctx))
    };
    let out = largo(&mut f, &ctx);
    assert!(
        solo_testi(&out)
            .iter()
            .any(|t| t.contains("Not available when PDFs")),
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
            .any(|t| t.contains("Not available when PDFs")),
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
        assert!(inizio.elapsed() < ATTESA);
        std::thread::sleep(Duration::from_millis(5));
    }
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "Completed",
        "Open output folder",
        "New batch",
        "Convert again",
        "Export report",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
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
    // The run is HELD until the door is seen (a gate, not a clock):
    // the scripted body would otherwise close the run before the
    // first pass paints the Converting bar.
    let (apri, cancello) = std::sync::mpsc::channel::<()>();
    let cancello = Arc::new(Mutex::new(cancello));
    let interno = corpo_misto(piani.clone());
    let corpo: CorpoDelWorker = Arc::new(move |rx, a_casa, ctx| {
        let (avanti, piani_trattenuti) = std::sync::mpsc::channel();
        let cancello = cancello.clone();
        std::thread::spawn(move || {
            for piano in rx {
                let _ = cancello.lock().unwrap().recv();
                let _ = avanti.send(piano);
            }
        });
        interno(piani_trattenuti, a_casa, ctx)
    });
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
    let _ = apri.send(());
    // Pump the run out (the scripted body resolves quickly).
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(inizio.elapsed() < ATTESA);
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn the_filters_drawer_hides_the_pills_until_clicked() {
    // CLAUDE's voice 21 (the user: «sempre su 2 livelli ma a
    // scomparsa... cosi' e' pulito»): the pills live in a drawer
    // under the actions, CLOSED by default; the Filters toggle opens
    // it (animated, the table slides); the search and the toggle
    // ride the first row. The old voce 15 overlap (the pills sliding
    // under the field) is dead by structure - the rows separate
    // them - but the guard stays.
    let d = Scratch::new("cassetto");
    let mut session = Session::new(options());
    let percorsi: Vec<_> = ["a.docx", "b.docx", "c.docx", "d.docx"]
        .iter()
        .map(|n| d.docx(n))
        .collect();
    session.add_paths(&percorsi).expect("the add plans");
    let (mut f, ctx) = finestra(session);
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    // Closed at rest: the toggle speaks, the pills do not.
    assert!(
        testi.iter().any(|t| t == "Filters"),
        "the Filters toggle is painted: {testi:?}"
    );
    assert!(
        !testi.iter().any(|t| t == "Queued 4"),
        "the pills hide at rest: {testi:?}"
    );
    // The click opens the drawer; the animation rides its frames.
    clicca(&mut f, &ctx, &out, "Filters");
    for _ in 0..12 {
        let _ = giro(&mut f, &ctx);
    }
    let out_aperto = giro(&mut f, &ctx);
    let testi_aperti = solo_testi(&out_aperto);
    for pill in ["All 4", "Done 0", "Queued 4"] {
        assert!(
            testi_aperti.iter().any(|t| t == pill),
            "the pill {pill:?} rides the open drawer: {testi_aperti:?}"
        );
    }
    // The voce 15 guard, alive in the drawer: the last pill never
    // slides under the search placeholder.
    let ultima_pillola =
        rettangolo_testo(&out_aperto, "Queued 4").expect("the queued pill is painted");
    let segnaposto = rettangolo_testo(&out_aperto, "Filter by name\u{2026}")
        .or_else(|| rettangolo_testo(&out_aperto, "Filtra per nome\u{2026}"))
        .expect("the search placeholder is painted");
    assert!(
        !segnaposto.intersects(ultima_pillola),
        "the search field and the last pill never overlap (placeholder {:?}, pill {:?})",
        segnaposto,
        ultima_pillola
    );
    // The second click closes the drawer: the pills leave.
    clicca(&mut f, &ctx, &out_aperto, "Filters");
    for _ in 0..12 {
        let _ = giro(&mut f, &ctx);
    }
    let out_chiuso = giro(&mut f, &ctx);
    assert!(
        !solo_testi(&out_chiuso).iter().any(|t| t == "Queued 4"),
        "the pills left with the closed drawer"
    );
}

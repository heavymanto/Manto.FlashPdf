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

//! T15r RED: the actions of the egui shell (series T15p-T15t). The
//! window gains the composition surface - the action row, the output
//! panel, the messages - and the worker marshalling: an injected
//! body serves the plans on a thread of its own, the events travel
//! through the `ToUi` channel and the drain at the head of every
//! `giro` folds them into the session. Headless pattern of
//! `tests\finestra.rs` (`ctx.run`, no desktop): the worker body is
//! SCRIPTED here (the `con_corpo` test door) - no engine, no real
//! conversion, the laws under test are the shell's. The real engine
//! closes the series in the bench lane below.
//! RED: the doors and `ToUi` do not exist yet (E0432/E0599).

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use batch::{BatchEvent, BatchPlan, BatchReport, ExistingFiles, FileReport, FileStatus};
use eframe::egui::{Context, FullOutput, Pos2, RawInput, Rect, Vec2};
use engine::FallbackDecision;

use gui::core::{OutputChoice, RowStatus, Session, SessionOptions};
use gui::finestra::{CorpoDelWorker, Finestra, ToUi};
use gui::lang::Lang;
use gui::tema::ThemeId;
use gui::texts::Catalog;

/// The run deadline of the pump loops: a HANG GUARD only (the scripted
/// runs resolve in milliseconds; under a loaded parallel suite the debug
/// GUI passes stretch, and a tight clock made the suite flaky - R6).
const ATTESA_MS: u64 = 120_000;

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
        let root = std::env::temp_dir().join(format!("gui-azioni-{tag}-{}", std::process::id()));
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

fn solo_testi(o: &FullOutput) -> Vec<String> {
    fn visita(s: &eframe::egui::Shape, v: &mut Vec<String>) {
        match s {
            eframe::egui::Shape::Text(t) => v.push(t.galley.text().to_string()),
            eframe::egui::Shape::Vec(tutte) => tutte.iter().for_each(|x| visita(x, v)),
            _ => {}
        }
    }
    let mut v = Vec::new();
    for c in &o.shapes {
        visita(&c.shape, &mut v);
    }
    v
}

/// What a scripted worker plays for one plan: the messages it sends
/// home, in order (the events, then the report or the failure).
type Copione = Arc<dyn Fn(BatchPlan, &std::sync::mpsc::Sender<ToUi>, &Context) + Send + Sync>;

/// The window with a scripted worker body: no engine, the body only
/// records the plans it was asked to run and plays the copione the
/// test wrote (the marshalling laws, not the conversion).
struct Recitato {
    finestra: Finestra,
    ctx: Context,
    piani: Arc<Mutex<Vec<BatchPlan>>>,
}

impl Recitato {
    fn nuovo(session: Session, copione: Copione) -> Recitato {
        let piani: Arc<Mutex<Vec<BatchPlan>>> = Arc::new(Mutex::new(Vec::new()));
        let visti = piani.clone();
        let corpo: CorpoDelWorker = Arc::new(move |rx, a_ui, ctx| {
            // The outer closure is `Fn`: the thread takes its own
            // clones, so the body can serve more than one spawn.
            let visti = visti.clone();
            let copione = copione.clone();
            std::thread::spawn(move || {
                for piano in rx {
                    visti.lock().unwrap().push(piano.clone());
                    copione(piano, &a_ui, &ctx);
                    ctx.request_repaint();
                }
            });
        });
        Recitato {
            finestra: Finestra::con_corpo(session, ThemeId::Dark, corpo),
            ctx: {
                // UX01: the Convert door always wears its bolt in the
                // icon family - the definitions must be installed
                // BEFORE the first pass (the `informazione.rs`
                // pattern: `set_fonts` outside a pass binds at the
                // next `begin_pass`).
                let ctx = Context::default();
                ctx.set_fonts(gui::fonti::definizioni());
                ctx
            },
            piani,
        }
    }

    fn gira(&mut self) -> FullOutput {
        giro(&mut self.finestra, &self.ctx)
    }

    /// Pumps `giro` until the run resolves (the events arrive from
    /// the worker thread; the repaint request is what would wake a
    /// real window - here the test pumps). No extra pass at the end:
    /// a pass CONSUMES the outstanding repaint request, and the
    /// repaint law is read right after the loop.
    fn aspetta_fine(&mut self, ms_max: u64) {
        let inizio = Instant::now();
        while self.finestra.in_corsa() {
            self.gira();
            assert!(
                inizio.elapsed().as_millis() as u64 <= ms_max,
                "the run did not resolve in {ms_max} ms"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// The copione of a clean separate run: every entry starts and
/// converts, then the report closes it (with a fallback reason for
/// the last row, the part the events do not carry).
fn corsa_pulita(input: &[PathBuf]) -> Copione {
    let input = input.to_vec();
    Arc::new(move |piano: BatchPlan, a_ui, ctx| {
        let totale = piano.entries.len();
        for (indice, voce) in piano.entries.iter().enumerate() {
            let _ = a_ui.send(ToUi::Event(BatchEvent::Started {
                index: indice,
                total: totale,
                input: voce.input.clone(),
            }));
            ctx.request_repaint();
            let _ = a_ui.send(ToUi::Event(BatchEvent::Converted {
                index: indice,
                pages: 3,
                ms: 120,
            }));
            ctx.request_repaint();
        }
        let mut rows: Vec<FileReport> = input
            .iter()
            .map(|input| FileReport {
                input: input.clone(),
                status: FileStatus::Converted { pages: 3, ms: 120 },
                decision: FallbackDecision::Convert,
            })
            .collect();
        if let Some(last) = rows.last_mut() {
            // A fallback recommendation the events do not carry: the
            // report is the only road it reaches the row through.
            last.decision = FallbackDecision::Fallback(vec![engine::FallbackReason {
                feature: docx_model::Feature::Table,
                location: "body[3]".to_owned(),
            }]);
        }
        let _ = a_ui.send(ToUi::Report(BatchReport { rows, merged: None }));
        ctx.request_repaint();
    })
}

#[test]
fn the_action_row_and_the_output_panel_speak() {
    // UX05 (§5.2): the review speaks - the list card (its header with
    // the count, the filter field, Add more and Clear all), the
    // Output panel (the mode cards, the flags, the destination with
    // its Choose door) and the navigation bar (Back and the Convert
    // door with its count). The captions come from the catalog,
    // never hardcoded.
    let d = Scratch::new("azione-row");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "1 document",
        "Filter by name",
        "Add more",
        "Clear all",
        "Document",
        "Folder",
        "Size",
        "Output",
        "One PDF per document",
        "One merged PDF",
        "Overwrite existing PDFs",
        "Destination",
        "Back",
        "Convert 1 document",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the surface carries {atteso:?}: {testi:?}"
        );
    }
    // The Italian surface speaks too (one door, T15k).
    f.set_language(Lang::It);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "1 documento",
        "Filtra per nome",
        "Aggiungi altri",
        "Svuota elenco",
        "Un PDF per documento",
        "Sovrascrivi i PDF esistenti",
        "Indietro",
        "Converti 1 documento",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the Italian surface carries {atteso:?}: {testi:?}"
        );
    }
}

#[test]
fn converti_refuses_an_empty_session_with_a_message() {
    // The convert door speaks when there is nothing to do: a typed
    // message popup, closed by its OK button. The run never starts.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    f.converti(&ctx);
    let tr = Catalog::default();
    assert_eq!(f.messaggio(), Some(tr.msg_no_documents()));
    assert!(!f.in_corsa(), "nothing started");
    giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    assert!(
        solo_testi(&out)
            .iter()
            .any(|t| t.contains("Add some .docx documents first.")),
        "the message is drawn: {:?}",
        solo_testi(&out)
    );
    f.chiudi_messaggio();
    let out = giro(&mut f, &ctx);
    assert!(
        !solo_testi(&out)
            .iter()
            .any(|t| t.contains("Add some .docx")),
        "the message leaves with OK"
    );
}

#[test]
fn converti_hands_the_plan_to_the_worker_and_the_events_come_home() {
    // The marshalling law: the convert click hands the PLAN to the
    // worker thread, the events it sends fold into the session at the
    // head of the next pass, and the report closes the run - the row
    // outcomes, the fallback reasons, the elapsed summary.
    let d = Scratch::new("marshalling");
    let alpha = d.docx("alpha.docx");
    let beta = d.docx("beta.docx");
    let mut session = Session::new(options());
    session
        .add_paths(&[alpha.clone(), beta.clone()])
        .expect("the add plans");
    let atteso = session.plan().expect("the plan").clone();

    let mut r = Recitato::nuovo(session, corsa_pulita(&[alpha.clone(), beta.clone()]));
    r.finestra.converti(&r.ctx);
    assert!(r.finestra.in_corsa(), "the run is in flight");
    assert!(
        r.finestra
            .session()
            .rows()
            .iter()
            .all(|riga| riga.status == RowStatus::Pending),
        "the run starts over every row"
    );

    r.aspetta_fine(ATTESA_MS);

    // The plan the worker received is the plan the session built.
    let piani = r.piani.lock().unwrap();
    assert_eq!(piani.len(), 1, "one plan was handed over");
    // `PlannedFile` and `OutputMode` carry no `PartialEq`: the plan is
    // compared through its Debug shape, verbatim.
    assert_eq!(
        format!("{:?}", piani[0].entries),
        format!("{:?}", atteso.entries),
        "the plan is verbatim"
    );
    assert_eq!(
        format!("{:?}", piani[0].output),
        format!("{:?}", atteso.output),
        "the output side is verbatim"
    );

    // The events folded: both rows converted, with their times.
    let righe = r.finestra.session().rows();
    assert!(righe.iter().all(|riga| riga.status == RowStatus::Done));
    assert!(righe.iter().all(|riga| riga.ms == Some(120)));

    // The report folded: the fallback reason of the last row speaks
    // (the events never carried it).
    assert_eq!(
        righe[1].reason.as_deref(),
        Some("Table@body[3]"),
        "the report carries the reasons: {:?}",
        righe[1].reason
    );

    // The run closed: the summary speaks the counts, the pages and
    // the elapsed seconds.
    let riga_stato = r.finestra.session().status_text();
    assert!(
        riga_stato.contains("2 converted") && riga_stato.contains("6 pages"),
        "the summary speaks: {riga_stato}"
    );
    assert!(
        riga_stato.contains("in ") && riga_stato.contains(" s"),
        "the elapsed speaks: {riga_stato}"
    );
    // The open-folder door points at the first output.
    assert_eq!(
        r.finestra.uscita_rivelata(),
        Some(atteso.entries[0].output.clone())
    );
}

#[test]
fn the_worker_request_wakes_the_window() {
    // The repaint law: every message home asks the context for a
    // repaint - that is what makes the live progress visible without
    // a timer (the T15q decision). The scripted worker asks; the head
    // of the next pass sees it.
    let d = Scratch::new("repaint");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&alpha))
        .expect("the add plans");
    let mut r = Recitato::nuovo(session, corsa_pulita(std::slice::from_ref(&alpha)));
    r.finestra.converti(&r.ctx);
    r.aspetta_fine(ATTESA_MS);
    assert!(
        r.ctx.has_requested_repaint(),
        "the worker asked the context for a repaint"
    );
}

#[test]
fn the_engine_failure_speaks_the_typed_message() {
    // The EngineFailed path: the worker could not build the engine,
    // the run closes, the message speaks.
    let corpo: Copione = Arc::new(|_piano, a_ui, ctx| {
        let _ = a_ui.send(ToUi::EngineFailed("the fonts are gone".to_owned()));
        ctx.request_repaint();
    });
    let d = Scratch::new("motore-morto");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut r = Recitato::nuovo(session, corpo);
    r.finestra.converti(&r.ctx);
    r.aspetta_fine(ATTESA_MS);
    assert!(!r.finestra.in_corsa(), "the run closed");
    assert!(
        r.finestra
            .messaggio()
            .is_some_and(|m| m.contains("could not start") && m.contains("the fonts are gone")),
        "the typed message speaks: {:?}",
        r.finestra.messaggio()
    );
}

#[test]
fn the_run_failure_speaks_the_typed_message() {
    // The RunFailed path: the run failed on a write, the run closes,
    // the message speaks.
    let corpo: Copione = Arc::new(|_piano, a_ui, ctx| {
        let _ = a_ui.send(ToUi::RunFailed("the disk is full".to_owned()));
        ctx.request_repaint();
    });
    let d = Scratch::new("corsa-fallita");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session.add_paths(&[alpha]).expect("the add plans");
    let mut r = Recitato::nuovo(session, corpo);
    r.finestra.converti(&r.ctx);
    r.aspetta_fine(ATTESA_MS);
    assert!(!r.finestra.in_corsa(), "the run closed");
    assert!(
        r.finestra
            .messaggio()
            .is_some_and(|m| m.contains("conversion failed") && m.contains("the disk is full")),
        "the typed message speaks: {:?}",
        r.finestra.messaggio()
    );
}

#[test]
fn a_second_run_starts_over_the_same_session() {
    // I-13: one session serves consecutive runs (a separate one, then
    // another). The rows and the counters start over; the worker is
    // the same thread (one engine, reused).
    let d = Scratch::new("doppia");
    let alpha = d.docx("alpha.docx");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&alpha))
        .expect("the add plans");
    let mut r = Recitato::nuovo(session, corsa_pulita(std::slice::from_ref(&alpha)));
    r.finestra.converti(&r.ctx);
    r.aspetta_fine(ATTESA_MS);
    assert!(r.finestra.session().rows()[0].status == RowStatus::Done);
    // The second run starts over the same plan.
    r.finestra.converti(&r.ctx);
    assert!(r.finestra.in_corsa());
    assert!(r.finestra.session().rows()[0].status == RowStatus::Pending);
    r.aspetta_fine(ATTESA_MS);
    assert_eq!(r.piani.lock().unwrap().len(), 2, "two plans, one worker");
    assert!(r.finestra.session().rows()[0].status == RowStatus::Done);
}

#[test]
fn dropped_files_become_rows_through_the_same_door() {
    // L4: a drag&drop enters from the egui dropped-files channel and
    // reaches the session through the same `aggiungi` door the dialog
    // buttons use. One scratch file, one row.
    let d = Scratch::new("drop");
    let alpha = d.docx("alpha.docx");
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let raw = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
        dropped_files: vec![eframe::egui::DroppedFile {
            path: Some(alpha.clone()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let _ = ctx.run(raw, |ctx| f.giro(ctx));
    assert_eq!(f.session().rows().len(), 1, "the dropped file joined");
    assert_eq!(f.session().rows()[0].name, "alpha.docx");
}

#[test]
fn the_filter_shapes_future_adds_and_the_refresh_catches_up() {
    // L5 (the T15d D3 law on the egui surface): typing a filter does
    // not re-scan, the status line asks for the refresh, the refresh
    // follows the filter.
    let d = Scratch::new("filtro");
    d.docx("a1.docx");
    d.docx("a2.docx");
    d.docx("c.docx");
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    f.aggiungi(std::slice::from_ref(&d.root));
    assert_eq!(f.session().rows().len(), 3);
    f.imposta_filtro("a*");
    assert_eq!(f.session().rows().len(), 3, "no re-scan before the refresh");
    assert!(
        f.session().status_text().contains("filter changed"),
        "the line asks for the refresh: {}",
        f.session().status_text()
    );
    f.aggiorna();
    assert_eq!(
        f.session().rows().len(),
        2,
        "the refresh follows the filter"
    );
    assert!(
        !f.session().status_text().contains("filter changed"),
        "the hint leaves: {}",
        f.session().status_text()
    );
    let _ = ctx;
}

#[test]
fn enter_in_a_filled_filter_confirms_as_the_refresh_button() {
    // The reviser's ask (21 Nov 2026): Enter in the filter field,
    // with text in it, evaluates as a click on the refresh button.
    // The door is headless - the paint code only forwards the key -
    // and the law is the same one the button speaks.
    let d = Scratch::new("invio-filtro");
    d.docx("a1.docx");
    d.docx("a2.docx");
    d.docx("c.docx");
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    f.aggiungi(std::slice::from_ref(&d.root));
    f.imposta_filtro("a*");
    assert_eq!(f.session().rows().len(), 3, "no re-scan before the Enter");
    f.conferma_filtro();
    assert_eq!(
        f.session().rows().len(),
        2,
        "the Enter follows the filter as the button does"
    );
}

#[test]
fn enter_in_an_empty_filter_is_silent() {
    // The other half of the ask: an empty field confirms nothing.
    // A file vanishing between the add and the Enter stays unseen -
    // only a real refresh would re-scan and see it.
    let d = Scratch::new("invio-vuoto");
    let a1 = d.docx("a1.docx");
    d.docx("c.docx");
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    f.aggiungi(std::slice::from_ref(&d.root));
    f.imposta_filtro("");
    fs::remove_file(&a1).expect("the seed vanishes");
    f.conferma_filtro();
    assert_eq!(
        f.session().rows().len(),
        2,
        "the empty Enter re-scans nothing"
    );
}

#[test]
fn an_invalid_add_speaks_a_typed_message() {
    // A path that cannot be added (it does not exist) becomes the
    // typed message of the popup, never a panic.
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let fantasma = std::env::temp_dir().join("gui-azioni-fantasma-non-esiste.docx");
    f.aggiungi(&[fantasma]);
    assert!(
        f.messaggio().is_some_and(|m| m.contains("cannot be added")),
        "the typed message speaks: {:?}",
        f.messaggio()
    );
    let _ = ctx;
}

#[test]
fn the_output_choice_and_the_skip_policy_reach_the_session() {
    // The output panel doors: the merge choice re-anchors the output
    // on a merged PDF, the separate choice re-anchors it on a
    // directory, and the skip policy reaches the current separate
    // output (the composition choice of the old shell, T15e).
    let d = Scratch::new("uscita");
    let alpha = d.docx("alpha.docx");
    let mut f = Finestra::nuova(Session::new(options()), ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    f.aggiungi(&[alpha]);
    assert!(matches!(
        f.session().output(),
        Some(OutputChoice::Separate { .. })
    ));
    f.imposta_unione(true);
    let uscita = f.session().output().cloned();
    assert!(
        matches!(uscita, Some(OutputChoice::Merge { ref file }) if file.ends_with("merged.pdf")),
        "the merge anchors on a merged.pdf: {uscita:?}"
    );
    f.imposta_unione(false);
    assert!(matches!(
        f.session().output(),
        Some(OutputChoice::Separate { .. })
    ));
    f.imposta_salta_esistenti(true);
    assert!(matches!(
        f.session().output(),
        Some(OutputChoice::Separate {
            existing: ExistingFiles::Skip,
            ..
        })
    ));
    // An explicit choice (the dialog door) overrides both.
    let scelta = d.root.join("scelta");
    fs::create_dir_all(&scelta).expect("the directory builds");
    f.uscita_scelta(&scelta);
    assert!(matches!(
        f.session().output(),
        Some(OutputChoice::Separate { dir, .. }) if *dir == scelta
    ));
    let _ = ctx;
}

// --- STEP 2, F1: the plain run, end to end, REAL files on disk ---

/// A real minimal .docx (the ADR-0003 pattern of the engine L1
/// tests): a three-part zip - the content types, the package rels,
/// one A4 document with a paragraph - so the REAL engine has a true
/// document to convert. No rFonts: the engine falls to its default
/// face.
fn docx_reale(percorso: &std::path::Path, testo: &str) -> PathBuf {
    use std::io::Write as _;
    let tipi = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#;
    let rels = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let documento = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
            r#"<w:body><w:p><w:r><w:rPr><w:rFonts w:ascii="Arial" w:hAnsi="Arial"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr><w:t xml:space="preserve">{testo}</w:t></w:r></w:p>"#,
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
            r#"</w:body></w:document>"#,
        ),
        testo = testo
    );
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opzioni = zip::write::SimpleFileOptions::default();
    for (nome, dati) in [
        ("[Content_Types].xml", tipi.as_bytes()),
        ("_rels/.rels", rels.as_bytes()),
        ("word/document.xml", documento.as_bytes()),
    ] {
        writer.start_file(nome, opzioni).expect("start_file");
        writer.write_all(dati).expect("write entry");
    }
    let byte = writer.finish().expect("finish zip").into_inner();
    fs::write(percorso, byte).expect("the real docx writes");
    percorso.to_path_buf()
}

/// The rect of a painted text (exact match) - the click SEAT of a
/// door: the galley rides inside the door, its center hits it.
fn rett_testo(o: &FullOutput, cercato: &str) -> Option<Rect> {
    fn visita(s: &eframe::egui::Shape, cercato: &str, trovato: &mut Option<Rect>) {
        match s {
            eframe::egui::Shape::Text(t) => {
                if t.galley.text() == cercato && trovato.is_none() {
                    *trovato = Some(Rect::from_min_size(t.pos, t.galley.size()));
                }
            }
            eframe::egui::Shape::Vec(tutte) => {
                tutte.iter().for_each(|x| visita(x, cercato, trovato))
            }
            _ => {}
        }
    }
    let mut r = None;
    for c in &o.shapes {
        visita(&c.shape, cercato, &mut r);
    }
    r
}

/// A full click at `pos`: the press pass, then the release.
fn click_su(f: &mut Finestra, ctx: &Context, pos: Pos2) {
    for premuto in [true, false] {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
            events: vec![
                eframe::egui::Event::PointerMoved(pos),
                eframe::egui::Event::PointerButton {
                    pos,
                    button: eframe::egui::PointerButton::Primary,
                    pressed: premuto,
                    modifiers: Default::default(),
                },
            ],
            ..Default::default()
        };
        let _ = ctx.run(raw, |ctx| f.giro(ctx));
    }
}

#[test]
fn the_plain_run_writes_real_pdfs_end_to_end() {
    // STEP 2, F1 of TEST-NRT.md: add documents, press the Convert
    // DOOR (the click, not the method), the REAL engine runs on the
    // worker thread, the summary speaks - and the PDFs are on disk
    // in the destination. No clear flag: an old PDF waiting in the
    // destination stays exactly where it is.
    let d = Scratch::new("f1-reale");
    let percorsi = [
        docx_reale(&d.root.join("primo.docx"), "The first real document"),
        docx_reale(&d.root.join("secondo.docx"), "The second real document"),
    ];
    let uscita = d.root.join("uscita");
    fs::create_dir_all(&uscita).expect("the destination builds");
    fs::write(uscita.join("vecchio.pdf"), b"old").expect("the old pdf writes");
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    session.set_output(OutputChoice::Separate {
        dir: uscita.clone(),
        existing: ExistingFiles::Overwrite,
    });
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    // The review carries the Convert door; an egui window sizes on
    // the first pass and paints from the second.
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let porta =
        rett_testo(&out, "Convert 2 documents").expect("the Convert door paints on the review");
    click_su(&mut f, &ctx, porta.center());
    assert!(f.in_corsa(), "the run starts from the door click");
    let inizio = Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < Duration::from_secs(120),
            "the real run resolved"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi.iter().any(|t| t.contains("Conversion complete")),
        "the summary speaks: {testi:?}"
    );
    for riga in f.session().rows() {
        assert!(riga.status == RowStatus::Done, "the row resolved: {riga:?}");
    }
    for nome in ["primo.pdf", "secondo.pdf"] {
        let pdf = uscita.join(nome);
        assert!(pdf.is_file(), "the real PDF was written: {}", pdf.display());
        assert!(fs::metadata(&pdf).is_ok_and(|m| m.len() > 0));
    }
    assert!(
        uscita.join("vecchio.pdf").is_file(),
        "the no-flag run does not touch the old PDFs"
    );
}

// --- the bench lane: the real worker, a real document ---

#[cfg(feature = "bench")]
mod bench {
    use super::*;

    /// The testbench features tier (the `parity.rs` pattern).
    fn features_dir() -> PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../testbench/corpus/features")
            .canonicalize()
            .expect("the testbench features tier")
    }

    #[test]
    fn the_real_worker_converts_a_real_document() {
        // End-to-end of the shell: the REAL worker body (the engine
        // built once on the worker thread), real documents of the
        // features tier, the events coming home through the channel
        // while the passes fold them - the same road the window walks
        // at runtime, headless.
        let documenti = fs::read_dir(features_dir())
            .expect("the features tier reads")
            .filter_map(|voce| voce.ok())
            .map(|voce| voce.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("docx"))
            })
            .take(2)
            .collect::<Vec<PathBuf>>();
        assert!(!documenti.is_empty(), "the tier carries documents");
        let uscita = std::env::temp_dir().join(format!("gui-azioni-bench-{}", std::process::id()));
        fs::create_dir_all(&uscita).expect("the output directory builds");
        let mut session = Session::new(options());
        session.add_paths(&documenti).expect("the add plans");
        session.set_output(OutputChoice::Separate {
            dir: uscita.clone(),
            existing: ExistingFiles::Overwrite,
        });
        let mut f = Finestra::nuova(session, ThemeId::Dark);
        let ctx = Context::default();
        ctx.set_fonts(gui::fonti::definizioni());
        f.converti(&ctx);
        let inizio = Instant::now();
        while f.in_corsa() && inizio.elapsed().as_secs() < 60 {
            giro(&mut f, &ctx);
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(!f.in_corsa(), "the run resolved");
        let righe = f.session().rows();
        assert!(
            righe.iter().all(|riga| riga.status == RowStatus::Done),
            "every row converted: {righe:?}"
        );
        for documento in &documenti {
            let mut nome = documento
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            nome.push_str(".pdf");
            let pdf = uscita.join(nome);
            assert!(pdf.is_file(), "the PDF was written: {}", pdf.display());
            assert!(fs::metadata(&pdf).is_ok_and(|m| m.len() > 0));
        }
        // The summary line carries the elapsed seconds (T15e D10).
        assert!(
            f.session().status_text().contains("in "),
            "the elapsed speaks: {}",
            f.session().status_text()
        );
        let _ = fs::remove_dir_all(&uscita);
    }
}

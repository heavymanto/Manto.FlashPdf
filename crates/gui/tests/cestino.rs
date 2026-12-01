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

//! UX06 RED: the existing-files law (REDESIGN_UI.md section 8) grows
//! its teeth. The Clear destination folder first flag counts the
//! first-level PDFs of the chosen folder; the Convert door asks
//! BEFORE clearing (the 8.2 modal with the real count, the mono path,
//! Cancel as the safe way out); the confirmed clear moves ONLY those
//! PDFs to the Recycle Bin through the injectable mover (ADR-0020),
//! then the run starts and the summary speaks what left; a failed
//! move blocks the run. Clear all asks before emptying a list that
//! still has unconverted documents (8.3) and walks silently over a
//! completed one. Headless pattern of `tests\wizard.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use batch::{BatchEvent, ExistingFiles};
use eframe::egui::{Context, FullOutput, Pos2, RawInput, Rect, Shape, Vec2};

use gui::core::{Session, SessionOptions};
use gui::finestra::{CorpoDelWorker, Finestra, ToUi};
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
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("gui-cestino-{}-{}-{}", tag, std::process::id(), n));
        fs::create_dir_all(&root).expect("the scratch directory builds");
        Scratch { root }
    }

    fn docx(&self, name: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::write(&path, b"placeholder").expect("the seed writes");
        path
    }

    /// The destination folder with the given files (pdf, txt, a
    /// subfolder).
    fn destinazione(&self, pdf: &[&str], txt: &[&str], sub: &[&str]) -> PathBuf {
        let dir = self.root.join("dest");
        fs::create_dir_all(&dir).expect("the destination builds");
        for nome in pdf {
            fs::write(dir.join(format!("{nome}.pdf")), b"old pdf").expect("the pdf writes");
        }
        for nome in txt {
            fs::write(dir.join(format!("{nome}.txt")), b"old txt").expect("the txt writes");
        }
        for nome in sub {
            let dentro = dir.join(nome);
            fs::create_dir_all(&dentro).expect("the subfolder builds");
            fs::write(dentro.join("annidato.pdf"), b"nested pdf").expect("the nested writes");
        }
        dir
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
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

/// A worker body that resolves the whole plan at once (a fast run).
fn corpo_veloce() -> CorpoDelWorker {
    Arc::new(|rx, a_casa: std::sync::mpsc::Sender<ToUi>, ctx| {
        std::thread::spawn(move || {
            for piano in rx {
                for (i, _) in piano.entries.iter().enumerate() {
                    let _ = a_casa.send(ToUi::Event(BatchEvent::Converted {
                        index: i,
                        pages: 2,
                        ms: 10,
                    }));
                }
                let righe = piano
                    .entries
                    .iter()
                    .map(|voce| batch::FileReport {
                        input: voce.input.clone(),
                        status: batch::FileStatus::Converted { pages: 2, ms: 10 },
                        decision: engine::FallbackDecision::Convert,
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

/// The window over a session with one document anchored at the
/// scratch root and the given destination.
fn finestra_con_destinazione(session: Session, destinazione: &Path) -> (Finestra, Context) {
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let mut f = Finestra::nuova(session, ThemeId::Dark);
    f.uscita_scelta(destinazione);
    (f, ctx)
}

#[test]
fn the_count_reads_only_the_first_level_pdfs() {
    // Section 8.1: the clear acts on the *.pdf DIRECTLY in the
    // destination - never subfolders, never other types. The count
    // that feeds the popup is the same law.
    let d = Scratch::new("conteggio");
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("alpha.docx")])
        .expect("the add plans");
    let destinazione = d.destinazione(&["uno", "due"], &["tre"], &["sotto"]);
    let (mut f, ctx) = finestra_con_destinazione(session, &destinazione);
    let _ = giro(&mut f, &ctx);
    assert_eq!(
        f.pdf_nella_destinazione(),
        2,
        "only the first-level PDFs count"
    );
}

#[test]
fn the_convert_door_asks_before_clearing() {
    // Section 8.2: with PDFs in the destination the Convert door
    // opens the modal FIRST - the real count, the mono path, Cancel
    // as the safe way out - and no run starts. With nothing to move
    // the door walks straight into the run.
    let d = Scratch::new("chiede");
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("alpha.docx")])
        .expect("the add plans");
    let destinazione = d.destinazione(&["uno", "due"], &["tre"], &["sotto"]);
    let (mut f, ctx) = finestra_con_destinazione(session, &destinazione);
    let _ = giro(&mut f, &ctx);
    f.imposta_svuota_destinazione(true);
    f.converti(&ctx);
    assert!(!f.in_corsa(), "no run starts before the word");
    assert!(f.conferma_aperta(), "the modal is open");
    // An egui window sizes itself on the first pass and paints from
    // the second (the message-popup precedent): two passes.
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in [
        "Clear destination folder?",
        "2 PDF files",
        "Clear and convert",
        "Cancel",
    ] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the modal carries {atteso:?}: {testi:?}"
        );
    }
    assert!(
        testi.iter().any(|t| t.contains("dest")),
        "the modal speaks the destination path: {testi:?}"
    );
    // Cancel: the modal closes, nothing started, nothing moved.
    f.annulla_conferma();
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        !testi
            .iter()
            .any(|t| t.contains("Clear destination folder?")),
        "the modal left: {testi:?}"
    );
    assert!(!f.in_corsa(), "still no run");
    assert!(destinazione.join("uno.pdf").exists(), "nothing moved");

    // An empty destination walks straight into the run.
    let vuota = d.root.join("vuota");
    fs::create_dir_all(&vuota).expect("the empty destination builds");
    // A destination without documents anchors nothing: the door
    // refuses on the empty list first, so feed it one.
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("beta.docx")])
        .expect("the add plans");
    let (mut f, ctx) = finestra_con_destinazione(session, &vuota);
    let _ = giro(&mut f, &ctx);
    f.imposta_svuota_destinazione(true);
    f.converti(&ctx);
    assert!(f.in_corsa(), "an empty destination starts the run at once");
    assert!(!f.conferma_aperta(), "no modal for nothing to move");
}

#[test]
fn the_confirmed_clear_moves_the_pdfs_and_the_summary_speaks_it() {
    // The Clear and convert door moves ONLY the first-level PDFs
    // through the injectable mover (ADR-0020: the production body
    // calls the trash crate, the test scripts one - no real Recycle
    // Bin in the fast lane), the run starts, and the summary hero
    // speaks what left.
    let d = Scratch::new("conferma");
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("alpha.docx")])
        .expect("the add plans");
    let destinazione = d.destinazione(&["uno", "due"], &["tre"], &["sotto"]);
    let (mut f, ctx) = finestra_con_destinazione(session, &destinazione);
    let _ = giro(&mut f, &ctx);
    // The scripted mover records what it is asked to move and takes
    // the files away (the scratch dies with the test).
    let spostati: Arc<Mutex<Vec<PathBuf>>> = Arc::new(Mutex::new(Vec::new()));
    let registro = spostati.clone();
    f.con_spostatore(Arc::new(move |percorso: &Path| {
        registro.lock().unwrap().push(percorso.to_path_buf());
        fs::remove_file(percorso).map_err(|e| e.to_string())
    }));
    f.imposta_svuota_destinazione(true);
    f.converti(&ctx);
    assert!(f.conferma_aperta(), "the modal waits");
    f.conferma_svuotamento(&ctx);
    // The move runs on its OWN thread now (census 10): pump the
    // passes until it folds home, then the run starts.
    let inizio = std::time::Instant::now();
    while f.in_spostamento() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < Duration::from_secs(10),
            "the scripted move resolved"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(f.in_corsa(), "the run starts after the word");
    // Only the two first-level PDFs left; the txt and the subfolder
    // stay.
    let spostati = spostati.lock().unwrap().clone();
    assert_eq!(spostati.len(), 2, "only the PDFs move: {spostati:?}");
    assert!(
        spostati
            .iter()
            .all(|p| p.extension().is_some_and(|e| e == "pdf")),
        "no txt, no subfolder: {spostati:?}"
    );
    assert!(destinazione.join("tre.txt").exists(), "the txt stays");
    assert!(
        destinazione.join("sotto").join("annidato.pdf").exists(),
        "the subfolder stays"
    );
    // The run resolves and the summary speaks the bin line.
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < Duration::from_secs(10),
            "the scripted run resolved"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    assert!(
        testi
            .iter()
            .any(|t| t.contains("2 old PDFs moved to the Recycle Bin")),
        "the summary speaks what left: {testi:?}"
    );
}

#[test]
fn a_failed_move_blocks_the_run() {
    // Section 8.1: "Se fallisce, non avviare la conversione e mostra
    // l'errore." The mover refuses, the modal closes, the typed
    // message speaks, no run starts.
    let d = Scratch::new("rifiuta");
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("alpha.docx")])
        .expect("the add plans");
    let destinazione = d.destinazione(&["uno"], &[], &[]);
    let (mut f, ctx) = finestra_con_destinazione(session, &destinazione);
    let _ = giro(&mut f, &ctx);
    f.con_spostatore(Arc::new(|_percorso: &Path| {
        Err("the disk is full".to_owned())
    }));
    f.imposta_svuota_destinazione(true);
    f.converti(&ctx);
    assert!(f.conferma_aperta(), "the modal waits");
    f.conferma_svuotamento(&ctx);
    // The move runs on its OWN thread now (census 10): pump the
    // passes until it folds home, then the run starts.
    let inizio = std::time::Instant::now();
    while f.in_spostamento() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < Duration::from_secs(10),
            "the scripted move resolved"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!f.in_corsa(), "a failed move starts no run");
    assert!(!f.conferma_aperta(), "the modal closed");
    assert!(
        f.messaggio().is_some_and(|m| m.contains("Recycle Bin")),
        "the typed message speaks the failure: {:?}",
        f.messaggio()
    );
}

#[test]
fn clear_all_always_asks_but_new_batch_walks_over_a_completed_run() {
    // Section 8.3 wrote a silence over completed lists; the user's
    // review (twice - 29 nov and 01/12/2026) walked it back: Clear
    // all emptied everything and kicked back to the home with no way
    // back. The door now ALWAYS asks - the start-over silence
    // belongs to the New batch word alone.
    let d = Scratch::new("chiede-lista");
    let percorsi: Vec<_> = ["a.docx", "b.docx"].iter().map(|n| d.docx(n)).collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let (mut f, ctx) = finestra_con_destinazione(session, &d.root.join("dest"));
    let _ = giro(&mut f, &ctx);
    // Unconverted: the door asks.
    f.svuota_lista();
    assert!(f.conferma_aperta(), "the 8.3 modal waits");
    // Two passes: the egui window sizes first, paints second.
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let testi = solo_testi(&out);
    for atteso in ["Remove 2 documents from the list?", "Cancel", "Remove"] {
        assert!(
            testi.iter().any(|t| t.contains(atteso)),
            "the modal carries {atteso:?}: {testi:?}"
        );
    }
    f.conferma_rimozione_lista();
    assert_eq!(f.session().rows().len(), 0, "the list left");
    assert!(!f.conferma_aperta(), "the modal closed");

    // A completed run: Clear all STILL asks (the user's review).
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo_veloce());
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    f.converti(&ctx);
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < Duration::from_secs(10),
            "the scripted run resolved"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    f.svuota_lista();
    assert!(
        f.conferma_aperta(),
        "a completed list asks too (the user's review, twice)"
    );
    f.conferma_rimozione_lista();
    assert_eq!(f.session().rows().len(), 0, "the list left");

    // New batch over a completed run: the explicit start-over word
    // walks silently (§8.3 keeps its one silence).
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo_veloce());
    ctx.set_fonts(gui::fonti::definizioni());
    let _ = giro(&mut f, &ctx);
    f.converti(&ctx);
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < Duration::from_secs(10),
            "the scripted run resolved"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    f.nuovo_batch();
    assert!(
        !f.conferma_aperta(),
        "the New batch word walks over a completed run (§8.3)"
    );
    assert_eq!(f.session().rows().len(), 0, "the list left");
}

#[test]
fn the_clear_modal_waits_after_a_run_without_the_flag() {
    // The user's grave report (29 nov 2026): a run WITHOUT the clear
    // flag, back to the review, the flag on, Convert - "la schermata
    // compare un secondo e poi inizia a cancellare senza aspettare
    // la conferma, non crea i file nuovi". The law: the modal WAITS
    // for the word - nothing clears, nothing runs behind it, the old
    // PDF stays where it is.
    let d = Scratch::new("attesa-modale");
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("alpha.docx")])
        .expect("the add plans");
    let destinazione = d.destinazione(&["vecchio"], &[], &[]);
    let mut f = Finestra::con_corpo(session, ThemeId::Dark, corpo_veloce());
    let ctx = Context::default();
    ctx.set_fonts(gui::fonti::definizioni());
    f.uscita_scelta(&destinazione);
    let _ = giro(&mut f, &ctx);
    // 1. The run WITHOUT the flag.
    f.converti(&ctx);
    let inizio = std::time::Instant::now();
    while f.in_corsa() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < Duration::from_secs(10),
            "the first scripted run resolved"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    // 2. Back to the review, the flag on.
    f.torna_alla_revisione();
    f.imposta_svuota_destinazione(true);
    let _ = giro(&mut f, &ctx);
    // 3. Convert: the modal opens...
    f.converti(&ctx);
    assert!(f.conferma_aperta(), "the modal opens");
    assert!(
        destinazione.join("vecchio.pdf").exists(),
        "the old PDF is there while the modal waits"
    );
    // ...and STAYS through everything the user can throw at it
    // without touching the red door: Enter (the filter habit), a
    // full click on the veil, many seconds of plain frames. The
    // mover is INJECTED and RECORDED: if anything moves a file, the
    // log speaks.
    let chiamate: Arc<Mutex<Vec<PathBuf>>> = Arc::new(Mutex::new(Vec::new()));
    let registro = chiamate.clone();
    f.con_spostatore(Arc::new(move |percorso| {
        registro.lock().unwrap().push(percorso.to_path_buf());
        Ok(())
    }));
    let giro_eventi = |f: &mut Finestra, ctx: &Context, eventi: Vec<eframe::egui::Event>| {
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1000.0, 700.0))),
            events: eventi,
            ..Default::default()
        };
        ctx.run(raw, |ctx| f.giro(ctx))
    };
    // Enter over the open modal.
    let _ = giro_eventi(
        &mut f,
        &ctx,
        vec![eframe::egui::Event::Key {
            key: eframe::egui::Key::Enter,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    assert!(
        f.conferma_aperta(),
        "Enter does not confirm the clear by itself"
    );
    // A full click on the veil, far from the modal.
    let fuori = Pos2::new(50.0, 650.0);
    let _ = giro_eventi(
        &mut f,
        &ctx,
        vec![eframe::egui::Event::PointerButton {
            pos: fuori,
            button: eframe::egui::PointerButton::Primary,
            pressed: true,
            modifiers: Default::default(),
        }],
    );
    let _ = giro_eventi(
        &mut f,
        &ctx,
        vec![eframe::egui::Event::PointerButton {
            pos: fuori,
            button: eframe::egui::PointerButton::Primary,
            pressed: false,
            modifiers: Default::default(),
        }],
    );
    assert!(
        f.conferma_aperta(),
        "a click on the veil does not confirm the clear"
    );
    // Plain frames: seconds of waiting.
    for i in 0..50 {
        std::thread::sleep(Duration::from_millis(20));
        let _ = giro(&mut f, &ctx);
        let mosse = chiamate.lock().unwrap().clone();
        assert!(
            mosse.is_empty(),
            "frame {i}: something moved files behind the modal: {mosse:?}"
        );
    }
    assert!(
        f.conferma_aperta(),
        "the modal waits for the word - it never clears by itself"
    );
    assert!(!f.in_corsa(), "no run started behind the modal");
    assert!(
        destinazione.join("vecchio.pdf").exists(),
        "the old PDF stays while the modal waits"
    );
    // The word alone moves: the confirming door clears and runs.
    f.conferma_svuotamento(&ctx);
    // The move runs on its OWN thread now (census 10): pump the
    // passes until it folds home, then the run starts.
    let inizio = std::time::Instant::now();
    while f.in_spostamento() {
        giro(&mut f, &ctx);
        assert!(
            inizio.elapsed() < Duration::from_secs(10),
            "the scripted move resolved"
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(!f.conferma_aperta(), "the word closed the modal");
    assert!(f.in_corsa(), "the run started after the word");
}

// --- STEP 2, F3: the cancelled modal - click, Esc, and the return ---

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
fn the_cancelled_modal_comes_back_and_nothing_moves() {
    // STEP 2, F3 of TEST-NRT.md: Cancel - by CLICK on the door, then
    // by Esc - closes the modal, starts nothing, moves nothing; and
    // the modal COMES BACK on the next Convert (the question is not
    // answered, it is postponed).
    let d = Scratch::new("f3-annulla");
    let mut session = Session::new(options());
    session
        .add_paths(&[d.docx("alpha.docx")])
        .expect("the add plans");
    let destinazione = d.destinazione(&["uno", "due"], &["tre"], &["sotto"]);
    let (mut f, ctx) = finestra_con_destinazione(session, &destinazione);
    let _ = giro(&mut f, &ctx);
    f.imposta_svuota_destinazione(true);
    f.converti(&ctx);
    assert!(f.conferma_aperta(), "the modal opens before the clear");
    // The Cancel door paints from the second pass.
    let _ = giro(&mut f, &ctx);
    let out = giro(&mut f, &ctx);
    let porta = rett_testo(&out, "Cancel").expect("the Cancel door paints");
    click_su(&mut f, &ctx, porta.center());
    assert!(!f.conferma_aperta(), "the click closed the modal");
    assert!(!f.in_corsa(), "the click started no run");
    assert!(
        destinazione.join("uno.pdf").exists(),
        "the click moved nothing"
    );
    // The next Convert asks AGAIN: the question was postponed, not
    // answered.
    f.converti(&ctx);
    assert!(f.conferma_aperta(), "the modal returns on the next Convert");
    assert!(!f.in_corsa(), "still no run behind the returned modal");
    // Esc speaks the same safe way out.
    let _ = giro_eventi(
        &mut f,
        &ctx,
        vec![eframe::egui::Event::Key {
            key: eframe::egui::Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    assert!(!f.conferma_aperta(), "Esc closed the modal");
    assert!(!f.in_corsa(), "Esc started no run");
    assert!(destinazione.join("uno.pdf").exists(), "Esc moved nothing");
    // And it still comes back.
    f.converti(&ctx);
    assert!(f.conferma_aperta(), "the modal returns after Esc as well");
    f.annulla_conferma();
}

#[test]
fn the_wipe_keeps_the_worn_destination() {
    // The user's regression report (01/12/2026, after the third
    // review): «i PDF vengono prodotti nell'folder di input e non
    // output!». The wipe (Clear all / New batch) takes the output
    // choice with the list, and the next add re-anchored on the
    // FIRST INPUT'S PARENT - stomping the worn PDF_GUI while the
    // panel still showed it (and Open output folder followed the
    // plan into the input). The preference re-anchors the choice.
    let d = Scratch::new("dest-dopo-svuota");
    let percorsi: Vec<_> = ["a.docx", "b.docx"].iter().map(|n| d.docx(n)).collect();
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the add plans");
    let (mut f, ctx) = finestra_con_destinazione(session, &d.root.join("pdf_gui"));
    let _ = giro(&mut f, &ctx);
    // The wipe speaks its word: the list empties.
    f.svuota_lista();
    f.conferma_rimozione_lista();
    assert_eq!(f.session().rows().len(), 0, "the list left");
    // The next add plans its outputs in the WORN destination, not in
    // the input folder.
    f.aggiungi(&percorsi);
    let piano = f.session().plan().expect("the plan lives");
    assert!(!piano.entries.is_empty());
    for voce in &piano.entries {
        assert_eq!(
            voce.output.parent(),
            Some(d.root.join("pdf_gui").as_path()),
            "the output stays in the chosen folder: {:?}",
            voce.output
        );
    }
    // The New batch door speaks the same law (the pending rows ask
    // first - the always-ask law of the same review).
    f.nuovo_batch();
    assert!(f.conferma_aperta(), "the unconverted list asks first");
    f.conferma_rimozione_lista();
    f.aggiungi(&percorsi);
    let piano = f.session().plan().expect("the plan lives");
    for voce in &piano.entries {
        assert_eq!(
            voce.output.parent(),
            Some(d.root.join("pdf_gui").as_path()),
            "New batch keeps the worn destination too: {:?}",
            voce.output
        );
    }
}

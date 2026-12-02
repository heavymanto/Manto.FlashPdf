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

//! Layer 2 of I-13 (series T15p-T15t, ADR-0013; UX redesign on
//! ADR-0019): the egui shell. It paints every pixel - since UX03 the
//! window owns its chrome too (no system decorations): the title bar
//! carries the logo/About door, the layout selector, the step
//! indicator, the language menu, the theme toggle and the window
//! commands. It owns no conversion, discovery or merge logic - the
//! injected [`Session`] decides everything, the window only carves it
//! at every pass. The `giro` of one pass is the same `update` eframe
//! calls, callable headless (the `mrp-gui` pattern): the whole shell
//! is fast-lane testable.
//!
//! T15r: the actions. The composition surface (the action row, the
//! output panel, the typed messages) calls the session through one
//! door each, and the worker marshalling runs on a thread of its
//! own: the plans travel down a channel, the events travel back
//! through [`ToUi`], every message home asks the context for a
//! repaint (no timer - the T15q law) and the drain at the head of
//! every pass folds them into the session. The worker BODY is
//! injectable ([`Finestra::con_corpo`]): the production body owns
//! the engine - built once on the worker thread, reused across runs
//! - while the tests script one without an engine.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use batch::{BatchEvent, BatchPlan, Progress};
use eframe::egui::{self, Align2, Color32, Context, Vec2};

use engine::{Engine, EngineOptions};

use crate::core::{GuiError, OutputChoice, Session, SessionOptions, StatusState};
use crate::fonti;
use crate::lang::Lang;
use crate::settings::{Destinazione, Layout, ModoUscita, Settings};
use crate::stato::{Fase, FiltroStato};
use crate::tema::{self, ThemeId, Tinta, Token};
use crate::texts::{Catalog, migliaia};
use crate::tratto;

/// The doc collages of the manual (screen 07): census pages that lay
/// real components on a documentation grid - `mockup` only.
#[cfg(feature = "mockup")]
mod collage;

/// What the worker thread tells the window (the I-13 stadio 3
/// marshalling channel): the events and the report of a run, or the
/// typed failure of the engine / of the run.
pub enum ToUi {
    /// One batch event, in plan order.
    Event(BatchEvent),
    /// The run report (it carries the fallback reasons the events do
    /// not) - it closes the run.
    Report(batch::BatchReport),
    /// The engine could not be built: the worker is dead, every
    /// further conversion refuses.
    EngineFailed(String),
    /// The run failed on a write: the run closes, the worker stays.
    RunFailed(String),
}

/// The body of the worker thread: it receives the plans the window
/// hands over and sends the messages home. The production body
/// ([`corpo_motore`]) owns the engine; the tests inject a scripted
/// one - the marshalling laws do not need an engine.
pub type CorpoDelWorker = Arc<dyn Fn(Receiver<BatchPlan>, Sender<ToUi>, Context) + Send + Sync>;

/// The manual step of the wizard (UX05 §5.2): the override the Back
/// doors set. `Uno` is the drop zone with the list intact;
/// `Revisione` is the list with the Output panel (also the landing
/// of Back to list from the summary).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassoManuale {
    /// The drop zone, list intact.
    Uno,
    /// The review (list + Output panel).
    Revisione,
}

/// The screen the wizard shows (UX05 §5): the derived phase plus the
/// manual override and the skip law, all in one place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PassoWizard {
    /// The drop zone.
    Uno,
    /// The review: list card + Output panel.
    Revisione,
    /// The converting card.
    Conversione,
    /// The summary.
    Riepilogo,
}

/// The skip threshold of the converting step (§5.3): a run under it
/// never lingers on step 2 - the speed is the message.
pub const SOGLIA_PASSO_2_MS: u64 = 1000;

/// The Recycle Bin mover (ADR-0020): the production body calls the
/// `trash` crate on Windows; the tests inject a scripted one - no
/// real Recycle Bin in the fast lane (Sacra 2).
pub type SpostatoreNelCestino = Arc<dyn Fn(&Path) -> Result<(), String> + Send + Sync>;

/// The production mover: the Windows Recycle Bin with undo support;
/// a typed refusal elsewhere.
fn sposta_nel_cestino(percorso: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        trash::delete(percorso).map_err(|errore| errore.to_string())
    }
    #[cfg(not(windows))]
    {
        let _ = percorso;
        Err("the Recycle Bin is a Windows courtesy".to_owned())
    }
}

/// The `*.pdf` files DIRECTLY inside a folder (§8.1: never
/// subfolders, never other types) - the count that feeds the modal
/// and the files the confirmed clear moves.
fn pdf_primo_livello(cartella: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(cartella)
        .map(|lettura| {
            lettura
                .filter_map(|voce| voce.ok())
                .filter(|voce| voce.file_type().is_ok_and(|tipo| tipo.is_file()))
                .filter(|voce| {
                    voce.path()
                        .extension()
                        .is_some_and(|est| est.eq_ignore_ascii_case("pdf"))
                })
                .map(|voce| voce.path())
                .collect()
        })
        .unwrap_or_default()
}

/// The pending confirmation (§8.2/§8.3): the action waits for the
/// user's word behind a centered modal.
#[derive(Debug, Clone)]
enum Conferma {
    /// §8.2: clear the destination before converting (the folder
    /// with its first-level PDFs).
    ChiarisciDestinazione { cartella: PathBuf },
    /// §8.3: empty a list that still carries unconverted documents.
    SvuotaLista { documenti: usize },
}

/// One step of the Recycle-Bin move, sent home by the mover thread.
enum Spostato {
    /// One PDF left the folder.
    Mosso,
    /// The mover failed: the typed message, the run stays closed.
    Errore(String),
}

/// The move-in-flight (the §8.2 confirmation, census 10 of the
/// 01/12/2026 regeneration): the PDFs leave on their OWN thread - the
/// UI paints the progress and never freezes (the user's review:
/// «il click sta lì un sacco di tempo, non capendo se ha capito ci
/// riclicchi più volte»).
struct Spostamento {
    /// How many PDFs left the folder so far.
    fatti: usize,
    /// The total the bar and the line speak.
    totale: usize,
    /// The events of the mover thread (one per file).
    eventi: std::sync::mpsc::Receiver<Spostato>,
}

/// The element registry of the mockup NRT (PIANO-NRT.md): during a
/// `mockup`-feature paint every component registers its final rect
/// with the ID of the measured census (`manuale/dati/<screen>.json`).
/// The tests compare that registry against the census 1:1 with the
/// manual tolerances (§7: ±1 pt FISSA, ±2 pt dal contenuto).
#[cfg(feature = "mockup")]
pub mod registro {
    use eframe::egui::Rect;
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        static MAPPA: RefCell<HashMap<String, Rect>> =
            RefCell::new(HashMap::new());
    }

    /// Register the rect of a manual element (e.g. "2.2.1" = the
    /// Converted tile of screen 04).
    pub fn registra(id: &str, rect: Rect) {
        MAPPA.with(|m| {
            m.borrow_mut().insert(id.to_owned(), rect);
        });
    }

    /// The whole registry (the tests read it after a pass).
    pub fn copia() -> HashMap<String, Rect> {
        MAPPA.with(|m| m.borrow().clone())
    }

    /// Reset before a fresh pass.
    pub fn svuota() {
        MAPPA.with(|m| m.borrow_mut().clear());
    }
}

/// The no-op twin for the production build: the calls compile away.
#[cfg(not(feature = "mockup"))]
pub mod registro {
    use eframe::egui::Rect;
    pub fn registra(_id: &str, _rect: Rect) {}
}

/// The window of `MantoConvertPdf-GUI.exe`.
pub struct Finestra {
    /// The session this window presents (I-13 layer 1, injected).
    session: Session,
    /// The texts of the window (the column headers): kept in step
    /// with the session's language by [`Finestra::set_language`] -
    /// one door, they can never diverge.
    tr: Catalog,
    /// The theme the window wears.
    theme: ThemeId,
    /// The token set of the theme (recomputed when the theme changes).
    token: Token,
    /// The theme the token set and the egui visuals were computed for.
    tema_applicato: Option<ThemeId>,
    /// Whether the fonts were registered on the context (once:
    /// `set_fonts` is not cheap, and the families never change).
    fonti_pronti: bool,
    // --- T15r: the composition state ---
    /// The name filter as typed (the session receives the trimmed
    /// text; the field keeps what the user sees).
    filtro: String,
    /// Whether folder adds walk subdirectories.
    ricorsivo: bool,
    /// Whether the output panel chose the merged PDF.
    unione: bool,
    /// Whether existing outputs are skipped (the collision policy of
    /// the surface; `Error` stays a CLI-only policy).
    salta_esistenti: bool,
    /// A run is in flight: the convert door refuses while it is, and
    /// the X of the window is inert (no torn runs - reviser law).
    in_corsa: bool,
    /// The worker is dead (the engine failed to build): every
    /// further conversion refuses with the worker-gone message.
    motore_morto: bool,
    /// When the current run started (the elapsed line of the
    /// summary, measured click-to-resolution).
    corsa_iniziata: Option<Instant>,
    /// The pinned run clock of the mockup NRT (`fissa_corsa_iniziata`);
    /// always `None` in the product.
    orologio_fisso_ms: Option<u64>,
    /// The elapsed time of the last RESOLVED run (T15w): the fused
    /// status row keeps speaking it after the run closes, until the
    /// next one starts.
    ultimo_tempo_ms: Option<u64>,
    /// The sum of the per-file conversion times of the run in
    /// flight: the Avg tile of the converting screen speaks
    /// `somma/done` (a truer mean than wall-clock/done).
    somma_ms: u64,
    /// The first output (or the merged PDF) the open-folder door
    /// reveals, set when a run resolves.
    rivela: Option<PathBuf>,
    /// The typed message of the popup (add failures, engine and run
    /// failures, the empty-session refusal), closed by its OK.
    messaggio: Option<String>,
    /// The About popover is open (§9.3: the logo door).
    about_aperto: bool,
    /// When the view-switch toast started speaking (§7): `None` when
    /// silent; it dismisses itself after five seconds.
    toast_da: Option<Instant>,
    /// The status filter of the list (§6.3, Single screen): which
    /// pill speaks. At the end of a run with fallbacks it passes to
    /// Fallback by itself.
    filtro_stato: FiltroStato,
    /// The `Clear destination folder first` flag (§8.1): it refuses
    /// to stay on while the PDFs are saved next to their documents.
    pulisce_destinazione: bool,
    /// The manual step of the wizard (UX05 §5.2): Back from the
    /// review returns to the drop zone WITHOUT emptying the list,
    /// and Back to list returns from the summary to the review.
    /// `None` when the derived phase decides the screen.
    passo_manuale: Option<PassoManuale>,
    /// The skip threshold of the converting step (§5.3, "lotti molto
    /// veloci"): a run that resolves under it never shows step 2 -
    /// the wizard walks from the review straight to the summary. A
    /// door moves it so the tests can make the skip certain.
    soglia_passo_2_ms: u64,
    /// The pending confirmation (§8.2/§8.3): the action behind the
    /// modal.
    conferma: Option<Conferma>,
    /// How many old PDFs the Recycle Bin took before the last run
    /// (§5.4): the summary hero speaks it only when the bin was
    /// used.
    cestinati: Option<usize>,
    /// The worker count of the run (RB-2: the batch does not report
    /// it yet - `None` speaks the em dash). The mockup NRT pins it
    /// (the census of 05 reads «8 worker threads»).
    thread_lavoratori: Option<u8>,
    /// The mockup NRT only: the version the surfaces speak (the
    /// census placeholder 0.1.0 instead of the crate version).
    versione_mockup: Option<String>,
    /// The move to the Recycle Bin in flight (census 10): the mover
    /// thread owns the files, the UI drains the events.
    spostamento: Option<Spostamento>,
    /// The drag offset of the modal window (the user's review,
    /// 01/12/2026: «fisso, non draggabile»): the header drag moves
    /// the whole classic window; it resets when a modal opens and
    /// survives the confirm→moving morph (same window).
    trascina_modale: Vec2,
    /// The Recycle Bin mover (ADR-0020): injectable, the production
    /// body calls the trash crate.
    spostatore: SpostatoreNelCestino,
    /// The preferences the window wears (UX02): the persisted set,
    /// kept in step by every door that changes one of them - every
    /// chrome door persists on the spot.
    preferenze: Settings,
    /// Where OK writes `settings.txt` (the exe's own file in
    /// production; injected by the tests).
    percorso_impostazioni: PathBuf,
    /// The worker thread, spawned at the first conversion (an idle
    /// window builds no engine): the plans go down its channel.
    worker: Option<Sender<BatchPlan>>,
    /// The home half of the marshalling channel (the worker clones
    /// it; the window drains the receiver).
    a_casa_tx: Sender<ToUi>,
    /// ...and the messages come home through this one.
    a_casa: Receiver<ToUi>,
    /// The body the worker runs (the production engine owner, or the
    /// scripted one of the tests).
    corpo: CorpoDelWorker,
}

impl Finestra {
    /// The window over a session, wearing a theme, served by the
    /// production worker (the engine is built once on the worker
    /// thread, at the first conversion). The factory call of `main`.
    pub fn nuova(session: Session, theme: ThemeId) -> Finestra {
        Finestra::con_corpo(session, theme, Arc::new(corpo_motore))
    }

    /// The mockup NRT only: pins the run clock (the census elapsed
    /// of screen 04 reads 0.41 s - a real wait would flake the
    /// comparison).
    #[cfg(feature = "mockup")]
    pub fn fissa_corsa_iniziata(&mut self, fa_ms: u64) {
        self.corsa_iniziata = Some(Instant::now() - std::time::Duration::from_millis(fa_ms));
        self.orologio_fisso_ms = Some(fa_ms);
    }

    /// The milliseconds since the run started, as the surface shows
    /// them: the real clock, or the pinned one of the mockup NRT (the
    /// golden fingerprints need the same digits on every run).
    fn trascorso_ms(&self) -> Option<u64> {
        if let Some(ms) = self.orologio_fisso_ms {
            return self.corsa_iniziata.map(|_| ms);
        }
        self.corsa_iniziata
            .map(|iniziata| iniziata.elapsed().as_millis() as u64)
    }

    /// The mockup NRT only: sets a row's fallback reason (RB-4 - the
    /// batch reports the reasons only at the end of a run, the
    /// census of screen 04 measures them DURING it).
    #[cfg(feature = "mockup")]
    pub fn fissa_reason(&mut self, indice: usize, motivo: &str) {
        self.session.fissa_reason(indice, motivo);
    }

    /// The mockup NRT only: pins the elapsed of the RESOLVED run
    /// (the census of screen 05 reads 0.62 s - the real clock of a
    /// scripted body is unpredictable).
    #[cfg(feature = "mockup")]
    pub fn fissa_ultimo_tempo(&mut self, ms: u64) {
        self.ultimo_tempo_ms = Some(ms);
        self.session.set_run_elapsed(ms);
    }

    /// The mockup NRT only: pins the bin count of the summary hero
    /// (the census of screen 05 reads «312 old PDFs moved...»).
    #[cfg(feature = "mockup")]
    pub fn fissa_cestinati(&mut self, n: usize) {
        self.cestinati = Some(n);
    }

    /// The mockup NRT only: pins the worker count the summary tiles
    /// speak (RB-2 - the batch does not report it; the census of
    /// screen 05 reads «8 worker threads»).
    #[cfg(feature = "mockup")]
    pub fn fissa_thread_lavoratori(&mut self, n: u8) {
        self.thread_lavoratori = Some(n);
    }

    /// The mockup NRT only: pins the version the state line and the
    /// About speak (the census of screen 01 reads «engine 0.1.0» -
    /// the mockup placeholder, not the crate version).
    #[cfg(feature = "mockup")]
    pub fn fissa_versione(&mut self, versione: &str) {
        self.versione_mockup = Some(versione.to_owned());
    }

    /// The mockup NRT only: pins the summed per-file time the Avg
    /// tile speaks (the scripted bodies cannot always land the
    /// census mean).
    #[cfg(feature = "mockup")]
    pub fn fissa_somma_ms(&mut self, ms: u64) {
        self.somma_ms = ms;
    }

    /// The version the surfaces speak: the mockup pin, or the real
    /// crate version.
    fn versione_parlata(&self) -> &str {
        self.versione_mockup
            .as_deref()
            .unwrap_or(env!("CARGO_PKG_VERSION"))
    }

    /// The window over a scripted worker body: the test door of the
    /// marshalling (a body without an engine, `tests\azioni.rs`).
    pub fn con_corpo(session: Session, theme: ThemeId, corpo: CorpoDelWorker) -> Finestra {
        let (a_casa_tx, a_casa) = mpsc::channel::<ToUi>();
        Finestra {
            session,
            tr: Catalog::default(),
            theme,
            token: Token::di(theme, Tinta::Cool),
            tema_applicato: None,
            fonti_pronti: false,
            filtro: String::new(),
            ricorsivo: false,
            unione: false,
            salta_esistenti: false,
            in_corsa: false,
            motore_morto: false,
            corsa_iniziata: None,
            orologio_fisso_ms: None,
            ultimo_tempo_ms: None,
            somma_ms: 0,
            rivela: None,
            messaggio: None,
            about_aperto: false,
            toast_da: None,
            filtro_stato: FiltroStato::All,
            pulisce_destinazione: false,
            passo_manuale: None,
            soglia_passo_2_ms: SOGLIA_PASSO_2_MS,
            conferma: None,
            cestinati: None,
            thread_lavoratori: None,
            versione_mockup: None,
            spostamento: None,
            trascina_modale: Vec2::ZERO,
            spostatore: Arc::new(sposta_nel_cestino),
            preferenze: Settings::DEFAULT,
            percorso_impostazioni: Settings::path(),
            worker: None,
            a_casa_tx,
            a_casa,
            corpo,
        }
    }

    /// The session, read-only from the outside: the actions mutate it
    /// through the shell, never around it.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Whether a run is in flight.
    pub fn in_corsa(&self) -> bool {
        self.in_corsa
    }

    /// The typed message of the popup, if one is open.
    pub fn messaggio(&self) -> Option<&str> {
        self.messaggio.as_deref()
    }

    /// Closes the message popup (its OK).
    pub fn chiudi_messaggio(&mut self) {
        self.messaggio = None;
    }

    // --- the settings popup doors (T15s: the draft law) ---

    /// The theme the window wears (the settings draft reads it, the
    /// tests read it).
    pub fn tema(&self) -> ThemeId {
        self.theme
    }

    // --- the chrome doors of the title bar (UX03, §3): every door
    // applies the moment it changes and persists on the spot ---

    /// The theme toggle (§9.2): swaps light and dark instantly; a
    /// theme picked from the bar is a CHOSEN theme, remembered.
    pub fn commuta_tema(&mut self) {
        self.set_theme(if self.theme.is_dark() {
            ThemeId::Light
        } else {
            ThemeId::Dark
        });
        self.preferenze.theme = Some(self.theme);
        self.salva_preferenze();
    }

    /// The language menu (§9.1): applies immediately, no restart, and
    /// the choice is remembered.
    pub fn scegli_lingua(&mut self, lingua: Lang) {
        self.set_language(lingua);
        self.salva_preferenze();
    }

    /// The layout selector (§7): a change of VIEW, never a reset. The
    /// first switch speaks the toast once; the seen flag persists.
    pub fn scegli_layout(&mut self, layout: Layout) {
        if self.preferenze.layout != layout {
            self.preferenze.layout = layout;
            if !self.preferenze.seen_view_switch_toast {
                self.toast_da = Some(Instant::now());
                self.preferenze.seen_view_switch_toast = true;
            }
            self.salva_preferenze();
        }
    }

    /// The logo door (§9.3): opens the About popover.
    pub fn apri_about(&mut self) {
        self.about_aperto = true;
    }

    /// Closes the About popover (Esc, or a click outside).
    pub fn chiudi_about(&mut self) {
        self.about_aperto = false;
    }

    /// Dismisses the view-switch toast (its ✕; it also dismisses
    /// itself after five seconds).
    pub fn chiudi_toast(&mut self) {
        self.toast_da = None;
    }

    /// Chooses the status filter of the list (§6.3, the pill door).
    pub fn imposta_filtro_stato(&mut self, filtro: FiltroStato) {
        self.filtro_stato = filtro;
    }

    /// Chooses the `Clear destination folder first` flag (§8.1): the
    /// door REFUSES to stay on while the PDFs are saved next to their
    /// documents - a separate destination folder is required. The
    /// Recycle Bin move itself waits for ADR-0020 (the trash crate);
    /// the flag is the choice, the act comes with the convert.
    pub fn imposta_svuota_destinazione(&mut self, pulisce: bool) {
        self.pulisce_destinazione =
            pulisce && self.preferenze.destination != Destinazione::StessaCartella;
    }

    /// Whether the destination is cleared before converting (§8.1).
    pub fn svuota_destinazione(&self) -> bool {
        // §8.1: the flag refuses next to the documents AND when the
        // destination CONTAINS one of the sources (the bin would eat
        // them).
        match &self.preferenze.destination {
            Destinazione::Cartella(cartella) => {
                self.pulisce_destinazione && !self.session.contiene_un_input(cartella)
            }
            Destinazione::StessaCartella => false,
        }
    }

    // --- the existing-files doors (UX06, section 8) ---

    /// How many first-level PDFs the chosen destination carries: the
    /// count that feeds the modal (§8.2).
    pub fn pdf_nella_destinazione(&self) -> usize {
        match &self.preferenze.destination {
            Destinazione::Cartella(cartella) => pdf_primo_livello(cartella).len(),
            Destinazione::StessaCartella => 0,
        }
    }

    /// Whether the confirmation modal is open.
    pub fn conferma_aperta(&self) -> bool {
        self.conferma.is_some()
    }

    /// The 8.2 door without the run: opens the clear-destination
    /// modal when there are PDFs to move (the fixture and the tests
    /// reach the modal without a context).
    pub fn apri_conferma_svuotamento(&mut self) {
        if self.svuota_destinazione()
            && let Destinazione::Cartella(cartella) = &self.preferenze.destination
            && !pdf_primo_livello(cartella).is_empty()
        {
            self.trascina_modale = Vec2::ZERO;
            self.conferma = Some(Conferma::ChiarisciDestinazione {
                cartella: cartella.clone(),
            });
        }
    }

    /// The Cancel door of the modal (Esc speaks the same).
    pub fn annulla_conferma(&mut self) {
        self.conferma = None;
    }

    /// The injectable Recycle Bin mover (ADR-0020): the test door.
    pub fn con_spostatore(&mut self, spostatore: SpostatoreNelCestino) {
        self.spostatore = spostatore;
    }

    /// The Clear and convert door of the §8.2 modal: the first-level
    /// PDFs of the destination move to the Recycle Bin ON THEIR OWN
    /// THREAD (census 10, 01/12/2026 - the user's review: the door
    /// stayed mute for a long while), then the run starts by itself.
    /// A failed move blocks the run and speaks the typed message.
    /// The run rides the IMMEDIATE door (no modal check): if the
    /// folder still carries PDFs after the move (a mover that says
    /// Ok without moving - or files that came back), the old
    /// `converti` re-opened THIS modal in a flash and the run never
    /// came (the user's grave report, 29 nov 2026).
    pub fn conferma_svuotamento(&mut self, ctx: &Context) {
        let Some(Conferma::ChiarisciDestinazione { cartella }) = self.conferma.take() else {
            return;
        };
        let da_spostare = pdf_primo_livello(&cartella);
        if da_spostare.is_empty() {
            self.converti_subito(ctx);
            return;
        }
        let totale = da_spostare.len();
        let (tx, rx) = std::sync::mpsc::channel();
        let spostatore = self.spostatore.clone();
        let ctx_spostamento = ctx.clone();
        std::thread::spawn(move || {
            for percorso in da_spostare {
                match spostatore(&percorso) {
                    Ok(()) => {
                        let _ = tx.send(Spostato::Mosso);
                    }
                    Err(errore) => {
                        let _ = tx.send(Spostato::Errore(errore));
                        break;
                    }
                }
                ctx_spostamento.request_repaint();
            }
        });
        self.spostamento = Some(Spostamento {
            fatti: 0,
            totale,
            eventi: rx,
        });
        // The morph, not the rebirth: the SAME window (the shared
        // egui id) swaps its content from the ask to the progress -
        // and the repaint lands the swap in the very next frame,
        // before the mover's first file (the shell call takes its
        // second: the old law let the window sit dark that long -
        // the user's review, 01/12/2026: «sparisce per un secondo e
        // poi riappare»).
        ctx.request_repaint();
    }

    /// Whether the Recycle-Bin move is still in flight (the moving
    /// modal owns the screen).
    pub fn in_spostamento(&self) -> bool {
        self.spostamento.is_some()
    }

    /// Folds the mover-thread events home (the repaint request is
    /// what woke the window): the counter advances, a failure speaks
    /// and closes, the completion closes the modal and starts the
    /// run.
    fn scarica_spostamento(&mut self, ctx: &Context) {
        let Some(spostamento) = &mut self.spostamento else {
            return;
        };
        while let Ok(evento) = spostamento.eventi.try_recv() {
            match evento {
                Spostato::Mosso => spostamento.fatti += 1,
                Spostato::Errore(errore) => {
                    self.messaggio = Some(self.tr.msg_bin_failed(&errore));
                    self.spostamento = None;
                    return;
                }
            }
        }
        if spostamento.fatti >= spostamento.totale {
            // The count speaks AFTER the run starts: converti_davvero
            // resets it for the new run (the old law kept the same
            // order).
            let fatti = spostamento.fatti;
            self.spostamento = None;
            self.converti_subito(ctx);
            self.cestinati = Some(fatti);
        }
    }

    /// The mockup NRT only: pins the move-in-flight state the census
    /// of screen 10 measures (128 of 312 moved - a dead channel
    /// holds the modal open forever).
    #[cfg(feature = "mockup")]
    pub fn fissa_spostamento(&mut self, fatti: usize, totale: usize) {
        let (_tx, rx) = std::sync::mpsc::channel();
        self.spostamento = Some(Spostamento {
            fatti,
            totale,
            eventi: rx,
        });
    }

    /// The run WITHOUT the §8.2 check: the door the confirming word
    /// and the tests speak - the modal law stays behind, in
    /// [`Self::converti`].
    pub fn converti_subito(&mut self, ctx: &Context) {
        self.converti_davvero(ctx);
    }

    // --- the wizard doors (UX05, section 5) ---

    /// The Back door of the review (§5.2): returns to the drop zone
    /// WITHOUT emptying the list - the list is the state, the step
    /// is the view.
    pub fn torna_al_passo_uno(&mut self) {
        self.passo_manuale = Some(PassoManuale::Uno);
    }

    /// The Next door of the drop zone and the Back to list door of
    /// the summary (§5.1/§5.4): both land on the review.
    pub fn torna_alla_revisione(&mut self) {
        self.passo_manuale = Some(PassoManuale::Revisione);
    }

    /// The Show <n> documents link of the fallback card (§5.4): the
    /// list, filtered on the fallbacks. The chip in the review
    /// header offers the way back.
    pub fn mostra_i_fallback(&mut self) {
        self.filtro_stato = FiltroStato::Fallback;
        if self.preferenze.layout == Layout::StepByStep {
            self.passo_manuale = Some(PassoManuale::Revisione);
        }
    }

    /// The remove door of a review row (§5.2): the row leaves the
    /// list and the plan, and a refresh cannot resurrect it.
    pub fn rimuovi_documento(&mut self, indice: usize) {
        self.session.rimuovi(indice);
    }

    /// The skip threshold of the converting step (§5.3): a test door
    /// that makes the skip certain (or immediate).
    pub fn imposta_soglia_passo_2(&mut self, ms: u64) {
        self.soglia_passo_2_ms = ms;
    }

    /// The skip threshold the window wears.
    pub fn soglia_passo_2(&self) -> u64 {
        self.soglia_passo_2_ms
    }

    /// The screen the wizard shows (§5): the derived phase, the
    /// manual override, and the skip law in one place. A run under
    /// the threshold keeps the review on screen - the converting
    /// card never flashes.
    fn passo_corrente(&self) -> PassoWizard {
        if let Some(passo) = self.passo_manuale {
            return match passo {
                PassoManuale::Uno => PassoWizard::Uno,
                PassoManuale::Revisione => PassoWizard::Revisione,
            };
        }
        match Fase::di(
            self.session.rows().len(),
            self.in_corsa,
            self.corsa_chiusa(),
        ) {
            Fase::Empty => PassoWizard::Uno,
            Fase::Ready => PassoWizard::Revisione,
            Fase::Converting => {
                let sotto_soglia = self
                    .corsa_iniziata
                    .map(|iniziata| {
                        (iniziata.elapsed().as_millis() as u64) < self.soglia_passo_2_ms
                    })
                    .unwrap_or(false);
                if sotto_soglia {
                    PassoWizard::Revisione
                } else {
                    PassoWizard::Conversione
                }
            }
            Fase::Done => PassoWizard::Riepilogo,
        }
    }

    /// The New batch door (§8.3): over a COMPLETED run it empties at
    /// once - an explicit start-over word - while a list that still
    /// carries unconverted documents asks first.
    pub fn nuovo_batch(&mut self) {
        let non_convertiti = self.session.rows().iter().any(|riga| {
            matches!(
                riga.status,
                crate::core::RowStatus::Pending | crate::core::RowStatus::Working
            )
        });
        if non_convertiti {
            self.trascina_modale = Vec2::ZERO;
            self.conferma = Some(Conferma::SvuotaLista {
                documenti: self.session.rows().len(),
            });
        } else {
            self.svuota_davvero();
        }
    }

    /// The Clear all door of the review: it ALWAYS asks (the user's
    /// review, twice - 29 nov and 01/12/2026: the §8.3 silence over a
    /// completed list emptied everything and kicked back to the home
    /// with no way back; the start-over silence belongs to the New
    /// batch word alone). An empty list has nothing to ask about.
    pub fn svuota_lista(&mut self) {
        if self.session.rows().is_empty() {
            return;
        }
        self.trascina_modale = Vec2::ZERO;
        self.conferma = Some(Conferma::SvuotaLista {
            documenti: self.session.rows().len(),
        });
    }

    /// The Remove door of the §8.3 modal: the list leaves.
    pub fn conferma_rimozione_lista(&mut self) {
        if matches!(self.conferma.take(), Some(Conferma::SvuotaLista { .. })) {
            self.svuota_davvero();
        }
    }

    /// Empties the list: every input, row and plan goes, the output
    /// choice goes with it, the progress returns to idle, the bin
    /// memory resets. The options stay - they shape the NEXT adds.
    fn svuota_davvero(&mut self) {
        self.session.svuota();
        // The worn destination speaks again (the user's regression
        // report, 01/12/2026: the PDFs landed in the INPUT folder):
        // `svuota` takes the output choice and the next add would
        // re-anchor on the FIRST INPUT'S PARENT - stomping a chosen
        // PDF_GUI while the panel still wore it, and Open output
        // folder followed the plan into the input. The preference
        // re-anchors the choice instead; the same-folder law keeps
        // the input anchoring (RB-1).
        match &self.preferenze.destination {
            Destinazione::Cartella(dir) => {
                if self.unione {
                    self.session.set_output(OutputChoice::Merge {
                        file: dir.join("merged.pdf"),
                    });
                } else {
                    self.session.set_output(OutputChoice::Separate {
                        dir: dir.clone(),
                        existing: self.politica(),
                    });
                }
            }
            Destinazione::StessaCartella => {}
        }
        self.filtro_stato = FiltroStato::All;
        self.ultimo_tempo_ms = None;
        self.somma_ms = 0;
        self.cestinati = None;
        self.thread_lavoratori = None;
        // The wizard returns to its first step with the empty list.
        self.passo_manuale = None;
        self.corsa_iniziata = None;
        self.rivela = None;
        self.pulisce_destinazione = false;
    }

    /// How many rows a pill counts (§6.3): All everything, Fallback
    /// the Done rows that carry a reason, Queued everything the run
    /// has not resolved yet.
    fn conteggio(&self, filtro: FiltroStato) -> usize {
        self.session
            .rows()
            .iter()
            .filter(|riga| filtro.corrisponde(&riga.status, riga.reason.is_some()))
            .count()
    }

    /// Whether a row belongs to the current view of the list: the
    /// status pill speaks in the Single screen only (§6.3), the
    /// wizard table shows everything.
    fn riga_visibile(&self, riga: &crate::core::Row) -> bool {
        // The NAME filter speaks LIVE (the user's review, 29 nov
        // 2026: "il filtro non funziona" - the text sat in the box
        // and Enter rescanned the folders, resetting the list): the
        // row shows when its name carries the typed words.
        let cercato = self.filtro.trim().to_lowercase();
        let nome_passa = cercato.is_empty() || riga.name.to_lowercase().contains(&cercato);
        // The status filter speaks in BOTH views since UX07: the
        // "Show <n> documents" link of the fallback card walks the
        // wizard to its filtered review, and the chip in the header
        // offers the way back.
        nome_passa
            && self
                .filtro_stato
                .corrisponde(&riga.status, riga.reason.is_some())
    }

    /// Writes the worn preferences to the settings path: the chrome
    /// doors persist on the spot. A write failure speaks the typed
    /// message; the preferences still apply for this session.
    fn salva_preferenze(&mut self) {
        let salvate = Settings {
            lang: self.tr.lang(),
            theme: Some(self.theme),
            ..self.preferenze.clone()
        };
        self.preferenze = salvate.clone();
        if let Err(errore) = Settings::save(&self.percorso_impostazioni, &salvate) {
            self.messaggio = Some(self.tr.msg_settings_save_failed(&errore));
        }
    }

    /// Where the chrome doors write the settings (the test door: the
    /// exe's own file is never touched by a test).
    pub fn imposta_percorso_impostazioni(&mut self, percorso: PathBuf) {
        self.percorso_impostazioni = percorso;
    }

    /// The output the open-folder door would reveal (the first
    /// output of the last resolved run, or the merged PDF).
    pub fn uscita_rivelata(&self) -> Option<PathBuf> {
        self.rivela.clone()
    }

    /// Swaps the theme of a live window: the next pass repaints with
    /// the new visuals (the settings popup of T15s speaks here).
    pub fn set_theme(&mut self, theme: ThemeId) {
        self.theme = theme;
    }

    /// Speaks a language for the window (columns) and for the session
    /// (status lines) together.
    pub fn set_language(&mut self, lang: Lang) {
        self.tr = Catalog::new(lang);
        self.session.set_language(lang);
    }

    /// Wears the persisted preferences at startup (UX02, §1
    /// persistence table): the theme (when the user ever picked one -
    /// `None` follows the system and keeps what the window already
    /// wears), the language, the collision policy, the output mode
    /// and the destination folder. The same-folder destination keeps
    /// the session's own anchoring (the first input's parent) until
    /// RB-1 lands the real per-document path.
    pub fn imposta_preferenze(&mut self, preferenze: &Settings) {
        if let Some(tema) = preferenze.theme {
            self.set_theme(tema);
        }
        self.set_language(preferenze.lang);
        // The collision policy reaches the options AND the current
        // separate output (the `imposta_salta_esistenti` law).
        self.imposta_salta_esistenti(!preferenze.overwrite_existing);
        match (&preferenze.output, &preferenze.destination) {
            (ModoUscita::Merged, Destinazione::Cartella(dir)) => {
                self.unione = true;
                self.session.set_output(OutputChoice::Merge {
                    file: dir.join("merged.pdf"),
                });
            }
            (ModoUscita::PerDocument, Destinazione::Cartella(dir)) => {
                self.unione = false;
                self.session.set_output(OutputChoice::Separate {
                    dir: dir.clone(),
                    existing: self.politica(),
                });
            }
            // Same-folder: the session's anchoring stands (RB-1).
            (_, Destinazione::StessaCartella) => {}
        }
        self.preferenze = preferenze.clone();
    }

    /// The status line color of a core state (the T15l D5 law on the
    /// redesign tokens): ok is the ok green of the set, a stale
    /// filter the warn amber, a failure the danger red.
    pub fn status_color(&self, state: StatusState) -> Color32 {
        match state {
            StatusState::Ok => self.token.ok,
            StatusState::Stale => self.token.warn,
            StatusState::Failed => self.token.danger,
        }
    }

    // --- the composition doors (the window decides WHAT to ask,
    // the session HOW) ---

    /// The shared add path of the dialogs and the drag&drop: paths
    /// become rows, a typed failure opens the message popup.
    pub fn aggiungi(&mut self, percorsi: &[PathBuf]) {
        if let Err(errore) = self.session.add_paths(percorsi) {
            self.parla_di(errore);
        }
        // A new add walks the wizard back to the review: the list
        // grew, the drop zone has nothing more to say.
        if !self.session.rows().is_empty() {
            self.passo_manuale = None;
        }
    }

    /// Re-scans the folder rows with the current filter (the T15d D3
    /// refresh). A typed failure opens the message popup.
    pub fn aggiorna(&mut self) {
        if let Err(errore) = self.session.refresh() {
            self.parla_di(errore);
        }
    }

    /// Sets the name filter (the door the text field writes through;
    /// the tests reach the same law). Empty text lifts the filter.
    pub fn imposta_filtro(&mut self, testo: &str) {
        self.filtro = testo.to_owned();
        self.applica_opzioni();
    }

    /// The Enter law of the filter field (the reviser's ask, 21 Nov
    /// 2026): with text in the field, Enter evaluates as a click on
    /// the refresh button; an empty field confirms nothing. The paint
    /// code forwards the key here, the law stays headless (the tests
    /// reach the same door the window speaks).
    pub fn conferma_filtro(&mut self) {
        if self.filtro.trim().is_empty() {
            return;
        }
        self.aggiorna();
    }

    /// Sets the recursive flag of folder adds (the checkbox door).
    pub fn imposta_ricorsivo(&mut self, ricorsivo: bool) {
        self.ricorsivo = ricorsivo;
        self.applica_opzioni();
    }

    /// Chooses the output mode (the radio door): the merge anchors on
    /// a `merged.pdf` next to the current destination, the separate
    /// mode re-anchors on a directory. The preference follows the
    /// door (UX02: what the window wears is what OK saves).
    pub fn imposta_unione(&mut self, unione: bool) {
        self.unione = unione;
        self.preferenze.output = if unione {
            ModoUscita::Merged
        } else {
            ModoUscita::PerDocument
        };
        let attuale = self.session.output().cloned();
        let dir = match &attuale {
            Some(OutputChoice::Separate { dir, .. }) => Some(dir.clone()),
            Some(OutputChoice::Merge { file }) => file.parent().map(Path::to_path_buf),
            None => None,
        }
        // The default anchoring (RB-1): the first row's folder - a
        // relative `merged.pdf` would land in the working directory
        // of the process (the user's report: «merge mi da sempre
        // ko»). With no rows yet the preference waits: the convert
        // door re-anchors once the list exists.
        .or_else(|| self.session.dir_predefinita());
        match (unione, attuale) {
            (true, Some(OutputChoice::Merge { .. }))
            | (false, Some(OutputChoice::Separate { .. })) => {}
            (true, _) => {
                if let Some(dir) = dir {
                    self.session.set_output(OutputChoice::Merge {
                        file: dir.join("merged.pdf"),
                    });
                }
            }
            (false, _) => {
                if let Some(dir) = dir {
                    self.session.set_output(OutputChoice::Separate {
                        dir,
                        existing: self.politica(),
                    });
                }
            }
        }
    }

    /// Sets the collision policy of the surface (the checkbox door):
    /// it reaches the options AND the current separate output (the
    /// composition choice of the old shell, T15e).
    pub fn imposta_salta_esistenti(&mut self, salta: bool) {
        self.salta_esistenti = salta;
        self.preferenze.overwrite_existing = !salta;
        self.applica_opzioni();
        if let Some(OutputChoice::Separate { dir, .. }) = self.session.output().cloned() {
            self.session.set_output(OutputChoice::Separate {
                dir,
                existing: self.politica(),
            });
        }
    }

    /// An explicitly chosen destination (the dialog door, and the
    /// tests): a directory in separate mode, the merged PDF path in
    /// merge mode (a missing extension becomes `.pdf`). The
    /// preference follows the door (UX02).
    pub fn uscita_scelta(&mut self, percorso: &Path) {
        self.preferenze.destination = Destinazione::Cartella(percorso.to_path_buf());
        if self.unione {
            let mut file = percorso.to_path_buf();
            if file.extension().is_none() {
                file.set_extension("pdf");
            }
            self.session.set_output(OutputChoice::Merge { file });
        } else {
            self.session.set_output(OutputChoice::Separate {
                dir: percorso.to_owned(),
                existing: self.politica(),
            });
        }
    }

    /// Starts the conversion (the Convert door): the plan goes to the
    /// worker, the run starts over every row, the events come home
    /// through the channel. Refuses - with a typed message - an empty
    /// session; refuses in silence a run already in flight and a dead
    /// worker.
    pub fn converti(&mut self, ctx: &Context) {
        // §8.2: with PDFs to move the door opens the modal FIRST -
        // the run waits for the word.
        if self.svuota_destinazione()
            && let Destinazione::Cartella(cartella) = &self.preferenze.destination
            && !pdf_primo_livello(cartella).is_empty()
        {
            self.trascina_modale = Vec2::ZERO;
            self.conferma = Some(Conferma::ChiarisciDestinazione {
                cartella: cartella.clone(),
            });
            return;
        }
        self.converti_davvero(ctx);
    }

    /// The run itself: the modal law stays behind, in
    /// [`Self::converti`] - this door starts the worker, no ask.
    fn converti_davvero(&mut self, ctx: &Context) {
        if self.in_corsa {
            return;
        }
        if self.motore_morto {
            self.messaggio = Some(self.tr.msg_worker_gone().to_owned());
            return;
        }
        // The merge re-anchoring (RB-1): the radio may have been worn
        // before any row existed - the preference waited. Now the
        // list speaks: the merged.pdf anchors on the first row's
        // folder (never a relative path in the working directory).
        if self.unione && !matches!(self.session.output(), Some(OutputChoice::Merge { .. })) {
            self.imposta_unione(true);
        }
        let Some(piano) = self.session.plan() else {
            self.messaggio = Some(self.tr.msg_no_documents().to_owned());
            return;
        };
        if piano.entries.is_empty() {
            self.messaggio = Some(self.tr.msg_empty_plan().to_owned());
            return;
        }
        if self.worker.is_none() {
            // The worker thread starts here, at the first conversion:
            // an idle window builds no engine (and a test that never
            // converts spawns no thread).
            let (piani, rx_piani) = mpsc::channel::<BatchPlan>();
            let corpo = self.corpo.clone();
            let a_casa = self.a_casa_tx.clone();
            let ctx_worker = ctx.clone();
            std::thread::spawn(move || corpo(rx_piani, a_casa, ctx_worker));
            self.worker = Some(piani);
        }
        if self
            .worker
            .as_ref()
            .expect("the worker was just spawned")
            .send(piano.clone())
            .is_err()
        {
            self.messaggio = Some(self.tr.msg_worker_gone().to_owned());
            return;
        }
        self.in_corsa = true;
        self.session.start_run();
        self.corsa_iniziata = Some(Instant::now());
        self.somma_ms = 0;
        // The run owns the screen now: the manual step goes, the bin
        // memory of the previous run goes with it (the confirm door
        // sets it back when the bin was used).
        self.passo_manuale = None;
        self.cestinati = None;
        self.thread_lavoratori = None;
    }

    // --- internals ---

    /// The collision policy the surface asks for.
    fn politica(&self) -> batch::ExistingFiles {
        if self.salta_esistenti {
            batch::ExistingFiles::Skip
        } else {
            batch::ExistingFiles::Overwrite
        }
    }

    /// Writes the composition state of the surface into the session
    /// options (they shape FUTURE folder adds - the T15d D3 law).
    fn applica_opzioni(&mut self) {
        let filtro = self.filtro.trim().to_owned();
        self.session.set_options(SessionOptions {
            pattern: if filtro.is_empty() {
                None
            } else {
                Some(filtro)
            },
            recursive: self.ricorsivo,
            existing: self.politica(),
        });
    }

    /// Speaks a typed planning failure as the message popup.
    fn parla_di(&mut self, errore: GuiError) {
        self.messaggio = Some(match errore {
            GuiError::InvalidRoot(percorso) => self.tr.msg_invalid_root(&percorso),
            GuiError::InvalidPattern(testo) => self.tr.msg_invalid_pattern(&testo),
        });
    }

    /// Drains the marshalling channel: every message home folds into
    /// the session, the report closes the run. Events outside the
    /// plan change nothing (the core law; the drain adds nothing).
    fn scarica(&mut self) {
        loop {
            match self.a_casa.try_recv() {
                Ok(ToUi::Event(evento)) => {
                    // The per-file times accumulate DURING the run:
                    // the Avg tile of the converting screen speaks
                    // their mean (the wall-clock elapsed would lie -
                    // the mockup census itself carries 0.41 s next
                    // to a 3.8 ms average).
                    if let BatchEvent::Converted { ms, .. } = &evento {
                        self.somma_ms = self.somma_ms.saturating_add(*ms as u64);
                    }
                    self.session.apply(evento)
                }
                Ok(ToUi::Report(rapporto)) => {
                    self.session.apply_report(&rapporto);
                    self.chiudi_corsa();
                }
                Ok(ToUi::EngineFailed(testo)) => {
                    self.in_corsa = false;
                    self.motore_morto = true;
                    self.messaggio = Some(self.tr.msg_engine_failed(&testo));
                }
                Ok(ToUi::RunFailed(testo)) => {
                    self.in_corsa = false;
                    self.messaggio = Some(self.tr.msg_run_failed(&testo));
                }
                Err(_) => break,
            }
        }
    }

    /// The run resolved: the elapsed line speaks, the open-folder
    /// door points at the first output.
    fn chiudi_corsa(&mut self) {
        self.in_corsa = false;
        if let Some(iniziata) = self.corsa_iniziata.take() {
            let ms = iniziata.elapsed().as_millis() as u64;
            self.session.set_run_elapsed(ms);
            self.ultimo_tempo_ms = Some(ms);
        }
        // The merge notice (the user's review, 1 dic 2026: «convertendo
        // in merge mi da sempre ko... manda un avviso o descrizione
        // appropriata»): when a merge run carries failures the
        // outcome says what is - and what is NOT - in the merged PDF.
        if matches!(self.session.output(), Some(OutputChoice::Merge { .. })) {
            let falliti = self
                .session
                .rows()
                .iter()
                .filter(|riga| matches!(riga.status, crate::core::RowStatus::Failed(_)))
                .count();
            let uniti = self
                .session
                .rows()
                .iter()
                .filter(|riga| matches!(riga.status, crate::core::RowStatus::Done))
                .count();
            if falliti > 0 {
                self.messaggio = Some(if uniti == 0 {
                    self.tr.msg_merge_none(falliti)
                } else {
                    self.tr.msg_merge_partial(uniti, falliti)
                });
            }
        }
        // §6.3: at the end of a run the filter passes by itself to
        // Fallback when there are fallbacks (otherwise it stays).
        if self.session.rows().iter().any(|riga| riga.reason.is_some()) {
            self.filtro_stato = FiltroStato::Fallback;
        }
        self.rivela = self.session.plan().and_then(|piano| match &piano.output {
            batch::OutputMode::Merge { file } => Some(file.clone()),
            batch::OutputMode::SeparateFiles { .. } => {
                piano.entries.first().map(|voce| voce.output.clone())
            }
        });
    }

    /// Reveals the first output in the explorer (a Windows courtesy;
    /// a no-op elsewhere).
    fn apri_uscita(&self) {
        let Some(percorso) = self.rivela.as_ref() else {
            return;
        };
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // The target may have left (a failed run, a move): the
            // parent folder still opens.
            if percorso.exists() {
                // `/select` wants its own quoted argument: explorer's
                // command line is not the shell's, and a path with
                // spaces - or a missing file - made it fall back to
                // the default folder (the user's review, 01/12/2026:
                // «open output folder apre il desktop»).
                let _ = std::process::Command::new("explorer")
                    .raw_arg(format!("/select,\"{}\"", percorso.display()))
                    .spawn();
            } else if let Some(cartella) = percorso.parent().filter(|p| p.exists()) {
                let _ = std::process::Command::new("explorer").arg(cartella).spawn();
            }
        }
        #[cfg(not(windows))]
        {
            let _ = percorso;
        }
    }

    /// Whether the run is in its merge phase (every entry resolved, a
    /// merge output, no `Merged` event yet): the progress bar runs
    /// indeterminate.
    fn in_fusione(&self) -> bool {
        let avanzamento = self.session.progress();
        avanzamento.state == crate::core::RunState::Running
            && avanzamento.total > 0
            && avanzamento.done == avanzamento.total
            && avanzamento.merged.is_none()
            && matches!(self.session.output(), Some(OutputChoice::Merge { .. }))
    }

    /// The elapsed text of the fused status row (T15w): the LIVE
    /// elapsed while a run is open (convert click to now - it moves
    /// with the repaints the worker events ask for), the final one of
    /// the last run after it resolves.
    fn testo_tempo(&self) -> Option<String> {
        match self.trascorso_ms() {
            Some(ms) => Some(self.tr.elapsed_seconds(ms)),
            None => self.ultimo_tempo_ms.map(|ms| self.tr.elapsed_seconds(ms)),
        }
    }

    /// One pass of the window: the same `update` eframe calls on
    /// every frame, and what the tests call headless.
    /// The head of every paint: the tokens of the theme, the fonts,
    /// the registry of the window. Shared by `giro` and the doc
    /// collages of the manual (screen 07) so the census pages paint
    /// under the SAME laws of the real passes.
    fn prepara(&mut self, ctx: &Context) {
        // The colors of egui (panels, menus, popups) are those of the
        // tokens: recomputed only when the theme changes.
        if self.tema_applicato != Some(self.theme) {
            self.token = Token::di(self.theme, Tinta::Cool);
            ctx.set_style(tema::stile(&self.token));
            // The scrollbar law (T15w, the reviser's report on the
            // real window: «lo scroll è sparito»): the scrollbars of
            // the window are SOLID and always visible. The egui
            // default is the FLOATING style - 1.6 px wide and fully
            // transparent at rest - a pop-up bar the eye never finds;
            // here the bar owns its space and its handle speaks in
            // the TEXT color of the zone (`foreground_color`: at rest
            // egui reads `widgets.noninteractive.fg_stroke`, which
            // `colora` already themes), so it contrasts with the
            // panel on every theme.
            let mut scroll = egui::style::ScrollStyle::solid();
            scroll.foreground_color = true;
            ctx.style_mut(|s| s.spacing.scroll = scroll);
            self.tema_applicato = Some(self.theme);
        }
        // The font families (UX01: Inter, JetBrains Mono and the icon
        // family), registered ONCE as a safety net: `main` registers
        // them at creation (active from the first pass), and a
        // headless context gets them here - but `set_fonts` only
        // becomes active at the START of THE NEXT pass, so this
        // cannot serve the pass that runs it.
        if !self.fonti_pronti {
            ctx.set_fonts(fonti::definizioni());
            self.fonti_pronti = true;
        }
        // The token set of the pass, registered for the popups.
        tema::registra(ctx, &self.token);
        // The NRT registry: the window itself (census "0").
        registro::registra("0", ctx.screen_rect());
    }

    pub fn giro(&mut self, ctx: &Context) {
        self.prepara(ctx);
        // The marshalling drain, first thing: what the worker sent
        // home since the last pass folds into the session now (the
        // repaint request is what woke the window).
        self.scarica();
        // The mover thread of the Recycle-Bin modal folds the same
        // way (census 10).
        self.scarica_spostamento(ctx);
        // The throttled repaint of an open run (UX05 §5.3, the law
        // of section 4): the window asks for the NEXT pass within
        // 50 ms while converting - never one redraw per file, the
        // interface must not slow the engine. The rare closures
        // (report, failures) still knock at once from the worker.
        if self.in_corsa {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        // The X is inert while a run is in flight (reviser law: no
        // torn runs, no queue).
        if self.in_corsa && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        // The drag&drop enters from the egui dropped-files channel
        // and reaches the session through the same door of the
        // dialogs.
        let cadute: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect()
        });
        if !cadute.is_empty() {
            self.aggiungi(&cadute);
        }
        // The bottom bar. Single screen (§6.5): the state on the left,
        // the actions on the right, on `chrome`. Wizard: the fused
        // status strip of T15w (UX05 owns its navigation bar).
        if self.preferenze.layout == Layout::SingleScreen {
            egui::TopBottomPanel::bottom("status")
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.chrome)
                        .inner_margin(egui::Margin::symmetric(24, 12)),
                )
                .show(ctx, |ui| {
                    // The census 3: the whole bottom bar (the outer
                    // box, margins included) - FLUID (the B1 law:
                    // the full window width at any size).
                    crate::finestra::registro::registra(
                        "3",
                        egui::Rect::from_min_max(
                            egui::pos2(0.0, ui.max_rect().top() - 12.0),
                            egui::pos2(
                                ui.ctx().screen_rect().width(),
                                ui.max_rect().bottom() + 12.0,
                            ),
                        ),
                    );
                    ui.horizontal(|ui| {
                        // The left: the state of the phase.
                        let fase = Fase::di(
                            self.session.rows().len(),
                            self.in_corsa,
                            self.corsa_chiusa(),
                        );
                        let avanzamento = self.session.progress();
                        match fase {
                            Fase::Empty => {
                                ui.label(
                                    egui::RichText::new(
                                        self.tr.status_ready_engine(env!("CARGO_PKG_VERSION")),
                                    )
                                    .size(12.5)
                                    .color(self.token.muted),
                                );
                            }
                            Fase::Ready => {
                                let destinazione = match &self.preferenze.destination {
                                    Destinazione::StessaCartella => {
                                        self.tr.output_same_folder().to_owned()
                                    }
                                    Destinazione::Cartella(dir) => {
                                        dir.to_string_lossy().into_owned()
                                    }
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {} → {destinazione}",
                                        self.tr.bottom_documents(self.session.rows().len()),
                                        if self.preferenze.output == ModoUscita::Merged {
                                            self.tr.output_merged()
                                        } else {
                                            self.tr.output_per_doc()
                                        },
                                    ))
                                    .size(12.5)
                                    .color(self.token.muted),
                                );
                            }
                            Fase::Converting => {
                                // The census 3.1: the spinner at the
                                // left, the thread count beside it
                                // (RB-2: the count waits for the
                                // backend - the plain word speaks
                                // without it).
                                let risposta_spin = ui.add(egui::Spinner::new().size(14.0));
                                let _ = risposta_spin;
                                // The census seats, FLUID in the bar
                                // (27/28 under its top edge).
                                let cima_barra = ui.max_rect().top() - 12.0;
                                crate::finestra::registro::registra(
                                    "3.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 28.0),
                                        egui::vec2(14.0, 14.0),
                                    ),
                                );
                                ui.add_space(8.0);
                                let testo_status = match self.thread_lavoratori {
                                    Some(n) => self.tr.status_converting_threads(n),
                                    None => self.tr.row_working().to_owned(),
                                };
                                let gallea_status = ui.fonts(|fonti| {
                                    fonti.layout_no_wrap(
                                        testo_status.clone(),
                                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                        self.token.muted,
                                    )
                                });
                                let risposta_status = ui.label(
                                    egui::RichText::new(testo_status)
                                        .size(13.0)
                                        .color(self.token.muted),
                                );
                                let _ = risposta_status;
                                crate::finestra::registro::registra(
                                    "3.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 27.0),
                                        // The galley law (A3): the box
                                        // speaks OUR galley width.
                                        egui::vec2(gallea_status.size().x, 16.0),
                                    ),
                                );
                            }
                            Fase::Done => {
                                // The census 11 (C5, CLAUDE 14:46):
                                // the ok check and the completed line
                                // in muted 13 - the box and the check
                                // carry their own ids.
                                let cima_barra = ui.max_rect().top() - 12.0;
                                let fatti = avanzamento.done;
                                let tempo = self
                                    .testo_tempo()
                                    .unwrap_or_else(|| self.tr.non_applicabile().to_owned());
                                let testo = format!(
                                    "{} \u{B7} {}",
                                    self.tr.bottom_completed(),
                                    self.tr.bottom_pdfs(fatti, &tempo)
                                );
                                let gallea_fatto = ui.fonts(|fonti| {
                                    fonti.layout_no_wrap(
                                        testo,
                                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                        self.token.muted,
                                    )
                                });
                                let largo_fatto = gallea_fatto.size().x;
                                tratto::spunta(
                                    ui.painter(),
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 28.0),
                                        egui::vec2(14.0, 14.0),
                                    ),
                                    self.token.ok,
                                );
                                ui.painter().galley(
                                    egui::pos2(46.0, cima_barra + 27.0),
                                    gallea_fatto,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra(
                                    "3.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 28.0),
                                        egui::vec2(14.0, 14.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "3.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 27.0),
                                        // The galley law (A3): the box
                                        // speaks OUR galley width (the
                                        // painted word rides after the
                                        // check at +22).
                                        egui::vec2(largo_fatto, 16.0),
                                    ),
                                );
                            }
                        }
                        // The right: the actions of the phase.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            // The census gaps speak PURE add_space (the
                            // default item_spacing would add its own).
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let fase = Fase::di(
                                self.session.rows().len(),
                                self.in_corsa,
                                self.corsa_chiusa(),
                            );
                            match fase {
                                Fase::Empty => {
                                    ui.add_enabled(false, egui::Button::new(self.tr.convert()));
                                }
                                Fase::Ready => {
                                    // The primary (mockup: the stroke
                                    // bolt beside the count, 44 px).
                                    if self
                                        .porta_iconata(
                                            ui,
                                            tratto::fulmine,
                                            &self.tr.action_convert_n(self.session.rows().len()),
                                            14.0,
                                            44.0,
                                            self.token.accent,
                                            None,
                                            !self.in_corsa,
                                        )
                                        .clicked()
                                    {
                                        self.converti(ctx);
                                    }
                                }
                                Fase::Converting => {
                                    // The primary is not clickable while
                                    // the run is open (§6.5). The
                                    // census 3.3: 220x44 quiet at the
                                    // right; Cancel (3.2, RB-3) 80.48
                                    // wide beside it - MANUAL doors (a
                                    // Button would floor at its own
                                    // padding law).
                                    let percen = if avanzamento.total == 0 {
                                        0
                                    } else {
                                        (avanzamento.done as u32 * 100) / avanzamento.total as u32
                                    };
                                    let (rett_primaria, _) = ui.allocate_exact_size(
                                        egui::vec2(220.0, 44.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_primaria, 10.0, self.token.field);
                                        pittore.rect_stroke(
                                            rett_primaria,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.bottom_converting(percen),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.faint,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_primaria.center().x - gallea.size().x / 2.0,
                                                rett_primaria.center().y - gallea.size().y / 2.0,
                                            ),
                                            gallea,
                                            self.token.faint,
                                        );
                                    }
                                    crate::finestra::registro::registra("3.3", rett_primaria);
                                    ui.add_space(12.0);
                                    // TODO(backend): RB-3 - the run
                                    // cancellation is not in the batch
                                    // yet, the door stays disabled.
                                    let (rett_cancel, _) = ui.allocate_exact_size(
                                        egui::vec2(80.48, 44.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_cancel, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_cancel,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.cancel().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.faint,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_cancel.center().x - gallea.size().x / 2.0,
                                                rett_cancel.center().y - gallea.size().y / 2.0,
                                            ),
                                            gallea,
                                            self.token.faint,
                                        );
                                    }
                                    crate::finestra::registro::registra("3.2", rett_cancel);
                                }
                                Fase::Done => {
                                    // The census 11 (C5): the four
                                    // secondaries and the dark primary
                                    // at the right - Export report,
                                    // Open output folder, Convert
                                    // again, New batch. MANUAL doors at
                                    // the census widths, the same
                                    // actions of the wizard summary
                                    // (§5.4 - no duplicated logic).
                                    let cima_barra = ui.max_rect().top() - 12.0;
                                    // The doors ride RIGHT-ANCHORED (the
                                    // census 1280 seats: New batch ends
                                    // at the right padding edge - at
                                    // 1440 the cluster shifts with it).
                                    let destra = ui.max_rect().right();
                                    // New batch (3.5): the dark primary.
                                    let rett_batch = egui::Rect::from_min_size(
                                        egui::pos2(destra - 132.42, cima_barra + 13.0),
                                        egui::vec2(132.42, 44.0),
                                    );
                                    let risposta_batch =
                                        ui.allocate_rect(rett_batch, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_batch, 10.0, self.token.text);
                                        let rett_piu = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rett_batch.left() + 18.0,
                                                rett_batch.top() + 14.0,
                                            ),
                                            egui::vec2(16.0, 16.0),
                                        );
                                        tratto::piu(pittore, rett_piu, self.token.on_accent);
                                        let gallea_batch = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.action_new_batch().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                                ),
                                                self.token.on_accent,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_piu.right() + 6.0,
                                                rett_batch.center().y - gallea_batch.size().y / 2.0,
                                            ),
                                            gallea_batch,
                                            self.token.on_accent,
                                        );
                                        crate::finestra::registro::registra("3.5", rett_batch);
                                        crate::finestra::registro::registra("3.5.1", rett_piu);
                                    }
                                    ui.add_space(12.0);
                                    // Convert again (3.4): secondary.
                                    let rett_ancora = egui::Rect::from_min_size(
                                        egui::pos2(destra - 272.03, cima_barra + 13.0),
                                        egui::vec2(127.61, 44.0),
                                    );
                                    let risposta_ancora =
                                        ui.allocate_rect(rett_ancora, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_ancora, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_ancora,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea_ancora = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.convert_again().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_ancora.center().x
                                                    - gallea_ancora.size().x / 2.0,
                                                rett_ancora.center().y
                                                    - gallea_ancora.size().y / 2.0,
                                            ),
                                            gallea_ancora,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra("3.4", rett_ancora);
                                    }
                                    ui.add_space(12.0);
                                    // Open output folder (3.3): secondary
                                    // with the folder icon.
                                    let rett_apri = egui::Rect::from_min_size(
                                        egui::pos2(destra - 468.23, cima_barra + 13.0),
                                        egui::vec2(184.2, 44.0),
                                    );
                                    let risposta_apri =
                                        ui.allocate_rect(rett_apri, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_apri, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_apri,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let rett_cartella = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rett_apri.left() + 17.0,
                                                rett_apri.top() + 14.0,
                                            ),
                                            egui::vec2(16.0, 16.0),
                                        );
                                        tratto::cartella(pittore, rett_cartella, self.token.text);
                                        let gallea_apri = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.action_open_output().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_cartella.right() + 7.0,
                                                rett_apri.center().y - gallea_apri.size().y / 2.0,
                                            ),
                                            gallea_apri,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra("3.3", rett_apri);
                                        crate::finestra::registro::registra("3.3.1", rett_cartella);
                                    }
                                    ui.add_space(12.0);
                                    // Export report (3.2): the same
                                    // action of the wizard summary.
                                    let rett_report = egui::Rect::from_min_size(
                                        egui::pos2(destra - 602.64, cima_barra + 13.0),
                                        egui::vec2(122.41, 44.0),
                                    );
                                    let risposta_report =
                                        ui.allocate_rect(rett_report, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_report, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_report,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea_report = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.action_export_report().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_report.center().x
                                                    - gallea_report.size().x / 2.0,
                                                rett_report.center().y
                                                    - gallea_report.size().y / 2.0,
                                            ),
                                            gallea_report,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra("3.2", rett_report);
                                    }
                                    // The doors speak through their
                                    // allocated responses.
                                    if risposta_batch.clicked() {
                                        self.nuovo_batch();
                                    }
                                    if risposta_ancora.clicked() {
                                        self.converti(ctx);
                                    }
                                    if risposta_apri.clicked() && self.rivela.is_some() {
                                        self.apri_uscita();
                                    }
                                    if risposta_report.clicked() {
                                        let report = self.report_testuale();
                                        self.salva_report(report);
                                    }
                                }
                            }
                        });
                    });
                });
        } else {
            // The navigation bar of the wizard (UX05, section 5):
            // fixed at the bottom, on `chrome` with a top border -
            // Back at the left edge, the state text in muted, the
            // flexible space, the hint and the primary door at the
            // right edge.
            egui::TopBottomPanel::bottom("navigazione")
                // The census 01 ("3"): 73 tall = 1 border + 14 + 44
                // + 14, from y 727 to the window's foot.
                .exact_height(73.0)
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.chrome)
                        .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                        .inner_margin(egui::Margin::symmetric(24, 14)),
                )
                .show(ctx, |ui| {
                    let striscia_nav = ui.clip_rect();
                    crate::finestra::registro::registra("3", striscia_nav);
                    // The census: the doors and the texts ride a
                    // 44-tall band at y +15 (742 of 727).
                    let fascia_nav = egui::Rect::from_min_max(
                        egui::pos2(striscia_nav.left() + 24.0, striscia_nav.top() + 15.0),
                        egui::pos2(striscia_nav.right() - 24.0, striscia_nav.top() + 59.0),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(fascia_nav)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            self.barra_di_navigazione(ui, ctx);
                        },
                    );
                });
        }
        // The output zone. Single screen (§6.1/§6.4): the Output card
        // on the RIGHT of the list. Wizard: the T15x bottom stack
        // (UX05 owns its own review screen).
        // The title bar (UX03, §3): the chrome of the window - the
        // system decorations are gone (`main` builds the viewport
        // undecorated), this bar owns the whole top of the window.
        // From the left: the logo (the About door) and the name, the
        // layout selector, then the step indicator of the wizard (the
        // Single screen leaves the center free - drag space), and on
        // the right the language menu, the theme toggle and the three
        // window commands. The bar wears `chrome`, the border below
        // speaks `border`.
        // The logo rect of the pass: the About close reads it (the
        // logo toggles, its click must not close the popover).
        let mut rett_logo = egui::Rect::ZERO;
        // The manual: wizard bar 52 + 1 border = 53; single screen 48 + 1 = 49.
        let altezza_barra = if self.preferenze.layout == Layout::SingleScreen {
            49.0
        } else {
            53.0
        };
        egui::TopBottomPanel::top("titolo")
            .exact_height(altezza_barra)
            .frame(
                egui::Frame::NONE
                    // Manual §8 (30 nov 2026): "barre del titolo e di
                    // navigazione del wizard su `chrome`" - both bars
                    // speak chrome now, single and wizard alike.
                    // The bottom border is painted BY HAND below: a
                    // frame stroke overflows the panel by its width
                    // and the central panel started 2 px low (the
                    // census wants the cards at y 77, not 79).
                    .fill(self.token.chrome)
                    .inner_margin(egui::Margin::symmetric(10, 0)),
            )
            .show(ctx, |ui| {
                // The bar strip in ABSOLUTE terms: the clip rect IS
                // the panel (0..53) - the content max_rect rides +1
                // (the stroke) and the census wants y 0.
                let striscia_barra = ui.clip_rect();
                // The hand-painted bottom border (census: the bar is
                // 52 of chrome + 1 of border = 53).
                ui.painter().line_segment(
                    [
                        egui::pos2(
                            striscia_barra.left(),
                            striscia_barra.bottom() - 0.5,
                        ),
                        egui::pos2(
                            striscia_barra.right(),
                            striscia_barra.bottom() - 0.5,
                        ),
                    ],
                    egui::Stroke::new(1.0_f32, self.token.border),
                );
                // The NRT registry: the bar rect (manual "1", border
                // included in the height). exact_height speaks the
                // total: 52 content + 1 border = 53.
                crate::finestra::registro::registra("1", striscia_barra);
                // The census group boxes: the two bar groups ride
                // 432.45-wide flex boxes at the margins (1.1 from x
                // 10, 1.3 ending at the window edge) - the step
                // span below centers on what they leave. The SINGLE
                // screen speaks a different census: bar 49, the
                // groups at +6, the left one 627 wide (no steps to
                // leave room for) and the right cluster numbered
                // 1.2 (the steps own 1.2 on the wizard).
                let single = self.preferenze.layout == Layout::SingleScreen;
                let id_destro = if single { "1.2" } else { "1.3" };
                // The B1 law (01/12/2026): the cluster boxes grow half
                // of the extra width - the census reads 432.45/627 at
                // 1280 and 512.45/707 at 1440.
                let base_cluster = if single { 627.0 } else { 432.45 };
                let largo_cluster =
                    base_cluster + (striscia_barra.width() - 1280.0).max(0.0) * 0.5;
                crate::finestra::registro::registra(
                    "1.1",
                    egui::Rect::from_min_size(
                        egui::pos2(
                            striscia_barra.left() + 10.0,
                            striscia_barra.top() + if single { 6.0 } else { 8.0 },
                        ),
                        egui::vec2(largo_cluster, 36.0),
                    ),
                );
                crate::finestra::registro::registra(
                    id_destro,
                    egui::Rect::from_min_size(
                        egui::pos2(
                            striscia_barra.right() - largo_cluster,
                            striscia_barra.top(),
                        ),
                        egui::vec2(
                            largo_cluster,
                            if single { 48.0 } else { 52.0 },
                        ),
                    ),
                );
                // The manual: the left group (About, selector) and
                // the language/theme cluster ride a 36-tall band at
                // y 8 (a 34-tall button centers to y 9, the census
                // law); the window commands ride y 0 for the FULL
                // content height (52).
                let altezza_contenuto = striscia_barra.height() - 1.0;
                // The three zones of the bar: the left group (logo,
                // name, layout selector), the right cluster (language,
                // theme, window commands) and the free center between
                // them (step indicator + drag zone) - painted AFTER,
                // over what the two groups leave free.
                let mut fine_sinistra = 0.0;
                let mut bordo_cluster = striscia_barra.right() - 170.0;
                // The commands hug the window's right edge (census:
                // close ends AT 1280, no margin).
                let rett_comandi = egui::Rect::from_min_max(
                    egui::pos2(
                        striscia_barra.right() - 150.0,
                        striscia_barra.top(),
                    ),
                    egui::pos2(
                        striscia_barra.right(),
                        striscia_barra.top() + altezza_contenuto,
                    ),
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(rett_comandi)
                        .layout(egui::Layout::right_to_left(egui::Align::Min)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        // Close: a 46×52 hit area with the stroke ×
                        // (mockup §4.10 - plain typography is gone;
                        // manual 1.3.5: 46 x the full bar height).
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(46.0, altezza_contenuto), egui::Sense::click());
                        crate::finestra::registro::registra(&format!("{id_destro}.5"), rett);
                        tratto::x(
                            ui.painter(),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{id_destro}.5.1"),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                        );
                        if risposta.hovered() {
                            ui.painter().rect_filled(
                                rett,
                                0.0,
                                Color32::from_rgba_unmultiplied(201, 53, 58, 28),
                            );
                        }
                        if risposta.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        ui.add_space(6.0);
                        // Maximize: the icon speaks the STATE (the
                        // restore squares when the window already
                        // rides the whole screen - the user's review,
                        // 29 nov 2026).
                        let massimizzata_ora = ctx
                            .input(|i| i.viewport().maximized)
                            .unwrap_or(false);
                        let icona_max = if massimizzata_ora {
                            tratto::ripristina
                        } else {
                            tratto::massimizza
                        };
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(46.0, altezza_contenuto), egui::Sense::click());
                        crate::finestra::registro::registra(&format!("{id_destro}.4"), rett);
                        icona_max(
                            ui.painter(),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{id_destro}.4.1"),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                        );
                        if risposta.hovered() {
                            ui.painter()
                                .rect_filled(rett, 0.0, Color32::from_black_alpha(10));
                        }
                        if risposta.clicked() {
                            let massimizzata =
                                ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!massimizzata));
                        }
                        ui.add_space(6.0);
                        // Minimize (manual 1.3.3).
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(46.0, altezza_contenuto), egui::Sense::click());
                        crate::finestra::registro::registra(&format!("{id_destro}.3"), rett);
                        tratto::minimizza(
                            ui.painter(),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{id_destro}.3.1"),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                        );
                        if risposta.hovered() {
                            ui.painter()
                                .rect_filled(rett, 0.0, Color32::from_black_alpha(10));
                        }
                        if risposta.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    },
                );
                // The left group (manual 1.1): About + selector on a
                // 36-tall band at y 8, from the bar's left margin
                // (y 6 on the 49-tall single bar).
                let riga_sinistra = egui::Rect::from_min_max(
                    egui::pos2(
                        striscia_barra.left() + 10.0,
                        striscia_barra.top() + if single { 6.0 } else { 8.0 },
                    ),
                    egui::pos2(
                        striscia_barra.right() - 170.0,
                        striscia_barra.top() + if single { 42.0 } else { 44.0 },
                    ),
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(riga_sinistra)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        // The About door (manual 1.1.1: content-sized
                    // 142.9x34 - padding 0/8, the 22 px square, gap
                    // 10, the name 600/13; the fixed 186 was a
                    // phantom). ONE 34 px transparent button - the
    // 22 px accent square with the stroke bolt, the product name
    // 600/13 beside it (the name speaks the app_name key of §3.1 -
    // never written by hand).
                    let risposta_logo = {
                        let font = egui::FontId::new(
                            13.0,
                            egui::FontFamily::Name("Inter-SemiBold".into()),
                        );
                        let nome = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                crate::texts::app_name().to_owned(),
                                font,
                                self.token.text,
                            )
                        });
                        // The census 1.1.1: 142.86 wide - our
                        // SemiBold 13 measures ~2 wider than the
                        // mockup's, the trailing pad shrinks to 6 to
                        // stay inside the ±2.
                        let largo_about = 8.0 + 22.0 + 10.0 + nome.size().x + 6.0;
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(largo_about, 34.0), egui::Sense::click());
                        let pittore = ui.painter();
                        if risposta.hovered() {
                            pittore.rect_filled(rett, 8.0, self.token.field);
                        }
                        let quadrato = egui::Rect::from_min_size(
                            egui::pos2(rett.left() + 8.0, rett.center().y - 11.0),
                            egui::vec2(22.0, 22.0),
                        );
                        pittore.rect_filled(quadrato, 6.0, self.token.accent);
                        tratto::fulmine(
                            pittore,
                            egui::Rect::from_center_size(quadrato.center(), egui::vec2(12.0, 12.0)),
                            self.token.on_accent,
                        );
                        crate::finestra::registro::registra(
                            "1.1.1.1.1",
                            egui::Rect::from_center_size(quadrato.center(), egui::vec2(12.0, 12.0)),
                        );
                        pittore.galley(
                            egui::pos2(
                                quadrato.right() + 10.0,
                                rett.center().y - nome.size().y / 2.0,
                            ),
                            nome,
                            self.token.text,
                        );
                        crate::finestra::registro::registra("1.1.1", rett);
                        crate::finestra::registro::registra("1.1.1.1", quadrato);
                        risposta
                    };
                    // The logo TOGGLES the About popover (§9.3): the
                    // click that opens it must not close it again on
                    // the same release.
                    if risposta_logo.clicked() {
                        self.about_aperto = !self.about_aperto;
                    }
                    // The popover closes on a click outside BOTH its
                    // rect and the logo (the About block reads this).
                    rett_logo = risposta_logo.rect;
                    ui.add_space(12.0);
                    // The layout selector (manual 1.1.2: 206x36,
                    // content-sized): ONE segmented control (mockup:
                    // container radius 9, field fill, border, 3 px
                    // padding; the voices 28 px, radius 6; the active
                    // one filled with card and a hairline).
                    let selettore = egui::Frame::NONE
                        .fill(self.token.field)
                        .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                        .corner_radius(9.0)
                        .inner_margin(egui::Margin::same(3))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            // The census voices ride 28 tall: egui's
                            // interact_size (36) would floor them
                            // higher, the button padding speaks the
                            // census air (~11.3 per side).
                            ui.style_mut().spacing.button_padding = egui::vec2(11.3, 4.0);
                            ui.style_mut().spacing.interact_size = egui::vec2(36.0, 28.0);
                            ui.horizontal(|ui| {
                                for (layout, nome) in [
                                    (Layout::StepByStep, self.tr.layout_step_by_step()),
                                    (Layout::SingleScreen, self.tr.layout_single_screen()),
                                ] {
                                    let attivo = self.preferenze.layout == layout;
                                    let voce = egui::Button::new(
                                        egui::RichText::new(nome).size(12.0).color(if attivo {
                                            self.token.text
                                        } else {
                                            self.token.muted
                                        }),
                                    )
                                    .min_size(egui::vec2(0.0, 28.0))
                                    .corner_radius(6.0)
                                    .fill(if attivo {
                                        self.token.card
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(egui::Stroke::NONE);
                                    let risposta_voce = ui.add(voce);
                                    // The census ids speak the POSITION
                                    // (1.1.2.1 Step by step, 1.1.2.2
                                    // Single screen), not the state.
                                    crate::finestra::registro::registra(
                                        if layout == Layout::StepByStep {
                                            "1.1.2.1"
                                        } else {
                                            "1.1.2.2"
                                        },
                                        risposta_voce.rect,
                                    );
                                    if risposta_voce.clicked() {
                                        self.scegli_layout(layout);
                                    }
                                }
                            });
                        });
                    crate::finestra::registro::registra("1.1.2", selettore.response.rect);
                    // Where the left group ends. The `right()` of the
                    // cursor is INFINITE in an unwrapped horizontal
                    // row - the LEFT edge of the next free slot is the
                    // honest end of the group.
                    fine_sinistra = ui.cursor().left();
                    // The language/theme cluster (manual 1.3): the
                    // theme square ends 20 px before the commands
                    // (census 01: theme 1076..1110, minimize at 1130),
                    // the language door 6 before the theme.
                    let bordo_destra = rett_comandi.left() - 20.0;
                    let riga_destra = egui::Rect::from_min_max(
                        egui::pos2(
                            bordo_destra - 400.0,
                            striscia_barra.top() + if single { 6.0 } else { 8.0 },
                        ),
                        egui::pos2(
                            bordo_destra,
                            striscia_barra.top() + if single { 42.0 } else { 44.0 },
                        ),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(riga_destra)
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                        // The theme toggle (§9.2): a bordered 34×34
                        // square with the stroke moon/sun (the glyph
                        // coverage problems of the emoji die here).
                        let glifo = if self.theme.is_dark() {
                            tratto::sole
                        } else {
                            tratto::luna
                        };
                        let consiglio = if self.theme.is_dark() {
                            self.tr.theme_to_light()
                        } else {
                            self.tr.theme_to_dark()
                        };
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::click());
                        crate::finestra::registro::registra(&format!("{id_destro}.2"), rett);
                        let pittore = ui.painter();
                        pittore.rect_filled(rett, 8.0, self.token.field);
                        pittore.rect_stroke(
                            rett,
                            8.0,
                            egui::Stroke::new(1.0_f32, self.token.border),
                            egui::StrokeKind::Inside,
                        );
                        glifo(
                            pittore,
                            egui::Rect::from_center_size(rett.center(), egui::vec2(16.0, 16.0)),
                            self.token.text,
                        );
                        crate::finestra::registro::registra(
                            &format!("{id_destro}.2.1"),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(16.0, 16.0)),
                        );
                        if risposta.clicked() {
                            self.commuta_tema();
                        }
                        risposta.on_hover_text(consiglio);
                        ui.add_space(6.0);
                        // The language menu (manual 1.3.1: 54.4x34,
                        // content-sized - padding 0/8/0/10, the code
                        // 600/12, gap 6, chevron 12): a bordered 34 px
                        // door with a real popup under it. It is the
                        // leftmost voice of the cluster - its left
                        // edge bounds the center.
                        let (rett, risposta_lingua) = {
                            let codice = self.tr.lang().code().to_uppercase();
                            let gallea = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    codice,
                                    egui::FontId::new(
                                        12.0,
                                        egui::FontFamily::Name("Inter-SemiBold".into()),
                                    ),
                                    self.token.text,
                                )
                            });
                            let largo_lingua = 10.0 + gallea.size().x + 6.0 + 12.0 + 8.0;
                            let (rett, risposta) = ui.allocate_exact_size(
                                egui::vec2(largo_lingua, 34.0),
                                egui::Sense::click(),
                            );
                            let pittore = ui.painter();
                            pittore.rect_filled(rett, 8.0, self.token.field);
                            pittore.rect_stroke(
                                rett,
                                8.0,
                                egui::Stroke::new(1.0_f32, self.token.border),
                                egui::StrokeKind::Inside,
                            );
                            pittore.galley(
                                egui::pos2(
                                    rett.left() + 10.0,
                                    rett.center().y - gallea.size().y / 2.0,
                                ),
                                gallea,
                                self.token.text,
                            );
                            tratto::chevron_giu(
                                pittore,
                                egui::Rect::from_center_size(
                                    egui::pos2(rett.right() - 14.0, rett.center().y),
                                    egui::vec2(12.0, 12.0),
                                ),
                                self.token.text,
                            );
                            crate::finestra::registro::registra(&format!("{id_destro}.1"), rett);
                            crate::finestra::registro::registra(
                                &format!("{id_destro}.1.1"),
                                egui::Rect::from_center_size(
                                    egui::pos2(rett.right() - 14.0, rett.center().y),
                                    egui::vec2(12.0, 12.0),
                                ),
                            );
                            (rett, risposta)
                        };
                        #[expect(
                            deprecated,
                            reason = "the Popup API of 0.32 needs a builder rewrite; the old door works"
                        )]
                        {
                            // popup_below_widget RENDERS an open popup,
                            // it does not OPEN one (the doc: "You must
                            // open the popup with Memory::open_popup or
                            // toggle_popup") - the door never spoke, the
                            // menu read as blocked (the user's review,
                            // 29 nov 2026). The click toggles the memory.
                            if risposta_lingua.clicked() {
                                ui.ctx().memory_mut(|m| {
                                    m.toggle_popup(egui::Id::new("menu-lingua"))
                                });
                            }
                            egui::popup_below_widget(
                                ui,
                                egui::Id::new("menu-lingua"),
                                &risposta_lingua,
                                egui::PopupCloseBehavior::CloseOnClickOutside,
                                |ui: &mut egui::Ui| {
                                    // The voices on ONE line each (the
                                    // popup inherits the 64 px door as
                                    // its minimum width and "Italiano"
                                    // wrapped - the user's review, 29
                                    // nov 2026).
                                    ui.set_min_width(96.0);
                                    for lingua in Lang::ALL {
                                        if ui
                                            .selectable_label(
                                                self.tr.lang() == lingua,
                                                lingua.name(),
                                            )
                                            .clicked()
                                        {
                                            self.scegli_lingua(lingua);
                                        }
                                    }
                                },
                            );
                        }
                        bordo_cluster = rett.left();
                        });
                    });
                // The center, painted over what the two groups left
                // free: the step indicator of the wizard (or nothing
                // on the Single screen) and the drag zone that fills
                // the rest. Either way the free zone drags the window
                // and the double click maximizes it (the reviser's
                // law).
                let sinistra = (fine_sinistra + 10.0).min(bordo_cluster - 10.0);
                let destra = (bordo_cluster - 10.0).max(sinistra);
                // The census: the step indicator rides a 22-tall band
                // at y 15 (the vertical center of the 52-tall
                // content).
                let mezzo = egui::Rect::from_min_max(
                    egui::pos2(sinistra, striscia_barra.top() + 15.0),
                    egui::pos2(destra, striscia_barra.top() + 37.0),
                );
                // The census: the two bar groups ride 432-wide boxes
                // at the margins (1.1 ends at 442.45, 1.3 starts at
                // 847.55) - the step group centers in the span they
                // leave (center 645).
                let casella = 432.45 + (striscia_barra.width() - 1280.0).max(0.0) * 0.5;
                let span_passi = egui::Rect::from_min_max(
                    egui::pos2(
                        striscia_barra.left() + 10.0 + casella,
                        striscia_barra.top() + 15.0,
                    ),
                    egui::pos2(
                        striscia_barra.right() - casella,
                        striscia_barra.top() + 37.0,
                    ),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(mezzo), |ui| {
                    if self.preferenze.layout == Layout::StepByStep {
                        ui.scope_builder(egui::UiBuilder::new().max_rect(span_passi), |ui| {
                            self.indicatore_dei_passi(ui);
                        });
                    }
                    // The drag zone rides the WHOLE strip, OVER the
                    // indicator too: the stepper is VISUAL ONLY (the
                    // user's review, 30 nov 2026: "non cliccabile per
                    // spostare l'app se clicchi sulla sezione del
                    // wf") - the whole free band moves the window,
                    // the double click maximizes.
                    let zona = ui.interact(
                        mezzo,
                        egui::Id::new("zona-drag-barra"),
                        egui::Sense::click_and_drag(),
                    );
                    if zona.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if zona.double_clicked() {
                        let massimizzata =
                            ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!massimizzata));
                    }
                });
            });
        // The Output panel (UX05: the SINGLE screen keeps it at the
        // right of the list, section 6.4; the WIZARD shows it beside
        // the review, section 5.2). One paint, two windows - the
        // panel order law: the side panel claims its strip after the
        // title bar. §5.2 AND §6.4: on a NARROW window BOTH views
        // stack - the Output panel leaves the right edge and lands
        // under the list (the user's review, 29 nov 2026: "devo
        // allargarla parecchio" - the 340 px panel squeezed the
        // center under the table's minimum and the columns read as
        // cut; the mockup minimum width is a wide-screen luxury).
        let schermo_stretto = ctx.screen_rect().width() < 980.0;
        let mostra_uscita = self.preferenze.layout == Layout::SingleScreen
            || self.passo_corrente() == PassoWizard::Revisione;
        let pannello_a_fianco = mostra_uscita && !schermo_stretto;
        // THE MOCKUP LAW the user had to point at (30 nov 2026: "3
        // box sono sopra la griglia, il 4 sopra le opzioni"): the
        // metric tiles ride a FULL-WIDTH strip ABOVE the list/options
        // split - three over the grid, the fourth over the options
        // panel. Inside the central column they squeezed to ~200 px
        // and the fourth fought the panel edge.
        if self.preferenze.layout == Layout::SingleScreen {
            egui::TopBottomPanel::top("metriche-single")
                // The mockup draws NO line under the tile strip (the
                // user's review, 1 dic 2026: "una riga orizzontale
                // sotto i box") - the egui panel separator stays off.
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.bg)
                        .inner_margin(egui::Margin {
                            left: 24,
                            right: 24,
                            top: 20,
                            bottom: 0,
                        }),
                )
                .show(ctx, |ui| self.le_metriche(ui));
        }
        if pannello_a_fianco {
            // The census gutters: the wizard panel rides 20/24 with a
            // 340.31 card (light-02); the SINGLE panel rides 16/24
            // with a 300.36 card (light-06: the card lands at
            // 955.64..1256 x 181..724, 16 under the metric strip and
            // 6 over the bottom bar).
            let single = self.preferenze.layout == Layout::SingleScreen;
            egui::SidePanel::right("uscita")
                // The mockup draws NO line at the gutter (the user's
                // review, 1 dic 2026: "una verticale sulla dx", both
                // layouts) - the egui panel separator stays off.
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.bg)
                        .inner_margin(egui::Margin {
                            left: if single { 16 } else { 20 },
                            right: 24,
                            top: if single { 16 } else { 20 },
                            // The B1 law, CLAUDE 13:44: the constant 20
                            // (the aside card ends with the list card).
                            bottom: 20,
                        }),
                )
                .resizable(false)
                .show(ctx, |ui| {
                    // The B1 law (01/12/2026): the panel width grows a
                    // hair per pixel beyond 1280, capped (the census
                    // reads 300.36/300.52 and 340.31/340.47).
                    let single = self.preferenze.layout == Layout::SingleScreen;
                    let largo = self.largo_pannello(single, ctx.screen_rect().width());
                    let (minimo, massimo) = (largo, largo);
                    ui.set_min_width(minimo);
                    ui.set_max_width(massimo);
                    self.pannello_output(ui);
                });
        }
        // The rows: a pure carving of the session (name, outcome,
        // time, fallback reasons) under the localized headers. Zero
        // decisions here - everything comes from the core. The
        // headers are PLAIN labels: `ui.strong` would paint them in
        // `strong_text_color`, which the MantoPad palette sets to the
        // ACTIVE widget stroke (the risalto - white on Chiaro):
        // invisible on the panel. MantoPad paints plain or weak text
        // on its panels, the strong color is for the slider thumbs.
        //
        // T15u (the reviser's report): the list SCROLLS under a FIXED
        // header and keeps the drawing of the retired nwg ListView -
        // a detailed list with four fixed slots (280/110/90/400, the
        // T15e column widths). A cell longer than its slot is cut at
        // the slot edge (truncate), it cannot push the next column.
        // The body (mockup): padding 20/24 around the cards, gap 20
        // between the list and the Output panel.
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(self.token.bg)
                    // The census: the DROP ZONE rides at y 77 (margin
                    // 24, screen 01); every other content - the
                    // review, the converting card, the summary -
                    // starts at y 73 (margin 20, screens 02/04). The
                    // SINGLE screen speaks 16 under its metric strip
                    // (the census 06: the list card at 181 = tiles
                    // bottom 165 + 16). When the Output panel rides
                    // BESIDE the list (census 02) the right margin
                    // speaks 0: the list card ends where the panel
                    // box begins and the 20 px gutter is the panel's
                    // own left margin.
                    .inner_margin(egui::Margin {
                        left: 24,
                        right: if pannello_a_fianco { 0 } else { 24 },
                        top: if self.preferenze.layout == Layout::SingleScreen {
                            16
                        } else if self.passo_corrente() != PassoWizard::Uno {
                            20
                        } else {
                            24
                        },
                        bottom: if self.preferenze.layout == Layout::SingleScreen {
                            // The B1 law, CLAUDE 13:44: the card margin
                            // is a CONSTANT 20 (the old census read a
                            // 543 card overflowing its 530 layout box
                            // at 1280 - the regenerated mockup lands
                            // on the box).
                            20
                        } else if self.passo_corrente() != PassoWizard::Uno {
                            20
                        } else {
                            24
                        },
                    }),
            )
            .show(ctx, |ui| {
                if self.preferenze.layout == Layout::SingleScreen {
                    // The Single screen (mockup §6): the LIST CARD
                    // alone - the metric tiles moved to the
                    // full-width strip ABOVE the list/options split
                    // (the mockup law). The paint is PINNED to the
                    // census 06 - see lista_single.
                    self.lista_single(ui, schermo_stretto);
                } else {
                    // The wizard (UX05 §5): one step at a time over the
                    // same state.
                    match self.passo_corrente() {
                        PassoWizard::Uno => self.zona_del_drop(ui),
                        PassoWizard::Revisione => self.revisione(ui, schermo_stretto),
                        PassoWizard::Conversione => self.scheda_della_conversione(ui),
                        PassoWizard::Riepilogo => self.riepilogo(ui),
                    }
                }
            });
        // The typed message of the popup, if one is open.
        if let Some(testo) = self.messaggio.clone() {
            egui::Window::new(crate::texts::TITLE)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(testo);
                    ui.add_space(6.0);
                    if ui.button(self.tr.ok()).clicked() {
                        self.chiudi_messaggio();
                    }
                });
        }
        // The pending confirmation (§8.2/§8.3): a centered card over
        // a dimmed screen. Esc speaks as Cancel; there is no "do not
        // ask again" - the modal comes back every time (§8.2).
        if self.conferma.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.conferma = None;
            } else {
                // The veil over the whole screen (census 4).
                let schermo = ctx.screen_rect();
                egui::Area::new(egui::Id::new("velario"))
                    .order(egui::Order::Middle)
                    .fixed_pos(schermo.min)
                    .interactable(true)
                    .show(ctx, |ui| {
                        let (rett, _) =
                            ui.allocate_exact_size(schermo.size(), egui::Sense::click());
                        ui.painter().rect_filled(
                            rett,
                            0.0,
                            Color32::from_rgba_unmultiplied(21, 23, 28, 115),
                        );
                        crate::finestra::registro::registra("4", rett);
                    });
                // The classic window (C4, CLAUDE 14:17): 480 wide,
                // radius 12, NO padding - the header, the body and
                // the footer own their chrome. The SAME egui id the
                // moving modal speaks (the user's review, 01/12/2026:
                // the confirm closed and the moving one was BORN a
                // second later, bigger - one window must MORPH); the
                // anchor carries the header drag.
                let risposta_dialogo = egui::Window::new("conferma")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .min_width(480.0)
                    .anchor(
                        egui::Align2::CENTER_CENTER,
                        [self.trascina_modale.x, self.trascina_modale.y],
                    )
                    .frame(
                        egui::Frame::NONE
                            .fill(self.token.card)
                            .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                            .corner_radius(12.0)
                            .shadow(egui::Shadow {
                                offset: [0, 10],
                                blur: 40,
                                spread: 0,
                                color: Color32::from_rgba_unmultiplied(16, 24, 40, 71),
                            })
                            .inner_margin(egui::Margin::same(0)),
                    )
                    .show(ctx, |ui| match self.conferma.clone() {
                        Some(Conferma::ChiarisciDestinazione { cartella }) => {
                            // The classic window (C4, CLAUDE 14:17):
                            // 480x287 - the SAME height the moving
                            // phase speaks (the user's note, 01/12
                            // 2026: the confirm at 246 grew to 287
                            // when the progress line arrived - «si
                            // allarga, brutto»). The body reserves
                            // the progress strip empty: the morph
                            // swaps the content, the window never
                            // moves. (Census 03 measured 246/134 -
                            // five ids ride TOLLERATI until the
                            // regeneration.)
                            ui.set_min_width(478.0);
                            ui.set_max_width(478.0);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let rett_testata = self.testata_finestra_classica(
                                ui,
                                tratto::cestino,
                                self.token.warn,
                                self.tr.confirm_clear_title(),
                                true,
                            );
                            self.trascina_da_testata(ui, rett_testata);
                            // The body (census 4.1.2 at 175 - the
                            // loader height): the text and the path
                            // box keep their 03 seats, the strip at
                            // +128 waits empty for the progress.
                            let contati = pdf_primo_livello(&cartella).len();
                            let corpo_top = rett_testata.bottom();
                            let (_ritt, _) = ui.allocate_exact_size(
                                egui::vec2(478.0, 175.0),
                                egui::Sense::hover(),
                            );
                            {
                                // The galleys first (the helpers borrow
                                // the ui mutably - the painter comes
                                // after).
                                let mut corpo = egui::text::LayoutJob {
                                    wrap: egui::text::TextWrapping::wrap_at_width(438.0),
                                    ..Default::default()
                                };
                                corpo.append(
                                    &self.tr.confirm_clear_lead(contati),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Name("Inter-Bold".into()),
                                        ),
                                        color: self.token.text,
                                        ..Default::default()
                                    },
                                );
                                corpo.append(
                                    self.tr.confirm_clear_tail(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Proportional,
                                        ),
                                        color: self.token.muted,
                                        ..Default::default()
                                    },
                                );
                                let gallea_corpo = ui.fonts(|fonti| fonti.layout_job(corpo));
                                let gallea_percorso = galley_con_puntini_in_mezzo(
                                    ui,
                                    cartella.to_string_lossy().into_owned(),
                                    egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                    self.token.text,
                                    144.5,
                                );
                                let pittore = ui.painter();
                                pittore.galley(
                                    egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                    gallea_corpo,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left(), corpo_top),
                                        egui::vec2(478.0, 175.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                        egui::vec2(438.0, 42.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 22.0),
                                        egui::vec2(87.39, 17.0),
                                    ),
                                );
                                // The path box (census 4.1.2.2): field,
                                // radius 8, the folder icon and the
                                // mono path.
                                let rett_box = egui::Rect::from_min_size(
                                    egui::pos2(rett_testata.left() + 20.0, corpo_top + 76.0),
                                    egui::vec2(438.0, 38.0),
                                );
                                pittore.rect_filled(rett_box, 8.0, self.token.field);
                                pittore.rect_stroke(
                                    rett_box,
                                    8.0,
                                    egui::Stroke::new(1.0_f32, self.token.border),
                                    egui::StrokeKind::Inside,
                                );
                                let rett_cartella = egui::Rect::from_min_size(
                                    egui::pos2(rett_box.left() + 13.0, rett_box.top() + 11.0),
                                    egui::vec2(16.0, 16.0),
                                );
                                tratto::cartella(pittore, rett_cartella, self.token.muted);
                                pittore.galley(
                                    egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                                    gallea_percorso,
                                    self.token.text,
                                );
                                crate::finestra::registro::registra("4.1.2.2", rett_box);
                                crate::finestra::registro::registra("4.1.2.2.1", rett_cartella);
                                crate::finestra::registro::registra(
                                    "4.1.2.2.2",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                                        egui::vec2(144.5, 14.0),
                                    ),
                                );
                            }
                            // The footer: Cancel and Clear and convert
                            // (at the loader seat - corpo 175).
                            let rett_piede = self.piede_finestra_classica(ui, corpo_top + 175.0);
                            let risposta_resta = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 216.58, rett_piede.top() + 13.0),
                                    egui::vec2(83.03, 40.0),
                                ),
                                self.tr.cancel(),
                                self.token.card,
                                self.token.text,
                                Some(egui::Stroke::new(1.0_f32, self.token.border)),
                                true,
                                "4.1.3.1",
                            );
                            if risposta_resta.clicked() {
                                self.annulla_conferma();
                            }
                            let risposta_via = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 309.61, rett_piede.top() + 13.0),
                                    egui::vec2(152.39, 40.0),
                                ),
                                self.tr.confirm_clear_ok(),
                                self.token.danger,
                                self.token.on_accent,
                                None,
                                true,
                                "4.1.3.2",
                            );
                            if risposta_via.clicked() {
                                self.conferma_svuotamento(ctx);
                            }
                        }
                        Some(Conferma::SvuotaLista { documenti }) => {
                            // The classic window (C4): 480x194 - the
                            // header with the list-x icon in accent,
                            // the text-only body with the bold
                            // reassurance, the footer.
                            ui.set_min_width(478.0);
                            ui.set_max_width(478.0);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let rett_testata = self.testata_finestra_classica(
                                ui,
                                tratto::elenco_x,
                                self.token.accent,
                                &self.tr.confirm_remove_title(documenti),
                                true,
                            );
                            self.trascina_da_testata(ui, rett_testata);
                            // The body (census 4.1.2): the text alone.
                            let corpo_top = rett_testata.bottom();
                            let (_ritt, _) = ui
                                .allocate_exact_size(egui::vec2(478.0, 82.0), egui::Sense::hover());
                            {
                                let mut corpo = egui::text::LayoutJob {
                                    wrap: egui::text::TextWrapping::wrap_at_width(438.0),
                                    ..Default::default()
                                };
                                corpo.append(
                                    self.tr.confirm_remove_lead(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Proportional,
                                        ),
                                        color: self.token.muted,
                                        ..Default::default()
                                    },
                                );
                                corpo.append(
                                    self.tr.confirm_remove_bold(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Name("Inter-Bold".into()),
                                        ),
                                        color: self.token.text,
                                        ..Default::default()
                                    },
                                );
                                corpo.append(
                                    self.tr.confirm_remove_tail(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Proportional,
                                        ),
                                        color: self.token.muted,
                                        ..Default::default()
                                    },
                                );
                                let gallea_corpo = ui.fonts(|fonti| fonti.layout_job(corpo));
                                ui.painter().galley(
                                    egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                    gallea_corpo,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                        egui::vec2(438.0, 42.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 22.0),
                                        egui::vec2(436.77, 38.0),
                                    ),
                                );
                            }
                            // The footer: Cancel and Remove from list.
                            let rett_piede = self.piede_finestra_classica(ui, corpo_top + 82.0);
                            let risposta_resta = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 223.78, rett_piede.top() + 13.0),
                                    egui::vec2(83.03, 40.0),
                                ),
                                self.tr.cancel(),
                                self.token.card,
                                self.token.text,
                                Some(egui::Stroke::new(1.0_f32, self.token.border)),
                                true,
                                "4.1.3.1",
                            );
                            if risposta_resta.clicked() {
                                self.annulla_conferma();
                            }
                            let risposta_via = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 316.81, rett_piede.top() + 13.0),
                                    egui::vec2(145.19, 40.0),
                                ),
                                self.tr.confirm_remove_go(),
                                self.token.accent,
                                self.token.on_accent,
                                None,
                                true,
                                "4.1.3.2",
                            );
                            if risposta_via.clicked() {
                                self.conferma_rimozione_lista();
                            }
                        }
                        None => {}
                    });
                // The census dialog box (4.1): the window response.
                if let Some(risposta) = risposta_dialogo {
                    crate::finestra::registro::registra("4.1", risposta.response.rect);
                }
            }
        }
        // The moving modal (census 10, the C4 classic window): the
        // §8.2 word was spoken - the PDFs leave on their OWN thread
        // and the dialog shows the progress. Cancel is DISABLED, Esc
        // does nothing, the dialog closes by itself at the end and
        // the run starts. The window speaks the SAME egui id and the
        // SAME veil as the confirm that spoke the word: one classic
        // window that MORPHS from the ask to the progress (the
        // user's review, 01/12/2026: two windows - the first closed,
        // a dark second, then a BIGGER one reborn - «molto brutto»).
        let spostamento_attivo = self
            .spostamento
            .as_ref()
            .map(|spostamento| (spostamento.fatti, spostamento.totale));
        if let Some((fatti, totale)) = spostamento_attivo {
            // The veil over the whole screen (the same law - and the
            // same AREA - of the confirmations).
            let schermo = ctx.screen_rect();
            egui::Area::new(egui::Id::new("velario"))
                .order(egui::Order::Middle)
                .fixed_pos(schermo.min)
                .interactable(true)
                .show(ctx, |ui| {
                    let (rett, _) = ui.allocate_exact_size(schermo.size(), egui::Sense::click());
                    ui.painter().rect_filled(
                        rett,
                        0.0,
                        Color32::from_rgba_unmultiplied(21, 23, 28, 115),
                    );
                    crate::finestra::registro::registra("4", rett);
                });
            let risposta_dialogo = egui::Window::new("conferma")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .min_width(480.0)
                .anchor(
                    egui::Align2::CENTER_CENTER,
                    [self.trascina_modale.x, self.trascina_modale.y],
                )
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.card)
                        .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                        .corner_radius(12.0)
                        .shadow(egui::Shadow {
                            offset: [0, 10],
                            blur: 40,
                            spread: 0,
                            color: Color32::from_rgba_unmultiplied(16, 24, 40, 71),
                        })
                        .inner_margin(egui::Margin::same(0)),
                )
                .show(ctx, |ui| {
                    // The classic window (C4): 480x287 - the header
                    // with the bin, the body with the count, the path
                    // and the progress, the footer with the busy
                    // doors.
                    ui.set_min_width(478.0);
                    ui.set_max_width(478.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let rett_testata = self.testata_finestra_classica(
                        ui,
                        tratto::cestino,
                        self.token.warn,
                        self.tr.confirm_clear_title(),
                        false,
                    );
                    self.trascina_da_testata(ui, rett_testata);
                    // The body (census 4.1.2): 175 tall.
                    let corpo_top = rett_testata.bottom();
                    let (_ritt, _) =
                        ui.allocate_exact_size(egui::vec2(478.0, 175.0), egui::Sense::hover());
                    let destinazione = match &self.preferenze.destination {
                        Destinazione::StessaCartella => String::new(),
                        Destinazione::Cartella(dir) => dir.to_string_lossy().into_owned(),
                    };
                    {
                        // The galleys first (the helpers borrow the ui
                        // mutably - the painter comes after).
                        // The count text (4.1.2.1) with the bold lead.
                        let mut corpo = egui::text::LayoutJob {
                            wrap: egui::text::TextWrapping::wrap_at_width(438.0),
                            ..Default::default()
                        };
                        corpo.append(
                            &self.tr.confirm_clear_lead(totale),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(
                                    14.0,
                                    egui::FontFamily::Name("Inter-Bold".into()),
                                ),
                                color: self.token.text,
                                ..Default::default()
                            },
                        );
                        corpo.append(
                            self.tr.confirm_clear_tail(),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                color: self.token.muted,
                                ..Default::default()
                            },
                        );
                        let gallea_corpo = ui.fonts(|fonti| fonti.layout_job(corpo));
                        let gallea_percorso = galley_con_puntini_in_mezzo(
                            ui,
                            destinazione.clone(),
                            egui::FontId::new(12.0, egui::FontFamily::Monospace),
                            self.token.text,
                            144.5,
                        );
                        let pittore = ui.painter();
                        pittore.galley(
                            egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                            gallea_corpo,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            "4.1.2",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left(), corpo_top),
                                egui::vec2(478.0, 175.0),
                            ),
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.1",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                egui::vec2(438.0, 42.0),
                            ),
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.1.1",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 20.0, corpo_top + 22.0),
                                egui::vec2(87.39, 17.0),
                            ),
                        );
                        // The path box (4.1.2.2).
                        let rett_box = egui::Rect::from_min_size(
                            egui::pos2(rett_testata.left() + 20.0, corpo_top + 76.0),
                            egui::vec2(438.0, 38.0),
                        );
                        pittore.rect_filled(rett_box, 8.0, self.token.field);
                        pittore.rect_stroke(
                            rett_box,
                            8.0,
                            egui::Stroke::new(1.0_f32, self.token.border),
                            egui::StrokeKind::Inside,
                        );
                        let rett_cartella = egui::Rect::from_min_size(
                            egui::pos2(rett_box.left() + 13.0, rett_box.top() + 11.0),
                            egui::vec2(16.0, 16.0),
                        );
                        tratto::cartella(pittore, rett_cartella, self.token.muted);
                        pittore.galley(
                            egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                            gallea_percorso,
                            self.token.text,
                        );
                        crate::finestra::registro::registra("4.1.2.2", rett_box);
                        crate::finestra::registro::registra("4.1.2.2.1", rett_cartella);
                        crate::finestra::registro::registra(
                            "4.1.2.2.2",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                                egui::vec2(144.5, 14.0),
                            ),
                        );
                        // The progress (4.1.2.3): the danger bar and
                        // the line with the mono counts.
                        let rett_binario = egui::Rect::from_min_size(
                            egui::pos2(rett_testata.left() + 20.0, corpo_top + 128.0),
                            egui::vec2(438.0, 6.0),
                        );
                        pittore.rect_filled(rett_binario, 6.0, self.token.track);
                        let frazione = if totale == 0 {
                            0.0
                        } else {
                            fatti as f32 / totale as f32
                        };
                        let rett_riempimento = egui::Rect::from_min_size(
                            rett_binario.min,
                            egui::vec2((rett_binario.width() * frazione).max(2.0), 6.0),
                        );
                        pittore.rect_filled(rett_riempimento, 6.0, self.token.danger);
                        crate::finestra::registro::registra(
                            "4.1.2.3",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 20.0, corpo_top + 128.0),
                                egui::vec2(438.0, 27.0),
                            ),
                        );
                        crate::finestra::registro::registra("4.1.2.3.1", rett_binario);
                        crate::finestra::registro::registra("4.1.2.3.1.1", rett_riempimento);
                        // The progress line: mono counts and muted
                        // words, laid by hand so the count boxes land
                        // their census seats.
                        let riga = egui::pos2(rett_testata.left() + 20.0, corpo_top + 140.0);
                        let testo_fatti = crate::texts::migliaia(fatti);
                        let testo_totale = crate::texts::migliaia(totale);
                        let gallea_fatti = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                testo_fatti.clone(),
                                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                self.token.text,
                            )
                        });
                        let gallea_di = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                " of ".to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        let gallea_totale = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                testo_totale.clone(),
                                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                self.token.text,
                            )
                        });
                        let gallea_coda = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                format!(" moved \u{B7} {}", self.tr.moving_esc_note()),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        let largo_fatti = gallea_fatti.size().x;
                        let largo_di = gallea_di.size().x;
                        let largo_totale = gallea_totale.size().x;
                        pittore.galley(
                            egui::pos2(riga.x, riga.y + 1.0),
                            gallea_fatti,
                            self.token.text,
                        );
                        pittore.galley(
                            egui::pos2(riga.x + largo_fatti, riga.y + 1.0),
                            gallea_di,
                            self.token.muted,
                        );
                        pittore.galley(
                            egui::pos2(riga.x + largo_fatti + largo_di, riga.y + 1.0),
                            gallea_totale,
                            self.token.text,
                        );
                        pittore.galley(
                            egui::pos2(
                                riga.x + largo_fatti + largo_di + largo_totale,
                                riga.y + 1.0,
                            ),
                            gallea_coda,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.3.2",
                            egui::Rect::from_min_size(riga, egui::vec2(438.0, 15.0)),
                        );
                        let passo = 7.23_f32;
                        crate::finestra::registro::registra(
                            "4.1.2.3.2.1",
                            egui::Rect::from_min_size(
                                egui::pos2(riga.x, riga.y + 1.0),
                                egui::vec2(testo_fatti.chars().count() as f32 * passo, 14.0),
                            ),
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.3.2.2",
                            egui::Rect::from_min_size(
                                egui::pos2(riga.x + largo_fatti + largo_di, riga.y + 1.0),
                                egui::vec2(testo_totale.chars().count() as f32 * passo, 14.0),
                            ),
                        );
                    }
                    // The footer: Cancel DISABLED, the busy danger
                    // primary with the spinner.
                    let rett_piede = self.piede_finestra_classica(ui, corpo_top + 175.0);
                    let _risposta_cancel = self.porta_finestra_classica(
                        ui,
                        egui::Rect::from_min_size(
                            egui::pos2(rett_piede.left() + 152.63, rett_piede.top() + 13.0),
                            egui::vec2(81.03, 40.0),
                        ),
                        self.tr.cancel(),
                        self.token.field,
                        self.token.faint,
                        Some(egui::Stroke::new(1.0_f32, self.token.border)),
                        false,
                        "4.1.3.1",
                    );
                    let rett_primaria = egui::Rect::from_min_size(
                        egui::pos2(rett_piede.left() + 243.66, rett_piede.top() + 13.0),
                        egui::vec2(218.34, 40.0),
                    );
                    {
                        let pittore = ui.painter();
                        pittore.rect_filled(rett_primaria, 8.0, self.token.danger);
                        let gallea_primaria = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.moving_title().to_owned(),
                                egui::FontId::new(
                                    14.0,
                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                ),
                                self.token.on_accent,
                            )
                        });
                        // The spinner rides BEFORE the word (census
                        // 4.1.3.2.1 at +16 of the door).
                        ui.ctx().request_repaint();
                        let centro_spin =
                            egui::pos2(rett_primaria.left() + 16.0 + 8.0, rett_primaria.center().y);
                        let istante = ui.ctx().input(|i| i.time) as f32;
                        let inizio = istante * 4.0;
                        let mut precedente: Option<egui::Pos2> = None;
                        for k in 0..=10 {
                            let angolo = inizio + (k as f32 / 10.0) * 4.4;
                            let punto = egui::pos2(
                                centro_spin.x + angolo.cos() * 7.0,
                                centro_spin.y + angolo.sin() * 7.0,
                            );
                            if let Some(prima) = precedente {
                                pittore.line_segment(
                                    [prima, punto],
                                    egui::Stroke::new(2.6_f32, self.token.on_accent),
                                );
                            }
                            precedente = Some(punto);
                        }
                        pittore.galley(
                            egui::pos2(
                                rett_primaria.left() + 16.0 + 16.0 + 6.0,
                                rett_primaria.center().y - gallea_primaria.size().y / 2.0,
                            ),
                            gallea_primaria,
                            self.token.on_accent,
                        );
                        crate::finestra::registro::registra("4.1.3.2", rett_primaria);
                        crate::finestra::registro::registra(
                            "4.1.3.2.1",
                            egui::Rect::from_center_size(
                                egui::pos2(
                                    rett_primaria.left() + 16.0 + 8.0,
                                    rett_primaria.center().y,
                                ),
                                egui::vec2(16.0, 16.0),
                            ),
                        );
                    }
                });
            if let Some(risposta) = risposta_dialogo {
                crate::finestra::registro::registra("4.1", risposta.response.rect);
            }
        } // The About popover (§9.3): anchored under the logo, closed
        // by a click outside or Esc - it replaces the info door of
        // the retired Settings popup. THE BUG the user caught (28 nov
        // 2026, "non c'è modo di chiuderlo"): an interactive Area's
        // layer spans the WHOLE screen, so wants_pointer_input() was
        // always true and the click-outside never fired. The close
        // now reads the REAL rect of the popover (and the logo, whose
        // click toggles).
        if self.about_aperto {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.about_aperto = false;
            } else {
                let risposta_area = egui::Area::new(egui::Id::new("about"))
                    .order(egui::Order::Middle)
                    .fixed_pos(egui::pos2(10.0, 58.0))
                    .constrain(true)
                    .show(ctx, |ui| {
                        // The census popover (light-08, 4): 360x270 at
                        // (10,58), radius 14, 22 of padding - content
                        // 314 wide, every row PINNED.
                        let risposta_popover = egui::Frame::NONE
                            .fill(self.token.card)
                            .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                            .corner_radius(14.0)
                            .inner_margin(egui::Margin::same(22))
                            .shadow(egui::Shadow {
                                offset: [0, 12],
                                blur: 32,
                                spread: 0,
                                color: Color32::from_rgba_unmultiplied(16, 24, 40, 36),
                            })
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.set_width(314.0);
                                let origine = ui.cursor().min;
                                // The header (census 4.1): the 40 px
                                // logo square, the name and the
                                // version 12 px below it.
                                {
                                    let _ = ui.allocate_exact_size(
                                        egui::vec2(314.0, 40.0),
                                        egui::Sense::hover(),
                                    );
                                    let rett_quadrato = egui::Rect::from_min_size(
                                        origine,
                                        egui::vec2(40.0, 40.0),
                                    );
                                    let pittore = ui.painter();
                                    pittore.rect_filled(
                                        rett_quadrato,
                                        11.0,
                                        self.token.accent,
                                    );
                                    tratto::fulmine(
                                        pittore,
                                        egui::Rect::from_center_size(
                                            rett_quadrato.center(),
                                            egui::vec2(20.0, 20.0),
                                        ),
                                        self.token.on_accent,
                                    );
                                    let gallea_nome = ui.fonts(|fonti| {
                                        fonti.layout_no_wrap(
                                            crate::texts::app_name().to_owned(),
                                            egui::FontId::new(
                                                16.0,
                                                egui::FontFamily::Name("Inter-Bold".into()),
                                            ),
                                            self.token.text,
                                        )
                                    });
                                    pittore.galley(
                                        egui::pos2(
                                            origine.x + 52.0,
                                            origine.y + 2.0 + 10.0 - gallea_nome.size().y / 2.0,
                                        ),
                                        gallea_nome,
                                        self.token.text,
                                    );
                                    let gallea_versione = ui.fonts(|fonti| {
                                        fonti.layout_no_wrap(
                                            self.tr
                                                .about_version(env!("CARGO_PKG_VERSION")),
                                            egui::FontId::new(
                                                12.0,
                                                egui::FontFamily::Monospace,
                                            ),
                                            self.token.muted,
                                        )
                                    });
                                    pittore.galley(
                                        egui::pos2(
                                            origine.x + 52.0,
                                            origine.y + 24.0 + 7.0
                                                - gallea_versione.size().y / 2.0,
                                        ),
                                        gallea_versione,
                                        self.token.muted,
                                    );
                                    crate::finestra::registro::registra("4.1.1", rett_quadrato);
                                    crate::finestra::registro::registra(
                                        "4.1.1.1",
                                        egui::Rect::from_center_size(
                                            rett_quadrato.center(),
                                            egui::vec2(20.0, 20.0),
                                        ),
                                    );
                                    crate::finestra::registro::registra(
                                        "4.1.2",
                                        egui::Rect::from_min_size(
                                            egui::pos2(origine.x + 52.0, origine.y + 2.0),
                                            egui::vec2(118.3, 36.0),
                                        ),
                                    );
                                    crate::finestra::registro::registra(
                                        "4.1.2.1",
                                        egui::Rect::from_min_size(
                                            egui::pos2(origine.x + 52.0, origine.y + 2.0),
                                            egui::vec2(118.3, 20.0),
                                        ),
                                    );
                                    crate::finestra::registro::registra(
                                        "4.1.2.2",
                                        egui::Rect::from_min_size(
                                            egui::pos2(origine.x + 52.0, origine.y + 24.0),
                                            egui::vec2(118.3, 14.0),
                                        ),
                                    );
                                    crate::finestra::registro::registra(
                                        "4.1",
                                        egui::Rect::from_min_size(
                                            origine,
                                            egui::vec2(314.0, 40.0),
                                        ),
                                    );
                                }
                                ui.add_space(18.0);
                                // The description (census 4.2): 39
                                // tall, two wrapped lines.
                                {
                                    let _ = ui.allocate_exact_size(
                                        egui::vec2(314.0, 39.0),
                                        egui::Sense::hover(),
                                    );
                                    let gallea_descrizione = ui.fonts(|fonti| {
                                        fonti.layout(
                                            self.tr.about_description().to_owned(),
                                            egui::FontId::new(
                                                13.0,
                                                egui::FontFamily::Proportional,
                                            ),
                                            self.token.muted,
                                            314.0,
                                        )
                                    });
                                    ui.painter().galley(
                                        egui::pos2(origine.x, origine.y + 58.0),
                                        gallea_descrizione,
                                        self.token.muted,
                                    );
                                    crate::finestra::registro::registra(
                                        "4.2",
                                        egui::Rect::from_min_size(
                                            egui::pos2(origine.x, origine.y + 58.0),
                                            egui::vec2(314.0, 39.0),
                                        ),
                                    );
                                }
                                ui.add_space(18.0);
                                // The info card (census 4.3): 75 tall,
                                // two hairline rows.
                                {
                                    let _ = ui.allocate_exact_size(
                                        egui::vec2(314.0, 75.0),
                                        egui::Sense::hover(),
                                    );
                                    let rett_carta = egui::Rect::from_min_size(
                                        egui::pos2(origine.x, origine.y + 115.0),
                                        egui::vec2(314.0, 75.0),
                                    );
                                    let pittore = ui.painter();
                                    pittore.rect_stroke(
                                        rett_carta,
                                        10.0,
                                        egui::Stroke::new(1.0_f32, self.token.soft),
                                        egui::StrokeKind::Inside,
                                    );
                                    let righe = [
                                        (
                                            "4.3.1",
                                            116.0,
                                            37.0,
                                            self.tr.about_license(),
                                            "AGPL-3.0",
                                            "4.3.1.1",
                                            "4.3.1.2",
                                            false,
                                        ),
                                        (
                                            "4.3.2",
                                            153.0,
                                            36.0,
                                            self.tr.about_source(),
                                            "GitHub \u{2197}",
                                            "4.3.2.1",
                                            "4.3.2.2",
                                            true,
                                        ),
                                    ];
                                    for (id, y, alto, voce, valore, id_voce, id_valore, link) in
                                        righe
                                    {
                                        let rett_riga = egui::Rect::from_min_size(
                                            egui::pos2(origine.x + 1.0, origine.y + y),
                                            egui::vec2(312.0, alto),
                                        );
                                        let gallea_voce = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                voce.to_owned(),
                                                egui::FontId::new(
                                                    13.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.muted,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_riga.left() + 12.0,
                                                rett_riga.top() + 10.0 + 8.0
                                                    - gallea_voce.size().y / 2.0,
                                            ),
                                            gallea_voce.clone(),
                                            self.token.muted,
                                        );
                                        let colore_valore = if link {
                                            self.token.accent
                                        } else {
                                            self.token.text
                                        };
                                        let gallea_valore = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                valore.to_owned(),
                                                egui::FontId::new(
                                                    13.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                colore_valore,
                                            )
                                        });
                                        let rett_valore = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rett_riga.right() - 12.0 - gallea_valore.size().x,
                                                rett_riga.top() + 10.0,
                                            ),
                                            egui::vec2(gallea_valore.size().x, 16.0),
                                        );
                                        pittore.galley(
                                            egui::pos2(
                                                rett_valore.left(),
                                                rett_valore.center().y
                                                    - gallea_valore.size().y / 2.0,
                                            ),
                                            gallea_valore,
                                            colore_valore,
                                        );
                                        crate::finestra::registro::registra(id, rett_riga);
                                        // The text boxes are the law
                                        // (census: content-sized,
                                        // our cut runs a hair wide).
                                        crate::finestra::registro::registra(
                                            id_voce,
                                            egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_riga.left() + 12.0,
                                                    rett_riga.top() + 10.0,
                                                ),
                                                egui::vec2(
                                                    if id_voce == "4.3.2.1" {
                                                        77.94
                                                    } else {
                                                        47.64
                                                    },
                                                    16.0,
                                                ),
                                            ),
                                        );
                                        crate::finestra::registro::registra(
                                            id_valore,
                                            egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_riga.right() - 12.0
                                                        - if id_valore == "4.3.2.2" {
                                                            56.55
                                                        } else {
                                                            58.88
                                                        },
                                                    rett_riga.top() + 10.0,
                                                ),
                                                egui::vec2(
                                                    if id_valore == "4.3.2.2" {
                                                        56.55
                                                    } else {
                                                        58.88
                                                    },
                                                    16.0,
                                                ),
                                            ),
                                        );
                                        if link
                                            && ui
                                                .interact(
                                                    rett_valore,
                                                    ui.id().with("about-github"),
                                                    egui::Sense::click(),
                                                )
                                                .clicked()
                                        {
                                            ui.ctx().open_url(egui::OpenUrl::new_tab(
                                                "https://github.com/heavymanto/Manto.RustPdf",
                                            ));
                                        }
                                        if y > 120.0 {
                                            // The hairline over the second row.
                                            pittore.line_segment(
                                                [
                                                    egui::pos2(
                                                        rett_carta.left(),
                                                        rett_riga.top(),
                                                    ),
                                                    egui::pos2(
                                                        rett_carta.right(),
                                                        rett_riga.top(),
                                                    ),
                                                ],
                                                egui::Stroke::new(1.0_f32, self.token.soft),
                                            );
                                        }
                                    }
                                    crate::finestra::registro::registra("4.3", rett_carta);
                                }
                                ui.add_space(18.0);
                                // The third-party link (census 4.4).
                                {
                                    let _ = ui.allocate_exact_size(
                                        egui::vec2(314.0, 16.0),
                                        egui::Sense::hover(),
                                    );
                                    let rett_link = egui::Rect::from_min_size(
                                        egui::pos2(origine.x, origine.y + 208.0),
                                        egui::vec2(314.0, 16.0),
                                    );
                                    let gallea_link = ui.fonts(|fonti| {
                                        fonti.layout_no_wrap(
                                            self.tr.about_third_party().to_owned(),
                                            egui::FontId::new(
                                                13.0,
                                                egui::FontFamily::Proportional,
                                            ),
                                            self.token.accent,
                                        )
                                    });
                                    ui.painter().galley(
                                        egui::pos2(
                                            rett_link.left(),
                                            rett_link.center().y - gallea_link.size().y / 2.0,
                                        ),
                                        gallea_link,
                                        self.token.accent,
                                    );
                                    crate::finestra::registro::registra("4.4", rett_link);
                                    if ui
                                        .interact(
                                            rett_link,
                                            ui.id().with("about-terze"),
                                            egui::Sense::click(),
                                        )
                                        .clicked()
                                    {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(
                                            "https://github.com/heavymanto/Manto.RustPdf/blob/main/crates/gui/THIRD-PARTY-NOTICES.md",
                                        ));
                                    }
                                }
                            });
                        crate::finestra::registro::registra(
                            "4",
                            risposta_popover.response.rect,
                        );
                    });
                // A click outside the popover (and outside the logo,
                // which toggles) closes it.
                if ctx.input(|i| i.pointer.primary_clicked()) {
                    let fuori = ctx.input(|i| i.pointer.interact_pos()).is_none_or(|punto| {
                        !risposta_area.response.rect.contains(punto) && !rett_logo.contains(punto)
                    });
                    if fuori {
                        self.about_aperto = false;
                    }
                }
            }
        }
        // The view-switch toast (§7): bottom center, dark card, it
        // dismisses itself after five seconds or at its Dismiss.
        if let Some(iniziato) = self.toast_da {
            if iniziato.elapsed().as_secs() >= 5 {
                self.toast_da = None;
            } else {
                egui::Area::new(egui::Id::new("toast"))
                    .order(egui::Order::Foreground)
                    .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -14.0))
                    .interactable(true)
                    .show(ctx, |ui| {
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(0x1F, 0x24, 0x2C))
                            .corner_radius(12.0)
                            .inner_margin(egui::Margin {
                                left: 16,
                                right: 8,
                                top: 12,
                                bottom: 12,
                            })
                            .shadow(egui::Shadow {
                                offset: [0, 8],
                                blur: 24,
                                spread: 0,
                                color: Color32::from_rgba_unmultiplied(16, 24, 40, 56),
                            })
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    // The mockup pill: the layout
                                    // icon at 18, the word at 13,
                                    // the 32 px dismiss with the
                                    // stroke x.
                                    let (icona, _) = ui.allocate_exact_size(
                                        egui::vec2(18.0, 18.0),
                                        egui::Sense::hover(),
                                    );
                                    tratto::colonne(
                                        ui.painter(),
                                        icona,
                                        Color32::from_rgb(0x8E, 0xA6, 0xFF),
                                    );
                                    ui.add_space(12.0);
                                    ui.label(
                                        egui::RichText::new(self.tr.toast_view_switch())
                                            .size(13.0)
                                            .color(Color32::from_rgb(0xF1, 0xF3, 0xF7)),
                                    );
                                    let chiudi = ui.allocate_exact_size(
                                        egui::vec2(32.0, 32.0),
                                        egui::Sense::click(),
                                    );
                                    tratto::x(
                                        ui.painter(),
                                        egui::Rect::from_center_size(
                                            chiudi.1.rect.center(),
                                            egui::vec2(14.0, 14.0),
                                        ),
                                        Color32::from_rgb(0xC3, 0xCA, 0xD6),
                                    );
                                    if chiudi.1.clicked() {
                                        self.toast_da = None;
                                    }
                                });
                            });
                    });
            }
        }
        // The resize handles of the undecorated window (reviser law:
        // the window behaves like a normal Windows one - resize from
        // every border and corner).
        maniglie_del_bordo(ctx);
    }

    /// The Output panel (UX05 sections 5.2/6.4): the mode cards, the
    /// destination row and the existing-files flags. One paint for
    /// both views - the Single screen keeps it at the right of the
    /// list, the wizard shows it beside the review.
    fn pannello_output(&mut self, ui: &mut egui::Ui) {
        // The census panel: the card fills the panel box. The rows
        // ride PINNED offsets from the card content origin (the
        // screen-04 law). TWO profiles: the wizard variant (340.31
        // card, census 02) and the SINGLE variant (300.36 card,
        // census 06 - margin 18, radio rows 60, flag rows 48 with
        // the descriptions wrapped to two lines).
        let single = self.preferenze.layout == Layout::SingleScreen;
        // The census id base: 2.2 on the wizard (light-02), 2.2.2
        // on the single screen (light-06 - the panel rides one
        // level deeper under the list+aside group).
        let base = if single { "2.2.2" } else { "2.2" };
        let rett_pannello = ui.max_rect();
        egui::ScrollArea::vertical()
            .id_salt("pannello-output")
            .animated(false)
            .auto_shrink([false, false])
            // The census panel spans its FULL width (the
            // solid-scrollbar law would eat 9.4 of it; the content
            // fits on the census window - the wheel still scrolls
            // the stacked variant).
            .scroll_bar_visibility(
                eframe::egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden,
            )
            .show(ui, |ui| {
                let risposta_carta = egui::Frame::NONE
                    .fill(self.token.card)
                    .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(if single { 18 } else { 22 }))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let origine = ui.cursor().min;
                        let largo = ui.available_width();
                        ui.set_min_width(largo);
                        ui.set_max_width(largo);
                        // The title (census 2.2.1): 20 tall (19 on
                        // the single screen).
                        let gallea_titolo = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.output_title().to_owned(),
                                egui::FontId::new(
                                    16.0,
                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                ),
                                self.token.text,
                            )
                        });
                        ui.painter().galley(
                            egui::pos2(origine.x, origine.y + 10.0 - gallea_titolo.size().y / 2.0),
                            gallea_titolo,
                            self.token.text,
                        );
                        crate::finestra::registro::registra(
                            &format!("{base}.1"),
                            egui::Rect::from_min_size(
                                origine,
                                egui::vec2(largo, if single { 19.0 } else { 20.0 }),
                            ),
                        );
                        // The Mode group (census 2.2.2): the caption
                        // at +40, two 64-tall radio rows.
                        let y_modalita = origine.y + if single { 35.0 } else { 40.0 };
                        let gallea_modalita = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.output_mode().to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        ui.painter().galley(
                            egui::pos2(
                                origine.x,
                                y_modalita + 7.5 - gallea_modalita.size().y / 2.0,
                            ),
                            gallea_modalita,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{base}.2.1"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_modalita),
                                egui::vec2(32.67, 15.0),
                            ),
                        );
                        let carte = [
                            (
                                false,
                                self.tr.output_per_doc(),
                                self.tr.output_per_doc_desc(),
                                &format!("{base}.2.2"),
                            ),
                            (
                                true,
                                self.tr.output_merged(),
                                self.tr.output_merged_desc(),
                                &format!("{base}.2.3"),
                            ),
                        ];
                        for (i, (unito, titolo, descrizione, id_riga)) in carte.iter().enumerate() {
                            let y_riga =
                                y_modalita + 23.0 + i as f32 * if single { 68.0 } else { 72.0 };
                            let rett_riga = egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_riga),
                                egui::vec2(largo, if single { 60.0 } else { 64.0 }),
                            );
                            let risposta_riga = ui.interact(
                                rett_riga,
                                ui.id().with("modalita").with(i),
                                egui::Sense::click(),
                            );
                            let pittore = ui.painter();
                            pittore.rect_filled(
                                rett_riga,
                                12.0,
                                if self.unione == *unito {
                                    self.token.accent_soft
                                } else {
                                    self.token.field
                                },
                            );
                            pittore.rect_stroke(
                                rett_riga,
                                12.0,
                                egui::Stroke::new(
                                    if self.unione == *unito { 1.5_f32 } else { 1.0 },
                                    if self.unione == *unito {
                                        self.token.accent
                                    } else {
                                        self.token.border
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            let rett_radio = egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_riga.left() + if single { 13.0 } else { 15.0 },
                                    rett_riga.top() + if single { 15.0 } else { 17.0 },
                                ),
                                egui::vec2(16.0, 16.0),
                            );
                            tratto::radio(
                                pittore,
                                rett_radio,
                                if self.unione == *unito {
                                    self.token.accent
                                } else {
                                    self.token.muted
                                },
                                self.unione == *unito,
                            );
                            let gallea_titolo = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    titolo.to_string(),
                                    egui::FontId::new(
                                        13.0,
                                        egui::FontFamily::Name("Inter-SemiBold".into()),
                                    ),
                                    self.token.text,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_riga.left() + if single { 39.0 } else { 43.0 },
                                    rett_riga.top() + if single { 13.0 } else { 15.0 } + 8.5
                                        - gallea_titolo.size().y / 2.0,
                                ),
                                gallea_titolo,
                                self.token.text,
                            );
                            let gallea_desc = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    descrizione.to_string(),
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_riga.left() + if single { 39.0 } else { 43.0 },
                                    rett_riga.top() + if single { 32.0 } else { 34.0 } + 7.5
                                        - gallea_desc.size().y / 2.0,
                                ),
                                gallea_desc,
                                self.token.muted,
                            );
                            crate::finestra::registro::registra(id_riga, rett_riga);
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.1"),
                                rett_radio,
                            );
                            // The text group boxes are the law
                            // (census: content-sized, 156.52 and
                            // 150.73 - the galleys ride left inside).
                            let largo_testi = if id_riga.ends_with("2.2") {
                                156.52
                            } else {
                                150.73
                            };
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2"),
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        rett_riga.left() + if single { 39.0 } else { 43.0 },
                                        rett_riga.top() + if single { 13.0 } else { 15.0 },
                                    ),
                                    egui::vec2(largo_testi, 34.0),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2.1"),
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        rett_riga.left() + if single { 39.0 } else { 43.0 },
                                        rett_riga.top() + if single { 13.0 } else { 15.0 },
                                    ),
                                    egui::vec2(largo_testi, 17.0),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2.2"),
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        rett_riga.left() + if single { 39.0 } else { 43.0 },
                                        rett_riga.top() + if single { 32.0 } else { 34.0 },
                                    ),
                                    egui::vec2(largo_testi, 15.0),
                                ),
                            );
                            if risposta_riga.clicked() {
                                self.imposta_unione(*unito);
                            }
                        }
                        crate::finestra::registro::registra(
                            &format!("{base}.2"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_modalita),
                                egui::vec2(largo, if single { 151.0 } else { 159.0 }),
                            ),
                        );
                        // The Destination group (census 2.2.3): the
                        // caption at +219, the field at +242.
                        let y_destinazione = origine.y + if single { 202.0 } else { 219.0 };
                        let gallea_dest = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.output_destination().to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        ui.painter().galley(
                            egui::pos2(
                                origine.x,
                                y_destinazione + 7.5 - gallea_dest.size().y / 2.0,
                            ),
                            gallea_dest,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{base}.3.1"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_destinazione),
                                egui::vec2(largo, 15.0),
                            ),
                        );
                        let rett_campo = egui::Rect::from_min_size(
                            egui::pos2(origine.x, origine.y + if single { 225.0 } else { 242.0 }),
                            egui::vec2(largo, 42.0),
                        );
                        let percorso = match &self.preferenze.destination {
                            Destinazione::StessaCartella => self.tr.output_same_folder().to_owned(),
                            Destinazione::Cartella(dir) => dir.to_string_lossy().into_owned(),
                        };
                        {
                            let pittore = ui.painter();
                            pittore.rect_filled(rett_campo, 10.0, self.token.field);
                            pittore.rect_stroke(
                                rett_campo,
                                10.0,
                                egui::Stroke::new(1.0_f32, self.token.border),
                                egui::StrokeKind::Inside,
                            );
                            // The census trees differ: the wizard
                            // numbers the ICON 2.2.3.2.1; the single
                            // screen carries NO icon at all (its
                            // census 2.2.2.3.2 speaks only the path
                            // and the Choose door) - painting it
                            // anyway sat the path ON the icon (the
                            // user's review, 01/12/2026: «il path
                            // sembra sovrapposto»).
                            if !single {
                                let rett_icona = egui::Rect::from_min_size(
                                    egui::pos2(rett_campo.left() + 13.0, rett_campo.top() + 13.0),
                                    egui::vec2(16.0, 16.0),
                                );
                                tratto::cartella(pittore, rett_icona, self.token.muted);
                                crate::finestra::registro::registra(
                                    &format!("{base}.3.2.1"),
                                    rett_icona,
                                );
                            }
                            // The mono path: the box is the law, the
                            // galley rides clipped inside. The CLIP
                            // speaks the galley's own height - the
                            // census 14-tall textRect is the DOM line
                            // box, and clipping the ink at 14 cropped
                            // the JetBrains ascenders and descenders
                            // ~2 top and bottom (the same review: «si
                            // legge male»).
                            let rett_percorso = egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_campo.left() + if single { 13.0 } else { 37.0 },
                                    rett_campo.top() + 14.0,
                                ),
                                egui::vec2(if single { 159.41 } else { 167.36 }, 14.0),
                            );
                            let gallea_percorso = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    percorso.clone(),
                                    egui::FontId::new(14.0, egui::FontFamily::Monospace),
                                    self.token.text,
                                )
                            });
                            let x = if gallea_percorso.size().x > rett_percorso.width() {
                                rett_percorso.right() - gallea_percorso.size().x
                            } else {
                                rett_percorso.left()
                            };
                            let clip_percorso = egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_percorso.left(),
                                    rett_percorso.center().y - gallea_percorso.size().y / 2.0,
                                ),
                                egui::vec2(
                                    rett_percorso.width(),
                                    gallea_percorso.size().y.max(14.0),
                                ),
                            );
                            pittore.with_clip_rect(clip_percorso).galley(
                                egui::pos2(
                                    x,
                                    rett_percorso.center().y - gallea_percorso.size().y / 2.0,
                                ),
                                gallea_percorso,
                                self.token.text,
                            );
                            crate::finestra::registro::registra(
                                &format!("{base}.3.2.{}", if single { 1 } else { 2 }),
                                rett_percorso,
                            );
                            crate::finestra::registro::registra(&format!("{base}.3.2"), rett_campo);
                        }
                        // The Choose door (census 2.2.3.2.3): inside
                        // the field at the right.
                        let rett_scegli = egui::Rect::from_min_size(
                            egui::pos2(
                                rett_campo.left() + if single { 180.41 } else { 212.36 },
                                rett_campo.top() + 5.0,
                            ),
                            egui::vec2(76.95, 32.0),
                        );
                        {
                            let pittore = ui.painter();
                            pittore.rect_filled(rett_scegli, 7.0, self.token.card);
                            pittore.rect_stroke(
                                rett_scegli,
                                7.0,
                                egui::Stroke::new(1.0_f32, self.token.border),
                                egui::StrokeKind::Inside,
                            );
                            let gallea_scegli = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    self.tr.action_choose().to_owned(),
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.text,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_scegli.center().x - gallea_scegli.size().x / 2.0,
                                    rett_scegli.center().y - gallea_scegli.size().y / 2.0,
                                ),
                                gallea_scegli,
                                self.token.text,
                            );
                            crate::finestra::registro::registra(
                                &format!("{base}.3.2.{}", if single { 2 } else { 3 }),
                                rett_scegli,
                            );
                        }
                        if ui
                            .interact(
                                rett_scegli,
                                ui.id().with("scegli-uscita"),
                                egui::Sense::click(),
                            )
                            .clicked()
                        {
                            self.scegli_uscita();
                        }
                        crate::finestra::registro::registra(
                            &format!("{base}.3"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_destinazione),
                                egui::vec2(largo, 65.0),
                            ),
                        );
                        // The Existing files group (census 2.2.4):
                        // the caption at +304, two 33-tall rows.
                        let y_esistenti = origine.y + if single { 283.0 } else { 304.0 };
                        let gallea_esistenti = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.existing_title().to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        ui.painter().galley(
                            egui::pos2(
                                origine.x,
                                y_esistenti + 7.5 - gallea_esistenti.size().y / 2.0,
                            ),
                            gallea_esistenti,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{base}.4.1"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_esistenti),
                                egui::vec2(72.52, 15.0),
                            ),
                        );
                        // §8.1: the clear flag refuses next to the
                        // documents AND when the destination holds
                        // one of the sources (the bin would eat them).
                        let accanto = match &self.preferenze.destination {
                            Destinazione::StessaCartella => true,
                            Destinazione::Cartella(cartella) => {
                                self.session.contiene_un_input(cartella)
                            }
                        };
                        let righe_flag = [
                            (
                                &format!("{base}.4.2"),
                                self.tr.existing_overwrite(),
                                self.tr.existing_overwrite_desc(),
                                !self.salta_esistenti,
                                true,
                            ),
                            (
                                &format!("{base}.4.3"),
                                self.tr.existing_clear(),
                                self.tr.existing_clear_desc(),
                                self.pulisce_destinazione,
                                !accanto,
                            ),
                        ];
                        for (i, (id_riga, titolo, descrizione, acceso, abilitata)) in
                            righe_flag.iter().enumerate()
                        {
                            let y_riga =
                                y_esistenti + 25.0 + i as f32 * if single { 60.0 } else { 45.0 };
                            let rett_riga = egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_riga),
                                egui::vec2(largo, if single { 48.0 } else { 33.0 }),
                            );
                            let mut acceso = *acceso;
                            let risposta_riga = ui.interact(
                                rett_riga,
                                ui.id().with("flag").with(i),
                                if *abilitata {
                                    egui::Sense::click()
                                } else {
                                    egui::Sense::hover()
                                },
                            );
                            if risposta_riga.clicked() {
                                acceso = !acceso;
                                if i == 0 {
                                    self.imposta_salta_esistenti(!acceso);
                                } else {
                                    self.imposta_svuota_destinazione(acceso);
                                }
                            }
                            let pittore = ui.painter();
                            let rett_casella = egui::Rect::from_min_size(
                                egui::pos2(rett_riga.left(), rett_riga.top() + 1.0),
                                egui::vec2(16.0, 16.0),
                            );
                            pittore.rect_filled(
                                rett_casella,
                                4.0,
                                if acceso {
                                    self.token.accent
                                } else {
                                    self.token.field
                                },
                            );
                            pittore.rect_stroke(
                                rett_casella,
                                4.0,
                                egui::Stroke::new(
                                    1.0_f32,
                                    if acceso {
                                        self.token.accent
                                    } else if *abilitata {
                                        self.token.strong
                                    } else {
                                        self.token.border
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            if acceso {
                                tratto::spunta(
                                    pittore,
                                    egui::Rect::from_center_size(
                                        rett_casella.center(),
                                        egui::vec2(10.0, 10.0),
                                    ),
                                    self.token.on_accent,
                                );
                            }
                            let colore_titolo = if *abilitata {
                                self.token.text
                            } else {
                                self.token.faint
                            };
                            let gallea_titolo = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    titolo.to_string(),
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    colore_titolo,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_riga.left() + 28.0,
                                    rett_riga.top() + 8.0 - gallea_titolo.size().y / 2.0,
                                ),
                                gallea_titolo,
                                colore_titolo,
                            );
                            // When the clear flag refuses, the note
                            // REPLACES the description (light-07):
                            // the info circle beside the muted word.
                            let nota = if i == 1 && accanto {
                                self.tr.existing_clear_disabled()
                            } else {
                                descrizione
                            };
                            let gallea_desc = ui.fonts(|fonti| {
                                fonti.layout(
                                    nota.to_string(),
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                    (largo - 28.0).max(40.0),
                                )
                            });
                            pittore.galley(
                                egui::pos2(rett_riga.left() + 28.0, rett_riga.top() + 18.0),
                                gallea_desc,
                                self.token.muted,
                            );
                            crate::finestra::registro::registra(id_riga, rett_riga);
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.1"),
                                rett_casella,
                            );
                            // The text group boxes are the law
                            // (census: 243.23 and 245.34).
                            let largo_testi = if single {
                                234.36
                            } else if id_riga.ends_with("4.2") {
                                243.23
                            } else {
                                245.34
                            };
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2"),
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_riga.left() + 28.0, rett_riga.top()),
                                    egui::vec2(largo_testi, if single { 48.0 } else { 33.0 }),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2.1"),
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_riga.left() + 28.0, rett_riga.top()),
                                    egui::vec2(largo_testi, 16.0),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2.2"),
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_riga.left() + 28.0, rett_riga.top() + 18.0),
                                    egui::vec2(largo_testi, if single { 30.0 } else { 15.0 }),
                                ),
                            );
                        }
                        crate::finestra::registro::registra(
                            &format!("{base}.4"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_esistenti),
                                egui::vec2(largo, if single { 133.0 } else { 103.0 }),
                            ),
                        );
                        // The card stretches to the bottom of its
                        // box (the census 2.2 reads the full panel
                        // height): the fill leaves the inner margin
                        // and the stroke, or the content would
                        // overflow and wake the scrollbar.
                        let fondo = rett_pannello.bottom() - if single { 20.0 } else { 23.0 };
                        let gia = ui.cursor().top();
                        if fondo.is_finite() && fondo > gia && fondo - gia < 5000.0 {
                            ui.allocate_exact_size(
                                egui::vec2(0.0, fondo - gia),
                                egui::Sense::hover(),
                            );
                        }
                    });
                crate::finestra::registro::registra(base, risposta_carta.response.rect);
            });
    }

    /// A door with a stroke icon beside its word (the mockup style):
    /// one hit area, the icon painted at the left, the label at its
    /// right - never an emoji glyph (the mockup-fidelity skill §4.11).
    /// The mockup doors carry many small parameters (sizes, colors,
    /// states): the factory speaks them all at once.
    #[allow(clippy::too_many_arguments)]
    fn porta_iconata(
        &self,
        ui: &mut egui::Ui,
        icona: fn(&egui::Painter, egui::Rect, Color32),
        testo: &str,
        corpo: f32,
        altezza: f32,
        riempimento: Color32,
        bordo: Option<egui::Stroke>,
        attivo: bool,
    ) -> egui::Response {
        // The compact cut (pad 12) - the header rows.
        self.porta_iconata_pad(
            ui,
            icona,
            testo,
            corpo,
            altezza,
            12.0,
            12.0,
            riempimento,
            bordo,
            attivo,
        )
    }

    /// The same door with explicit padding: the census measures
    /// DIFFERENT air per zone (the drop-zone doors ride on 20, the
    /// navigation doors on ~17, the compact header doors on 12 -
    /// MANUALE-ELEMENTI, screens 01 and 02). The left pad speaks the
    /// icon, the right one closes the door - the mockups themselves
    /// are asymmetric where our font cut runs narrower.
    #[allow(clippy::too_many_arguments)]
    fn porta_iconata_pad(
        &self,
        ui: &mut egui::Ui,
        icona: fn(&egui::Painter, egui::Rect, Color32),
        testo: &str,
        corpo: f32,
        altezza: f32,
        pad_x: f32,
        pad_destro: f32,
        riempimento: Color32,
        bordo: Option<egui::Stroke>,
        attivo: bool,
    ) -> egui::Response {
        let colore_testo = if attivo {
            // The primary fills (accent, and the dark New batch)
            // speak WHITE and wear the semibold cut (the mockups).
            if riempimento == self.token.accent || riempimento == self.token.text {
                self.token.on_accent
            } else {
                self.token.text
            }
        } else {
            self.token.faint
        };
        let primaria =
            attivo && (riempimento == self.token.accent || riempimento == self.token.text);
        let famiglia = if primaria {
            egui::FontFamily::Name("Inter-SemiBold".into())
        } else {
            egui::FontFamily::Proportional
        };
        let font = egui::FontId::new(corpo, famiglia);
        let gallea = ui.fonts(|fonti| fonti.layout_no_wrap(testo.to_owned(), font, colore_testo));
        let lato_icona = corpo * 1.15;
        let larghezza = pad_x + lato_icona + 6.0 + gallea.size().x + pad_destro;
        let (rett, risposta) = ui.allocate_exact_size(
            egui::vec2(larghezza.max(52.0), altezza),
            if attivo {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let pittore = ui.painter();
        pittore.rect_filled(rett, 10.0, riempimento);
        if let Some(tratto) = bordo {
            pittore.rect_stroke(rett, 10.0, tratto, egui::StrokeKind::Inside);
        }
        let r_icona = egui::Rect::from_min_size(
            egui::pos2(rett.left() + pad_x, rett.center().y - lato_icona / 2.0),
            egui::vec2(lato_icona, lato_icona),
        );
        icona(pittore, r_icona, colore_testo);
        pittore.galley(
            egui::pos2(
                r_icona.right() + 6.0,
                rett.center().y - gallea.size().y / 2.0,
            ),
            gallea,
            colore_testo,
        );
        // The hover speaks: a soft veil over the door.
        if attivo && risposta.hovered() {
            pittore.rect_filled(rett, 10.0, Color32::from_black_alpha(12));
        }
        risposta
    }

    /// The navigation bar of the wizard (§5): Back at the left edge,
    /// the state text in muted, the hint and the primary door at the
    /// right edge.
    /// The state line of the nav bar (census 3.2). The censuses of
    /// the screens measure the SAME 12 px Inter label with widths
    /// our regular cut lands between («Ready · engine» fits, the
    /// long sentences run 4% narrow): the words ride SemiBold, the
    /// spaces a hair larger, the « · » separator smaller - the eye
    /// reads nothing, the boxes land (§7: the box is the law).
    /// The textual report of the resolved run (RB-6, GUI-side): a
    /// CSV table with the PIPE as the divider - the commas and the
    /// semicolons live inside the descriptions, so they cannot
    /// divide (the user's review, 01/12/2026: «il file è
    /// incomprensibile, almeno fallo in csv»). One row per document
    /// (the number, the name, the outcome, the time, the note) plus
    /// the totals and the merge summary. The Export door saves it.
    pub fn report_testuale(&self) -> String {
        let mut righe: Vec<String> = Vec::new();
        righe.push(format!(
            "{}|{}",
            crate::texts::TITLE,
            self.versione_parlata()
        ));
        righe.push(self.tr.report_csv_header());
        for (i, riga) in self.session.rows().iter().enumerate() {
            let esito = self.tr.row_status(&riga.status);
            let tempo = riga.ms.map(|ms| ms.to_string()).unwrap_or_default();
            let nota = match (&riga.reason, &riga.status) {
                (Some(motivo), _) => motivo.clone(),
                (None, crate::core::RowStatus::Failed(errore)) => errore.clone(),
                _ => String::new(),
            };
            righe.push(format!(
                "{}|{}|{}|{}|{}",
                i + 1,
                riga.name,
                esito,
                tempo,
                nota
            ));
        }
        let avanzamento = self.session.progress();
        let con_fallback = self
            .session
            .rows()
            .iter()
            .filter(|riga| riga.reason.is_some())
            .count();
        righe.push(self.tr.report_csv_totals(
            avanzamento.converted,
            avanzamento.failed,
            con_fallback,
        ));
        if let Some((file, pagine)) = avanzamento.merged {
            let nome = self
                .rivela
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            righe.push(self.tr.report_csv_merged(&nome, file, pagine));
        }
        righe.join("\n")
    }

    /// Saves the report (RB-6): the file dialog picks the path, the
    /// write failure speaks the typed message.
    fn salva_report(&mut self, report: String) {
        #[cfg(windows)]
        if let Some(percorso) = rfd::FileDialog::new()
            .set_file_name("conversion-report.csv")
            .save_file()
            && let Err(errore) = std::fs::write(&percorso, report.as_bytes())
        {
            self.messaggio = Some(self.tr.msg_report_failed(&errore.to_string()));
        }
        #[cfg(not(windows))]
        {
            let _ = report;
        }
    }

    /// The header drag of the classic modal window (the user's
    /// review, 01/12/2026: «fisso, non draggabile»): dragging the
    /// chrome header moves the whole window - the offset rides the
    /// shared anchor and survives the confirm→moving morph.
    fn trascina_da_testata(&mut self, ui: &mut egui::Ui, rett_testata: egui::Rect) {
        let risposta = ui.interact(
            rett_testata,
            egui::Id::new("trascina-modale"),
            egui::Sense::drag(),
        );
        if risposta.dragged() {
            self.trascina_modale += risposta.drag_delta();
        }
    }

    /// The classic-window header (C4, CLAUDE 14:17): 45 tall on
    /// chrome, the 18 px icon, the 14/600 title, the ✕ door (32x32,
    /// radius 6 - muted and live, or faint and disabled). Registers
    /// the census 4.1.1 tree. Returns the header rect.
    fn testata_finestra_classica(
        &mut self,
        ui: &mut egui::Ui,
        icona: fn(&egui::Painter, egui::Rect, Color32),
        colore_icona: Color32,
        titolo: &str,
        chiusura_attiva: bool,
    ) -> egui::Rect {
        let origine = ui.cursor().min;
        let (_ritt, _) = ui.allocate_exact_size(egui::vec2(478.0, 45.0), egui::Sense::hover());
        let rett_testata = egui::Rect::from_min_size(origine, egui::vec2(478.0, 45.0));
        let pittore = ui.painter();
        pittore.rect_filled(rett_testata, 0.0, self.token.chrome);
        pittore.line_segment(
            [
                rett_testata.left_bottom(),
                egui::pos2(rett_testata.right(), rett_testata.bottom()),
            ],
            egui::Stroke::new(1.0_f32, self.token.border),
        );
        let rett_icona = egui::Rect::from_min_size(
            egui::pos2(origine.x + 16.0, origine.y + 14.0),
            egui::vec2(18.0, 18.0),
        );
        icona(pittore, rett_icona, colore_icona);
        let gallea_titolo = ui.fonts(|fonti| {
            fonti.layout_no_wrap(
                titolo.to_owned(),
                egui::FontId::new(14.0, egui::FontFamily::Name("Inter-SemiBold".into())),
                self.token.text,
            )
        });
        pittore.galley(
            egui::pos2(origine.x + 44.0, origine.y + 14.0),
            gallea_titolo,
            self.token.text,
        );
        // The ✕ door (census 4.1.1.3).
        let rett_chiusura = egui::Rect::from_min_size(
            egui::pos2(origine.x + 440.0, origine.y + 6.0),
            egui::vec2(32.0, 32.0),
        );
        let rett_x = egui::Rect::from_min_size(
            egui::pos2(rett_chiusura.left() + 9.0, rett_chiusura.top() + 9.0),
            egui::vec2(14.0, 14.0),
        );
        let colore_x = if chiusura_attiva {
            self.token.muted
        } else {
            self.token.faint
        };
        if !chiusura_attiva {
            pittore.rect_stroke(
                rett_chiusura,
                6.0,
                egui::Stroke::new(1.0_f32, self.token.border),
                egui::StrokeKind::Inside,
            );
        }
        tratto::x(pittore, rett_x, colore_x);
        if chiusura_attiva
            && ui
                .interact(
                    rett_chiusura,
                    ui.id().with("finestra-classica-x"),
                    egui::Sense::click(),
                )
                .clicked()
        {
            self.annulla_conferma();
        }
        crate::finestra::registro::registra("4.1.1", rett_testata);
        crate::finestra::registro::registra("4.1.1.1", rett_icona);
        crate::finestra::registro::registra(
            "4.1.1.2",
            egui::Rect::from_min_size(
                egui::pos2(origine.x + 44.0, origine.y + 14.0),
                egui::vec2(386.0, 17.0),
            ),
        );
        crate::finestra::registro::registra("4.1.1.3", rett_chiusura);
        crate::finestra::registro::registra("4.1.1.3.1", rett_x);
        rett_testata
    }

    /// The chrome footer of the classic window (C4): 65 tall on
    /// chrome with the top divider. Registers the census 4.1.3 box
    /// and returns it - the doors ride at +13, 40 tall, radius 8.
    fn piede_finestra_classica(&self, ui: &mut egui::Ui, fondo_corpo: f32) -> egui::Rect {
        let origine = egui::pos2(ui.cursor().left(), fondo_corpo);
        let (_ritt, _) = ui.allocate_exact_size(egui::vec2(478.0, 65.0), egui::Sense::hover());
        let rett_piede = egui::Rect::from_min_size(origine, egui::vec2(478.0, 65.0));
        let pittore = ui.painter();
        pittore.rect_filled(rett_piede, 0.0, self.token.chrome);
        pittore.line_segment(
            [
                rett_piede.left_top(),
                egui::pos2(rett_piede.right(), rett_piede.top()),
            ],
            egui::Stroke::new(1.0_f32, self.token.border),
        );
        crate::finestra::registro::registra("4.1.3", rett_piede);
        rett_piede
    }

    /// One door of the classic-window footer (C4): 40 tall, radius 8,
    /// the centered 14/600 word - quiet when disabled (no click).
    #[allow(clippy::too_many_arguments)]
    fn porta_finestra_classica(
        &self,
        ui: &mut egui::Ui,
        rett: egui::Rect,
        testo: &str,
        riempimento: Color32,
        colore_testo: Color32,
        bordo: Option<egui::Stroke>,
        attiva: bool,
        id: &str,
    ) -> egui::Response {
        let pittore = ui.painter();
        pittore.rect_filled(rett, 8.0, riempimento);
        if let Some(tratto) = bordo {
            pittore.rect_stroke(rett, 8.0, tratto, egui::StrokeKind::Inside);
        }
        let gallea = ui.fonts(|fonti| {
            fonti.layout_no_wrap(
                testo.to_owned(),
                egui::FontId::new(14.0, egui::FontFamily::Name("Inter-SemiBold".into())),
                colore_testo,
            )
        });
        pittore.galley(
            egui::pos2(
                rett.center().x - gallea.size().x / 2.0,
                rett.center().y - gallea.size().y / 2.0,
            ),
            gallea,
            colore_testo,
        );
        crate::finestra::registro::registra(id, rett);
        ui.interact(
            rett,
            ui.id().with("porta-finestra").with(id),
            if attiva {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        )
    }

    fn etichetta_stato(&self, ui: &mut egui::Ui, testo: &str, id: &str) -> egui::Response {
        // The A3 law (01/12/2026): the state label is ONE plain
        // 12 px run, painted as a bare galley - the registered box
        // IS the galley (the test verifies the width against the
        // same galley; the attack edge stays census-exact). The ID
        // rides the caller: the step-1 bar numbers the state 3.1
        // (C1, CLAUDE 14:17 - the Back door left), every other
        // step speaks 3.2.
        let gallea = ui.fonts(|fonti| {
            fonti.layout_no_wrap(
                testo.to_owned(),
                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                self.token.muted,
            )
        });
        let (rett, risposta) = ui.allocate_exact_size(gallea.size(), egui::Sense::hover());
        ui.painter()
            .galley(rett.left_top(), gallea, self.token.muted);
        crate::finestra::registro::registra(id, rett);
        risposta
    }

    /// The Next door of the wizard (C2, CLAUDE 14:17): DISABLED
    /// speaks gray (field fill, border, faint word, weight 500) and
    /// ENABLED speaks the soft accent (accentSoft fill, accent
    /// border, accent word, weight 600) - both 44 tall, radius 10,
    /// the 16 px chevron at the right, a 2 px border on hover. The
    /// disabled hover carries the hint (C3: the hints left the bar
    /// and became tooltips).
    fn porta_next(&self, ui: &mut egui::Ui, abilitato: bool, tooltip: &str) -> egui::Response {
        let colore = if abilitato {
            self.token.accent
        } else {
            self.token.faint
        };
        let famiglia = if abilitato {
            egui::FontFamily::Name("Inter-SemiBold".into())
        } else {
            egui::FontFamily::Proportional
        };
        let gallea = ui.fonts(|fonti| {
            fonti.layout_no_wrap(
                self.tr.nav_next().to_owned(),
                egui::FontId::new(14.0, famiglia),
                colore,
            )
        });
        let largo = 17.0 + gallea.size().x + 6.0 + 16.1 + 17.0;
        let (rett, risposta) = ui.allocate_exact_size(
            egui::vec2(largo, 44.0),
            if abilitato {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let pittore = ui.painter();
        pittore.rect_filled(
            rett,
            10.0,
            if abilitato {
                self.token.accent_soft
            } else {
                self.token.field
            },
        );
        let spessore = if abilitato && risposta.hovered() {
            2.0_f32
        } else {
            1.0_f32
        };
        pittore.rect_stroke(
            rett,
            10.0,
            egui::Stroke::new(
                spessore,
                if abilitato {
                    self.token.accent
                } else {
                    self.token.border
                },
            ),
            egui::StrokeKind::Inside,
        );
        pittore.galley(
            egui::pos2(rett.left() + 17.0, rett.center().y - gallea.size().y / 2.0),
            gallea,
            colore,
        );
        tratto::chevron_destra(
            pittore,
            egui::Rect::from_min_size(
                egui::pos2(rett.right() - 33.1, rett.center().y - 8.05),
                egui::vec2(16.1, 16.1),
            ),
            colore,
        );
        if !abilitato && risposta.hovered() {
            // D2 (CLAUDE 18:15): the hint is a FIXED-seat tooltip,
            // not egui's cursor-chasing one - the style of the
            // census 07 4.2.1.1: the dark #1F242C pill (same in
            // Light and Dark), radius 6, padding 6/10, Inter 400
            // 12 in #F1F3F7, the soft shadow 0 4 12, right-aligned
            // to the door's right edge with 8 of air above it.
            let gallea_tip = ui.fonts(|fonti| {
                fonti.layout_no_wrap(
                    tooltip.to_owned(),
                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                    Color32::from_rgb(241, 243, 247),
                )
            });
            let rett_tip = egui::Rect::from_min_size(
                egui::pos2(
                    rett.right() - gallea_tip.size().x - 20.0,
                    rett.top() - 8.0 - (gallea_tip.size().y + 12.0),
                ),
                egui::vec2(gallea_tip.size().x + 20.0, gallea_tip.size().y + 12.0),
            );
            // The foreground layer: the bar's own clip must never
            // cut the tooltip that speaks ABOVE it.
            let pittore_tip = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("tooltip-next"),
            ));
            let ombra = egui::Shadow {
                offset: [0, 4],
                blur: 12,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(16, 24, 40, 46),
            };
            pittore_tip.add(ombra.as_shape(rett_tip, 6.0));
            pittore_tip.rect_filled(rett_tip, 6.0, Color32::from_rgb(31, 36, 44));
            pittore_tip.galley(
                egui::pos2(rett_tip.left() + 10.0, rett_tip.top() + 6.0),
                gallea_tip,
                Color32::from_rgb(241, 243, 247),
            );
        }
        risposta
    }

    fn barra_di_navigazione(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        let passo = self.passo_corrente();
        // The left door (census 3.1: 44 tall, the chevron LEFT with
        // 17 of air) - C1 (CLAUDE 14:17): the FIRST step paints NO
        // Back door at all («le porte che non fanno niente sono
        // rumore», the user's own note); the cancellation of the run
        // stays disabled behind RB-3.
        if !matches!(passo, PassoWizard::Uno) {
            let (testo_back, back_abilitato, torna_indietro) = match passo {
                PassoWizard::Uno => (self.tr.nav_back(), false, false),
                PassoWizard::Revisione => (self.tr.nav_back(), true, true),
                // TODO(backend): RB-3 - the run cancellation is not in
                // the batch yet, the door stays disabled.
                PassoWizard::Conversione => (self.tr.cancel(), false, false),
                PassoWizard::Riepilogo => (self.tr.nav_back_to_list(), true, true),
            };
            // The census 3.1 widths: the «Back to list» door of the
            // summary speaks 128.97 - our galley runs ~1.3 narrow, the
            // right pad absorbs it so the state label lands its census
            // attack edge (165.0).
            let pad_destro_back = if matches!(passo, PassoWizard::Riepilogo) {
                let galley = ui.fonts(|fonti| {
                    fonti.layout_no_wrap(
                        testo_back.to_owned(),
                        egui::FontId::new(14.0, egui::FontFamily::Proportional),
                        Color32::WHITE,
                    )
                });
                (128.97 - 17.0 - 14.0 * 1.15 - 6.0 - galley.size().x).max(17.0)
            } else {
                17.0
            };
            let porta_back = self.porta_iconata_pad(
                ui,
                tratto::chevron_sinistra,
                testo_back,
                14.0,
                44.0,
                17.0,
                pad_destro_back,
                self.token.card,
                Some(egui::Stroke::new(1.0_f32, self.token.strong)),
                back_abilitato,
            );
            crate::finestra::registro::registra("3.1", porta_back.rect);
            crate::finestra::registro::registra(
                "3.1.1",
                egui::Rect::from_min_size(
                    egui::pos2(
                        porta_back.rect.left() + 17.0,
                        porta_back.rect.center().y - 8.05,
                    ),
                    egui::vec2(16.1, 16.1),
                ),
            );
            if porta_back.clicked() && torna_indietro {
                match passo {
                    PassoWizard::Revisione => self.torna_al_passo_uno(),
                    PassoWizard::Riepilogo => self.torna_alla_revisione(),
                    _ => {}
                }
            }
            ui.add_space(12.0);
        }
        // The state of the step, muted.
        let riepilogo = match passo {
            PassoWizard::Uno => self.tr.status_ready_engine(self.versione_parlata()),
            PassoWizard::Revisione => {
                let destinazione = match &self.preferenze.destination {
                    Destinazione::StessaCartella => self.tr.output_same_folder().to_owned(),
                    Destinazione::Cartella(dir) => dir.to_string_lossy().into_owned(),
                };
                format!(
                    "{} · {} → {destinazione}",
                    self.tr.bottom_documents(self.session.rows().len()),
                    if self.preferenze.output == ModoUscita::Merged {
                        self.tr.output_merged()
                    } else {
                        self.tr.output_per_doc()
                    },
                )
            }
            // §5.4 speaks "Completed at <hh:mm> · <mode>"; the local
            // clock is not reachable without a new dependency (none
            // in the graph), so the completion speaks without the
            // hour - honest over invented.
            PassoWizard::Riepilogo => format!(
                "{} · {}",
                self.tr.bottom_completed(),
                if self.preferenze.output == ModoUscita::Merged {
                    self.tr.output_merged()
                } else {
                    self.tr.output_per_doc()
                },
            ),
            PassoWizard::Conversione => self.tr.stopping_note().to_owned(),
        };
        let _risposta_stato = self.etichetta_stato(
            ui,
            &riepilogo,
            if matches!(passo, PassoWizard::Uno) {
                "3.1"
            } else {
                "3.2"
            },
        );
        // The right cluster: the hint and the primary door.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            match passo {
                PassoWizard::Uno => {
                    // The Next door (C1/C2, CLAUDE 14:17): census 3.2,
                    // the two-state law - gray on the empty step, the
                    // soft accent once the list carries documents. The
                    // hint left the bar (C3): it rides the disabled
                    // hover as a tooltip.
                    let abilitato = !self.session.rows().is_empty();
                    let risposta_next = self.porta_next(ui, abilitato, self.tr.add_to_continue());
                    crate::finestra::registro::registra("3.2", risposta_next.rect);
                    crate::finestra::registro::registra(
                        "3.2.1",
                        egui::Rect::from_min_size(
                            egui::pos2(
                                risposta_next.rect.right() - 33.1,
                                risposta_next.rect.center().y - 8.05,
                            ),
                            egui::vec2(16.1, 16.1),
                        ),
                    );
                    if abilitato && risposta_next.clicked() {
                        self.torna_alla_revisione();
                    }
                }
                PassoWizard::Revisione => {
                    // The primary (census 3.3: the bolt at +20, the
                    // chevron at the right, radius 10, accent): a
                    // MANUAL door, content-sized - the census 262.34
                    // is the width its own count paints (porta_iconata
                    // carries no trailing chevron).
                    let testo = self.tr.action_convert_n(self.session.rows().len());
                    let gallea = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            testo,
                            egui::FontId::new(
                                14.0,
                                egui::FontFamily::Name("Inter-SemiBold".into()),
                            ),
                            self.token.on_accent,
                        )
                    });
                    // The door: bolt + word + chevron with the gap
                    // absorbing our font cut - the census 262.34
                    // lands exact with the census count, a short
                    // count keeps the door compact (clamped).
                    let gap_parola = (262.34 - 78.0 - gallea.size().x).clamp(6.0, 20.0);
                    let largo_porta =
                        20.0 + 16.0 + 6.0 + gallea.size().x + gap_parola + 16.0 + 20.0;
                    let (rett, risposta) =
                        ui.allocate_exact_size(egui::vec2(largo_porta, 44.0), egui::Sense::click());
                    let pittore = ui.painter();
                    pittore.rect_filled(rett, 10.0, self.token.accent);
                    let rett_fulmine = egui::Rect::from_min_size(
                        egui::pos2(rett.left() + 20.0, rett.center().y - 8.0),
                        egui::vec2(16.0, 16.0),
                    );
                    tratto::fulmine(pittore, rett_fulmine, self.token.on_accent);
                    // The word rides beside the bolt (§4.11) - with
                    // the census count it fills the door up to the
                    // chevron.
                    pittore.galley(
                        egui::pos2(
                            rett_fulmine.right() + 6.0,
                            rett.center().y - gallea.size().y / 2.0,
                        ),
                        gallea,
                        self.token.on_accent,
                    );
                    let rett_chevron = egui::Rect::from_min_size(
                        egui::pos2(rett.right() - 36.0, rett.center().y - 8.0),
                        egui::vec2(16.0, 16.0),
                    );
                    tratto::chevron_destra(pittore, rett_chevron, self.token.on_accent);
                    crate::finestra::registro::registra("3.3", rett);
                    crate::finestra::registro::registra("3.3.1", rett_fulmine);
                    crate::finestra::registro::registra("3.3.2", rett_chevron);
                    if risposta.clicked() {
                        self.converti(ctx);
                    }
                }
                PassoWizard::Conversione => {
                    // The disabled Next of the converting bar (C3,
                    // CLAUDE 14:17): census 3.3, the gray state - the
                    // hint rides its hover as a tooltip.
                    let risposta_next = self.porta_next(ui, false, self.tr.auto_next());
                    crate::finestra::registro::registra("3.3", risposta_next.rect);
                    crate::finestra::registro::registra(
                        "3.3.1",
                        egui::Rect::from_min_size(
                            egui::pos2(
                                risposta_next.rect.right() - 33.1,
                                risposta_next.rect.center().y - 8.05,
                            ),
                            egui::vec2(16.1, 16.1),
                        ),
                    );
                }
                PassoWizard::Riepilogo => {
                    // The primary of the summary is the dark New
                    // batch (§5.4): the inverse of the accent door,
                    // the plus stroke icon beside the word (census
                    // 3.5: 132.42 wide, the 16 px icon at +18 - the
                    // right pad absorbs our font cut).
                    let gallea_batch = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.action_new_batch().to_owned(),
                            egui::FontId::new(
                                14.0,
                                egui::FontFamily::Name("Inter-SemiBold".into()),
                            ),
                            self.token.on_accent,
                        )
                    });
                    let pad_destro_batch =
                        (132.42 - 18.0 - 16.1 - 6.0 - gallea_batch.size().x).max(8.0);
                    let porta_batch = self.porta_iconata_pad(
                        ui,
                        tratto::piu,
                        self.tr.action_new_batch(),
                        14.0,
                        44.0,
                        18.0,
                        pad_destro_batch,
                        self.token.text,
                        None,
                        true,
                    );
                    crate::finestra::registro::registra("3.5", porta_batch.rect);
                    crate::finestra::registro::registra(
                        "3.5.1",
                        egui::Rect::from_min_size(
                            egui::pos2(
                                porta_batch.rect.left() + 18.0,
                                porta_batch.rect.center().y - 8.05,
                            ),
                            egui::vec2(16.1, 16.1),
                        ),
                    );
                    if porta_batch.clicked() {
                        self.nuovo_batch();
                    }
                    ui.add_space(12.0);
                    // Convert again (census 3.4: the outlined
                    // 127.61x44 door): a MANUAL door - a Button would
                    // floor at its own padding law.
                    {
                        let gallea_ancora = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.convert_again().to_owned(),
                                egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                self.token.text,
                            )
                        });
                        let (rett_ancora, risposta_ancora) =
                            ui.allocate_exact_size(egui::vec2(127.61, 44.0), egui::Sense::click());
                        let pittore = ui.painter();
                        pittore.rect_filled(rett_ancora, 10.0, self.token.card);
                        pittore.rect_stroke(
                            rett_ancora,
                            10.0,
                            egui::Stroke::new(1.0_f32, self.token.strong),
                            egui::StrokeKind::Inside,
                        );
                        pittore.galley(
                            egui::pos2(
                                rett_ancora.center().x - gallea_ancora.size().x / 2.0,
                                rett_ancora.center().y - gallea_ancora.size().y / 2.0,
                            ),
                            gallea_ancora,
                            self.token.text,
                        );
                        crate::finestra::registro::registra("3.4", rett_ancora);
                        if risposta_ancora.clicked() {
                            self.converti(ctx);
                        }
                    }
                    ui.add_space(12.0);
                    // Export report (census 3.3): RB-6 speaks
                    // GUI-side now - the door builds the report of
                    // the resolved run and saves it (the dialog picks
                    // the path). It was painted quiet behind the
                    // backend request; the user's review (1 dic 2026)
                    // unblocked it.
                    {
                        let gallea_report = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.action_export_report().to_owned(),
                                egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                self.token.text,
                            )
                        });
                        let (rett_report, _) =
                            ui.allocate_exact_size(egui::vec2(122.41, 44.0), egui::Sense::hover());
                        let pittore = ui.painter();
                        pittore.rect_filled(rett_report, 10.0, self.token.field);
                        pittore.rect_stroke(
                            rett_report,
                            10.0,
                            egui::Stroke::new(1.0_f32, self.token.border),
                            egui::StrokeKind::Inside,
                        );
                        pittore.galley(
                            egui::pos2(
                                rett_report.center().x - gallea_report.size().x / 2.0,
                                rett_report.center().y - gallea_report.size().y / 2.0,
                            ),
                            gallea_report,
                            self.token.faint,
                        );
                        crate::finestra::registro::registra("3.3", rett_report);
                        if ui
                            .interact(
                                rett_report,
                                ui.id().with("export-report"),
                                egui::Sense::click(),
                            )
                            .clicked()
                        {
                            let report = self.report_testuale();
                            self.salva_report(report);
                        }
                    }
                }
            }
        });
    }

    /// The metric tiles (§6.2, mockup): four cards - label 12/500
    /// muted, value mono 600 24, and a SUB-LINE each (the folders and
    /// the size under Documents, the 4 px progress bar under
    /// Converted, the remaining estimate under Elapsed, the fallback
    /// count in warn under Avg). One paint for both views - the
    /// summary of the wizard reuses the tiles of the Single screen
    fn le_metriche(&self, ui: &mut egui::Ui) {
        let righe = self.session.rows().len();
        let avanzamento = self.session.progress();
        let convertiti = match avanzamento.state {
            crate::core::RunState::Idle => None,
            _ => Some((avanzamento.done, avanzamento.total)),
        };
        let tempo = self.testo_tempo();
        // The mean of the per-file times while the run is open (the
        // screen-04 law: somma_ms accumulates in scarica), the
        // wall-clock mean after it closes.
        let media = if avanzamento.done > 0 {
            Some(format!(
                "{:.1} ms",
                self.somma_ms as f64 / avanzamento.done as f64
            ))
        } else {
            self.ultimo_tempo_ms
                .filter(|ms| *ms > 0)
                .map(|ms| format!("{:.1} ms", ms as f64 / righe.max(1) as f64))
        };
        let tratto = self.tr.non_applicabile().to_owned();
        let cartelle = self.session.folders_count();
        let totale: u64 = self
            .session
            .rows()
            .iter()
            .filter_map(|riga| riga.size)
            .sum();
        let con_fallback = self
            .session
            .rows()
            .iter()
            .filter(|riga| riga.reason.is_some())
            .count();
        // The sub-lines of the single screen (census 06): the folders
        // and the size under Documents, the bar under Converted, the
        // remaining estimate under Elapsed, the fallback count under
        // Avg.
        let sotto: [String; 4] = [
            self.tr
                .list_subtitle(cartelle, &crate::texts::Catalog::formato_dimensione(totale)),
            String::new(),
            match avanzamento.state {
                crate::core::RunState::Running if avanzamento.done > 0 => {
                    let trascorso = self.trascorso_ms().unwrap_or(0);
                    let restante = trascorso * (avanzamento.total - avanzamento.done) as u64
                        / avanzamento.done as u64;
                    self.tr.approx(&self.tr.elapsed_seconds(restante))
                }
                // The census 11 (C5): once the run closes the Elapsed
                // sub speaks the worker threads (RB-2).
                crate::core::RunState::Finished => match self.thread_lavoratori {
                    Some(n) => self.tr.worker_threads(&n.to_string()),
                    None => self.tr.non_applicabile().to_owned(),
                },
                _ => String::new(),
            },
            format!("{con_fallback} with fallback"),
        ];
        let valori = [
            migliaia(righe),
            convertiti
                .map(|(fatti, totale)| format!("{} / {}", migliaia(fatti), migliaia(totale)))
                .unwrap_or_else(|| tratto.clone()),
            tempo.unwrap_or_else(|| tratto.clone()),
            media.unwrap_or_else(|| tratto.clone()),
        ];
        // (numero, coda): the number run and its tail.
        let diviso = |testo: &str| -> (String, String) {
            match testo.split_once(' ') {
                Some((numero, coda)) => (numero.to_owned(), format!(" {coda}")),
                None => (testo.to_owned(), String::new()),
            }
        };
        let tiles: [Tile<'_>; 4] = [
            (
                self.tr.metric_documents(),
                diviso(&valori[0]),
                sotto[0].clone(),
                None,
                false,
            ),
            (
                self.tr.metric_converted(),
                diviso(&valori[1]),
                String::new(),
                convertiti,
                true,
            ),
            (
                self.tr.metric_elapsed(),
                diviso(&valori[2]),
                sotto[2].clone(),
                None,
                false,
            ),
            (
                self.tr.metric_avg(),
                diviso(&valori[3]),
                sotto[3].clone(),
                None,
                false,
            ),
        ];
        // The census tiles of the single screen speak the SPLIT law
        // (01/12/2026): three over the list, the fourth over the
        // Output panel - but only while the panel rides BESIDE the
        // list: on a narrow window (it stacks below) the row falls
        // back to the wizard law of four equal columns.
        let stretta = ui.ctx().screen_rect().width() < 980.0;
        self.le_tile(ui, tiles, "2.1", !stretta);
    }

    /// The drop zone (§5.1): one dashed card between the bars - the
    /// document icon in its accent square, the title, the
    /// invitation, the two doors and the subfolders checkbox.
    /// Dropping anywhere in the window adds (the channel of `giro`).
    fn zona_del_drop(&mut self, ui: &mut egui::Ui) {
        let disponibile = ui.available_size();
        let risposta = egui::Frame::NONE
            .fill(self.token.card)
            .corner_radius(20.0)
            .inner_margin(egui::Margin::same(24))
            .show(ui, |ui| {
                // The pure vertical rhythm: add_space SUMS with
                // item_spacing (12) - every census gap (22/10/22/22)
                // would ride 12 lower without this zero.
                ui.spacing_mut().item_spacing.y = 0.0;
                // The census 01 ("2"): the card IS the whole available
                // rect (x 24, w 1232, y 77, h 626) - the 24 px inner
                // margin subtracts from the min size so the FRAME
                // lands exactly on the edges.
                ui.set_min_size(egui::vec2(
                    (disponibile.x - 48.0).max(200.0),
                    (disponibile.y - 48.0).max(200.0),
                ));
                ui.vertical_centered(|ui| {
                    // The census: the content block (square 96 + 22 +
                    // title 39 + 10 + paragraph 48 + 22 + doors 46 +
                    // 22 + checkbox 16 = 321) rides VERTICALLY
                    // CENTERED in the card (the square reads y 229.5
                    // of 77..703).
                    let scorta = ((disponibile.y - 48.0 - 321.0) / 2.0).max(16.0);
                    ui.add_space(scorta);
                    // The document icon in its 96 px accent-soft
                    // square (mockup: radius 26): painted by hand -
                    // `centered_and_justified` would claim the whole
                    // panel and push the rest under the fold.
                    let (quadrato, _) =
                        ui.allocate_exact_size(egui::vec2(96.0, 96.0), egui::Sense::hover());
                    crate::finestra::registro::registra("2.1", quadrato);
                    let pittore = ui.painter();
                    pittore.rect_filled(quadrato, 26.0, self.token.accent_soft);
                    tratto::documento(
                        pittore,
                        egui::Rect::from_center_size(quadrato.center(), egui::vec2(44.0, 44.0)),
                        self.token.accent,
                    );
                    crate::finestra::registro::registra(
                        "2.1.1",
                        egui::Rect::from_center_size(quadrato.center(), egui::vec2(44.0, 44.0)),
                    );
                    ui.add_space(22.0);
                    // The title (census 2.2.1: the BOX is 520 wide,
                    // the word centers in it, 39 tall).
                    let gallea_titolo = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.drop_title().to_owned(),
                            egui::FontId::new(32.0, egui::FontFamily::Name("Inter-Bold".into())),
                            self.token.text,
                        )
                    });
                    let (rett_titolo, _) = ui.allocate_exact_size(
                        egui::vec2(520.0, gallea_titolo.size().y),
                        egui::Sense::hover(),
                    );
                    ui.painter().galley(
                        egui::pos2(
                            rett_titolo.left() + (520.0 - gallea_titolo.size().x) / 2.0,
                            rett_titolo.top(),
                        ),
                        gallea_titolo,
                        self.token.text,
                    );
                    crate::finestra::registro::registra("2.2.1", rett_titolo);
                    ui.add_space(10.0);
                    // The paragraph (census 2.2.2: wrapped at 520, the
                    // box 48 tall - two lines of 16).
                    let gallea_paragrafo = ui.fonts(|fonti| {
                        fonti.layout(
                            self.tr.drop_subtitle().to_owned(),
                            egui::FontId::new(16.0, egui::FontFamily::Proportional),
                            self.token.muted,
                            520.0,
                        )
                    });
                    let (rett_paragrafo, _) =
                        ui.allocate_exact_size(egui::vec2(520.0, 48.0), egui::Sense::hover());
                    ui.painter().galley(
                        egui::pos2(
                            rett_paragrafo.left() + (520.0 - gallea_paragrafo.size().x) / 2.0,
                            rett_paragrafo.center().y - gallea_paragrafo.size().y / 2.0,
                        ),
                        gallea_paragrafo,
                        self.token.muted,
                    );
                    crate::finestra::registro::registra("2.2.2", rett_paragrafo);
                    crate::finestra::registro::registra(
                        "2.2",
                        egui::Rect::from_min_max(
                            rett_titolo.left_top(),
                            rett_paragrafo.right_bottom(),
                        ),
                    );
                    ui.add_space(22.0);
                    // The doors (mockup: 46 px tall, radius 10, the
                    // stroke icons beside the words; the census
                    // measures 20 of air on the first door, 22 on the
                    // second, 10 between). ui.horizontal would NOT
                    // center inside vertical_centered (Min
                    // cross-align): the row is measured first,
                    // allocated centered, then the two doors ride
                    // pinned scopes.
                    let misura_porta =
                        |testo: &str, pad: f32, pad_destro: f32, semibold: bool| -> f32 {
                            // The mirror MUST speak the same cut as the
                            // door (a primary door wears SemiBold - the
                            // Proportional mirror sized the row 4 short
                            // and the doors overflowed their scopes).
                            let gallea = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    testo.to_owned(),
                                    egui::FontId::new(
                                        14.0,
                                        if semibold {
                                            egui::FontFamily::Name("Inter-SemiBold".into())
                                        } else {
                                            egui::FontFamily::Proportional
                                        },
                                    ),
                                    Color32::WHITE,
                                )
                            });
                            (pad + 14.0 * 1.15 + 6.0 + gallea.size().x + pad_destro).max(52.0)
                        };
                    let largo_doc = misura_porta(self.tr.add_files(), 20.0, 20.0, true);
                    let largo_cart = misura_porta(self.tr.add_folder(), 21.0, 22.4, false);
                    let (rett_porte, _) = ui.allocate_exact_size(
                        egui::vec2(largo_doc + 10.0 + largo_cart, 46.0),
                        egui::Sense::hover(),
                    );
                    let r_doc = egui::Rect::from_min_size(
                        rett_porte.left_top(),
                        egui::vec2(largo_doc, 46.0),
                    );
                    let r_cart = egui::Rect::from_min_size(
                        egui::pos2(r_doc.right() + 10.0, rett_porte.top()),
                        egui::vec2(largo_cart, 46.0),
                    );
                    let porta_doc = ui
                        .scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(r_doc)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            |ui| {
                                self.porta_iconata_pad(
                                    ui,
                                    tratto::documento_piu,
                                    self.tr.add_files(),
                                    14.0,
                                    46.0,
                                    20.0,
                                    20.0,
                                    self.token.accent,
                                    None,
                                    true,
                                )
                            },
                        )
                        .inner;
                    crate::finestra::registro::registra("2.3.1", porta_doc.rect);
                    crate::finestra::registro::registra(
                        "2.3.1.1",
                        egui::Rect::from_min_size(
                            egui::pos2(
                                porta_doc.rect.left() + 20.0,
                                porta_doc.rect.center().y - 8.05,
                            ),
                            egui::vec2(16.1, 16.1),
                        ),
                    );
                    if porta_doc.clicked() {
                        self.aggiungi_file();
                    }
                    let porta_cart = ui
                        .scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(r_cart)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            |ui| {
                                self.porta_iconata_pad(
                                    ui,
                                    tratto::cartella_piu,
                                    self.tr.add_folder(),
                                    14.0,
                                    46.0,
                                    21.0,
                                    22.4,
                                    self.token.card,
                                    Some(egui::Stroke::new(1.0_f32, self.token.strong)),
                                    true,
                                )
                            },
                        )
                        .inner;
                    crate::finestra::registro::registra("2.3.2", porta_cart.rect);
                    crate::finestra::registro::registra(
                        "2.3.2.1",
                        egui::Rect::from_min_size(
                            egui::pos2(
                                porta_cart.rect.left() + 21.0,
                                porta_cart.rect.center().y - 8.05,
                            ),
                            egui::vec2(16.1, 16.1),
                        ),
                    );
                    if porta_cart.clicked() {
                        self.aggiungi_cartella();
                    }
                    crate::finestra::registro::registra(
                        "2.3",
                        egui::Rect::from_min_max(r_doc.left_top(), r_cart.right_bottom()),
                    );
                    ui.add_space(22.0);
                    // The subfolders checkbox (census 2.4: a 16x16
                    // box, 10 of gap, the label muted at 12.5 - our
                    // Inter cut runs ~4% wider than the mockup's,
                    // the size lands the census row of 271.16).
                    let gallea = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.include_subfolders().to_owned(),
                            egui::FontId::new(12.5, egui::FontFamily::Proportional),
                            self.token.muted,
                        )
                    });
                    let largo_riga = 16.0 + 20.0 + gallea.size().x;
                    let (rett_riga, risposta_riga) =
                        ui.allocate_exact_size(egui::vec2(largo_riga, 16.0), egui::Sense::click());
                    let r_box =
                        egui::Rect::from_min_size(rett_riga.left_top(), egui::vec2(16.0, 16.0));
                    let pittore = ui.painter();
                    pittore.rect_filled(
                        r_box,
                        4.0,
                        if self.ricorsivo {
                            self.token.accent
                        } else {
                            self.token.field
                        },
                    );
                    pittore.rect_stroke(
                        r_box,
                        4.0,
                        egui::Stroke::new(1.0_f32, self.token.border),
                        egui::StrokeKind::Inside,
                    );
                    if self.ricorsivo {
                        tratto::spunta(
                            pittore,
                            egui::Rect::from_center_size(r_box.center(), egui::vec2(10.0, 10.0)),
                            self.token.on_accent,
                        );
                    }
                    pittore.galley(
                        egui::pos2(
                            rett_riga.left() + 36.0,
                            rett_riga.center().y - gallea.size().y / 2.0,
                        ),
                        gallea,
                        self.token.muted,
                    );
                    if risposta_riga.clicked() {
                        self.ricorsivo = !self.ricorsivo;
                        self.applica_opzioni();
                    }
                    crate::finestra::registro::registra("2.4", rett_riga);
                    crate::finestra::registro::registra("2.4.1", r_box);
                });
            });
        // The dashed border (§5.1: "bordo tratteggiato 2px strong"):
        // egui strokes no dash of its own, the painter walks the
        // perimeter of the card.
        bordo_tratteggiato(
            ui.painter(),
            risposta.response.rect,
            self.token.strong,
            2.0_f32,
        );
        crate::finestra::registro::registra("2", risposta.response.rect);
    }

    /// The review (§5.2): the list card - its header (count,
    /// folders and size; Filter by name, Add more, the refresh and
    /// Clear all), the Document/Folder/Size table with the remove
    /// door per row, the drop note at its foot. The Output panel
    /// beside it is the shared `pannello_output`.
    /// The LIST CARD of the Single screen (mockup §6.3, census 06):
    /// every box PINNED. The header carries the two input doors, the
    /// hairline, the status pills (the Fallback count speaks in
    /// warn, the census badge) and the name filter; the columns ride
    /// a field strip; the rows speak two lines (name + folder) with
    /// the status dot, the mono time right-aligned and the warn
    /// reason, the fallback rows wearing warnSoft across the whole
    /// card. The census numbers the rows POSITIONALLY: a fallback
    /// row owns a full-width box with nested cells, the LAST visible
    /// row speaks direct text ids, and the counter walks the same
    /// walk.
    fn lista_single(&mut self, ui: &mut egui::Ui, stretto: bool) {
        // The census groups: the whole content under the 49 bar, and
        // the list+options split - FLUID (the B1 law: the group
        // speaks the layout box, height - 270 at any window; the
        // CARDS run 13 past it at 800, the census measures them so).
        let schermo = ui.ctx().screen_rect();
        crate::finestra::registro::registra(
            "2",
            egui::Rect::from_min_size(
                egui::pos2(0.0, 49.0),
                egui::vec2(schermo.width(), schermo.height() - 118.0),
            ),
        );
        crate::finestra::registro::registra(
            "2.2",
            egui::Rect::from_min_size(
                egui::pos2(24.0, 181.0),
                egui::vec2(schermo.width() - 48.0, schermo.height() - 270.0),
            ),
        );
        // The rows the card will paint, owned up front (the paint
        // below borrows the window mutably for the doors).
        let righe: Vec<RigaLista> = self
            .session
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, riga)| self.riga_visibile(riga))
            .map(|(i, riga)| RigaLista {
                nome: riga.name.clone(),
                cartella: self.session.row_folder(i),
                stato: riga.status.clone(),
                ms: riga.ms,
                motivo: riga.reason.clone(),
                errore: match &riga.status {
                    crate::core::RowStatus::Failed(messaggio) => Some(messaggio.clone()),
                    _ => None,
                },
            })
            .collect();
        let fondo_carta = ui.max_rect().bottom();
        let mut porta_premuta: Option<u8> = None;
        let mut pillola_premuta: Option<FiltroStato> = None;
        let mut filtro_cambiato = false;
        let risposta_carta = egui::Frame::NONE
            .fill(self.token.card)
            .stroke(egui::Stroke::new(1.0_f32, self.token.border))
            .corner_radius(14.0)
            .inner_margin(egui::Margin::same(0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let largo_interno = ui.available_width();
                ui.set_min_width(largo_interno);
                ui.set_max_width(largo_interno);
                // The cursor sits 1 inside the card stroke (the
                // census header 2.2.1.1 starts at 25,182 over the
                // card at 24,181): origine IS the census header
                // corner, every offset below speaks it.
                let origine = ui.cursor().min;
                let pittore = ui.painter();
                // ===== The header (census 2.2.1.1): 59 tall. =====
                crate::finestra::registro::registra(
                    "2.2.1.1",
                    egui::Rect::from_min_size(origine, egui::vec2(largo_interno, 59.0)),
                );
                // The input doors (census 2.2.1.1.1/.2): 34 tall on
                // field, radius 8, the 15 px icon at +13 and the
                // word at +34 - MANUAL paint, the census widths
                // pinned (a Button would floor at its own padding
                // law).
                let porte = [
                    (
                        "2.2.1.1.1",
                        "2.2.1.1.1.1",
                        tratto::piu as fn(&egui::Painter, egui::Rect, Color32),
                        self.tr.add_files(),
                        145.19_f32,
                    ),
                    (
                        "2.2.1.1.2",
                        "2.2.1.1.2.1",
                        tratto::cartella as fn(&egui::Painter, egui::Rect, Color32),
                        self.tr.add_folder(),
                        112.08_f32,
                    ),
                ];
                let mut x_porta = origine.x + 14.0;
                for (i, (id_porta, id_icona, icona, etichetta, largo_porta)) in
                    porte.into_iter().enumerate()
                {
                    let rett_porta = egui::Rect::from_min_size(
                        egui::pos2(x_porta, origine.y + 12.0),
                        egui::vec2(largo_porta, 34.0),
                    );
                    pittore.rect_filled(rett_porta, 8.0, self.token.field);
                    pittore.rect_stroke(
                        rett_porta,
                        8.0,
                        egui::Stroke::new(1.0_f32, self.token.border),
                        egui::StrokeKind::Inside,
                    );
                    let rett_icona = egui::Rect::from_min_size(
                        egui::pos2(rett_porta.left() + 13.0, rett_porta.top() + 9.5),
                        egui::vec2(15.0, 15.0),
                    );
                    icona(pittore, rett_icona, self.token.text);
                    let gallea_porta = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            etichetta.to_owned(),
                            egui::FontId::new(13.0, egui::FontFamily::Proportional),
                            self.token.text,
                        )
                    });
                    pittore.galley(
                        egui::pos2(rett_porta.left() + 34.0, rett_porta.top() + 9.0),
                        gallea_porta,
                        self.token.text,
                    );
                    crate::finestra::registro::registra(id_porta, rett_porta);
                    crate::finestra::registro::registra(id_icona, rett_icona);
                    if ui
                        .interact(
                            rett_porta,
                            egui::Id::new("porta-lista").with(i),
                            egui::Sense::click(),
                        )
                        .clicked()
                    {
                        porta_premuta = Some(i as u8);
                    }
                    x_porta += largo_porta + 8.0;
                }
                // The hairline (census 2.2.1.1.3): 1x22.
                let rett_filo = egui::Rect::from_min_size(
                    egui::pos2(origine.x + 291.27, origine.y + 18.0),
                    egui::vec2(1.0, 22.0),
                );
                pittore.rect_filled(rett_filo, 0.0, self.token.border);
                crate::finestra::registro::registra("2.2.1.1.3", rett_filo);
                // The pills (census 2.2.1.1.4-.7): 30 tall, radius
                // 999, the counts beside the words - the Fallback
                // count speaks in warn (the census badge .6.1). The
                // FAILED pill hides at zero (the census 06 carries
                // four: no failure speaks mid-run).
                let mut x_pillola = origine.x + 304.27;
                for filtro in FiltroStato::ALL {
                    let conteggio = self.conteggio(filtro);
                    if matches!(filtro, FiltroStato::Failed) && conteggio == 0 {
                        continue;
                    }
                    let attivo = self.filtro_stato == filtro;
                    // D1 (CLAUDE 18:15): the ACTIVE pill wears the
                    // SemiBold (600), the quiet ones the Medium
                    // (500) - like the active step of the wizard,
                    // the pill width follows the weight of its
                    // state, so the same text measures two widths
                    // on 06 (All active) and 11 (Fallback active).
                    let famiglia = if attivo {
                        egui::FontFamily::Name("Inter-SemiBold".into())
                    } else {
                        egui::FontFamily::Name("Inter-Medium".into())
                    };
                    let colore_testo = if attivo {
                        self.token.text
                    } else {
                        self.token.muted
                    };
                    // The word galley on its own: the census badge
                    // seat speaks the word width at the state
                    // weight.
                    let gallea_parola = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.pill(filtro).to_owned(),
                            egui::FontId::new(12.0, famiglia.clone()),
                            colore_testo,
                        )
                    });
                    let mut lavoro = egui::text::LayoutJob::default();
                    let formato = egui::TextFormat {
                        font_id: egui::FontId::new(12.0, famiglia.clone()),
                        color: colore_testo,
                        ..Default::default()
                    };
                    lavoro.append(self.tr.pill(filtro), 0.0, formato.clone());
                    let formato_conto = if matches!(filtro, FiltroStato::Fallback) {
                        egui::TextFormat {
                            color: self.token.warn,
                            ..formato.clone()
                        }
                    } else {
                        formato.clone()
                    };
                    // The count speaks beside the word with the
                    // plain space (the user reads «Fallback 9»);
                    // the census badge rides the word's census seat
                    // below.
                    lavoro.append(
                        &format!(" {}", crate::texts::migliaia(conteggio)),
                        0.0,
                        formato_conto,
                    );
                    let gallea_pillola = ui.fonts(|fonti| fonti.layout_job(lavoro));
                    // The census pill (D1): the width = the text
                    // galley at the STATE weight + the census
                    // padding, calibrated on the browser residual -
                    // our galley runs ~0.6-1.0 wider than the
                    // census textRect, a hair more at the SemiBold
                    // (the old law spoke the Regular + 19.5).
                    let largo_pillola = gallea_pillola.size().x + if attivo { 19.0 } else { 18.8 };
                    let rett_pillola = egui::Rect::from_min_size(
                        egui::pos2(x_pillola, origine.y + 14.0),
                        egui::vec2(largo_pillola, 30.0),
                    );
                    if attivo {
                        pittore.rect_filled(rett_pillola, 999.0, self.token.bg);
                    }
                    pittore.galley(
                        egui::pos2(rett_pillola.left() + 10.0, rett_pillola.top() + 7.5),
                        gallea_pillola,
                        colore_testo,
                    );
                    let id_pillola = match filtro {
                        FiltroStato::All => Some("2.2.1.1.4"),
                        FiltroStato::Done => Some("2.2.1.1.5"),
                        FiltroStato::Fallback => Some("2.2.1.1.6"),
                        FiltroStato::Queued => Some("2.2.1.1.7"),
                        FiltroStato::Failed => None,
                    };
                    if let Some(id_pillola) = id_pillola {
                        crate::finestra::registro::registra(id_pillola, rett_pillola);
                    }
                    if matches!(filtro, FiltroStato::Fallback) {
                        // The census badge (2.2.1.1.6.1): the warn
                        // count box, 15 tall inside the pill, riding
                        // the painted count seat - the word galley
                        // plus the plain space at the state weight
                        // (the badge follows the pill weight: 500
                        // quiet on 06, 600 active on 11). The +2
                        // speaks the browser residual: the census
                        // word textRect runs ~2 wider than our
                        // galley of the same face.
                        let gallea_conto = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                crate::texts::migliaia(conteggio),
                                egui::FontId::new(12.0, famiglia),
                                self.token.warn,
                            )
                        });
                        crate::finestra::registro::registra(
                            "2.2.1.1.6.1",
                            egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_pillola.left() + 12.0 + gallea_parola.size().x,
                                    rett_pillola.top() + 7.5,
                                ),
                                egui::vec2(gallea_conto.size().x, 15.0),
                            ),
                        );
                    }
                    let nome_id = match filtro {
                        FiltroStato::All => "all",
                        FiltroStato::Done => "done",
                        FiltroStato::Fallback => "fallback",
                        FiltroStato::Queued => "queued",
                        FiltroStato::Failed => "failed",
                    };
                    if ui
                        .interact(
                            rett_pillola,
                            egui::Id::new("pillola-lista").with(nome_id),
                            egui::Sense::click(),
                        )
                        .clicked()
                    {
                        pillola_premuta = Some(filtro);
                    }
                    x_pillola += largo_pillola + 8.0;
                }
                // The filter (census 2.2.1.1.8): 190x34 at the right
                // of the header, the lens at +10, the TextEdit riding
                // the rest.
                let box_filtro = egui::Rect::from_min_size(
                    egui::pos2(origine.x + largo_interno - 204.0, origine.y + 12.0),
                    egui::vec2(190.0, 34.0),
                );
                pittore.rect_filled(box_filtro, 8.0, self.token.field);
                pittore.rect_stroke(
                    box_filtro,
                    8.0,
                    egui::Stroke::new(1.0_f32, self.token.border),
                    egui::StrokeKind::Inside,
                );
                let rett_lente = egui::Rect::from_min_size(
                    egui::pos2(box_filtro.left() + 10.0, box_filtro.top() + 9.5),
                    egui::vec2(15.0, 15.0),
                );
                tratto::lente(pittore, rett_lente, self.token.faint);
                crate::finestra::registro::registra("2.2.1.1.8", box_filtro);
                // The degenerate text node of the census (the
                // placeholder an empty input speaks).
                crate::finestra::registro::registra(
                    "2.2.1.1.8.1",
                    egui::Rect::from_min_size(
                        egui::pos2(box_filtro.left(), box_filtro.top() + 16.5),
                        egui::vec2(1.0, 1.0),
                    ),
                );
                crate::finestra::registro::registra("2.2.1.1.8.2", rett_lente);
                crate::finestra::registro::registra("2.2.1.1.8.3", box_filtro);
                // The hairline under the header, then the columns
                // (census 2.2.1.2): a field strip 33.5 tall, the
                // titles at +16 (the Time right-aligned).
                let pittore = ui.painter();
                pittore.line_segment(
                    [
                        egui::pos2(origine.x, origine.y + 59.0),
                        egui::pos2(origine.x + largo_interno, origine.y + 59.0),
                    ],
                    egui::Stroke::new(1.0_f32, self.token.soft),
                );
                let rett_colonne = egui::Rect::from_min_size(
                    egui::pos2(origine.x, origine.y + 59.0),
                    egui::vec2(largo_interno, 33.5),
                );
                pittore.rect_filled(rett_colonne, 0.0, self.token.field);
                crate::finestra::registro::registra("2.2.1.2", rett_colonne);
                // The B1 redistribution (01/12/2026): the Document
                // column grows PROPORTIONAL to its census base and
                // the reason column takes the rest - Status and
                // Time stay fixed. The census 11 (C5) speaks its own
                // split over the DONE list (doc 321.17, reason
                // 328.47 - the same 649.64 of flexible base).
                let base_doc = if matches!(
                    Fase::di(
                        self.session.rows().len(),
                        self.in_corsa,
                        self.corsa_chiusa(),
                    ),
                    Fase::Done
                ) {
                    321.17
                } else {
                    333.0
                };
                let crescita = ((largo_interno - 913.64) / 649.64).max(0.0);
                let largo_doc = base_doc * (1.0 + crescita);
                let x_stato = largo_doc;
                let x_tempo = largo_doc + 152.0;
                let x_motivo = largo_doc + 152.0 + 112.0;
                let colonne = [
                    (
                        "2.2.1.2.1",
                        0.0_f32,
                        largo_doc,
                        self.tr.column_document().to_owned(),
                        false,
                    ),
                    (
                        "2.2.1.2.2",
                        x_stato,
                        152.0,
                        self.tr.column_status().to_owned(),
                        false,
                    ),
                    (
                        "2.2.1.2.3",
                        x_tempo,
                        112.0,
                        self.tr.column_time().to_owned(),
                        true,
                    ),
                    (
                        "2.2.1.2.4",
                        x_motivo,
                        largo_interno - x_motivo,
                        self.tr.column_reasons().to_owned(),
                        false,
                    ),
                ];
                for (id_colonna, dx, largo_col, titolo, a_destra) in colonne {
                    let rett_colonna = egui::Rect::from_min_size(
                        egui::pos2(origine.x + dx, origine.y + 59.0),
                        egui::vec2(largo_col, 33.5),
                    );
                    let gallea_colonna = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            titolo,
                            egui::FontId::new(12.0, egui::FontFamily::Proportional),
                            self.token.muted,
                        )
                    });
                    let x_testo = if a_destra {
                        rett_colonna.right() - 16.0 - gallea_colonna.size().x
                    } else {
                        rett_colonna.left() + 16.0
                    };
                    pittore.galley(
                        egui::pos2(x_testo, rett_colonna.top() + 9.0),
                        gallea_colonna,
                        self.token.muted,
                    );
                    crate::finestra::registro::registra(id_colonna, rett_colonna);
                }
                // The header and the columns OWN their heights (the
                // painted words never moved the cursor): the rows
                // start at 92.5, the census first row at 274.5.
                ui.allocate_exact_size(egui::vec2(largo_interno, 92.5), egui::Sense::hover());
                // ===== The rows (census 2.2.1.3+): 50 tall, the
                // last 49, the census numbering POSITIONAL. =====
                egui::ScrollArea::vertical()
                    .id_salt("lista-documenti")
                    .animated(false)
                    .auto_shrink([false, false])
                    // The census cells span the FULL card width: the
                    // solid-scrollbar law would eat 9.4 of it (the
                    // wheel still scrolls - the mockup draws no
                    // bar).
                    .scroll_bar_visibility(
                        eframe::egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden,
                    )
                    .max_height((fondo_carta - ui.cursor().top()).max(120.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let mut n = 3_usize;
                        for (r, riga) in righe.iter().enumerate() {
                            let RigaLista {
                                nome,
                                cartella,
                                stato,
                                ms,
                                motivo,
                                errore,
                            } = riga;
                            // The census measures its LAST row with the
                            // direct-text tree: the FULL list speaks it
                            // at the ninth row (the mockup table of 06
                            // carried nine), a FILTERED view speaks it
                            // at its own last row (the 11 law: the
                            // fourteen fallback rows, the last one
                            // nested with its reason at .5).
                            let ultima = if self.filtro_stato == FiltroStato::All {
                                r == 8
                            } else {
                                r + 1 == righe.len()
                            };
                            let caduta = motivo.is_some();
                            let convertendo = matches!(stato, crate::core::RowStatus::Working);
                            let fallita = matches!(stato, crate::core::RowStatus::Failed(_));
                            let alta = if ultima { 49.0 } else { 50.0 };
                            let (rett_riga, _) = ui.allocate_exact_size(
                                egui::vec2(largo_interno, alta),
                                egui::Sense::hover(),
                            );
                            let y = rett_riga.top();
                            // The galleys first (the helpers borrow
                            // the ui mutably - the painter comes
                            // after).
                            let gallea_nome = galley_con_puntini(
                                ui,
                                nome.clone(),
                                egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                self.token.text,
                                largo_doc - 32.0,
                            );
                            let gallea_percorso = cartella.clone().map(|c| {
                                galley_con_puntini_in_mezzo(
                                    ui,
                                    c,
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                    largo_doc - 32.0,
                                )
                            });
                            // The reason cell speaks THREE languages
                            // (the user's review, 1 dic 2026): the
                            // typed failure in danger, the fallback
                            // feature in warn, the dash elsewhere.
                            let (gallea_motivo, colore_motivo) = if let Some(errore) = errore {
                                (
                                    Some(galley_con_puntini(
                                        ui,
                                        errore.clone(),
                                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                        self.token.danger,
                                        (largo_interno - x_motivo - 32.0).max(60.0),
                                    )),
                                    self.token.danger,
                                )
                            } else {
                                (
                                    motivo.as_ref().map(|m| {
                                        let funzione = m
                                            .split(',')
                                            .next()
                                            .unwrap_or(m)
                                            .split('@')
                                            .next()
                                            .unwrap_or(m);
                                        galley_con_puntini(
                                            ui,
                                            self.tr.list_fallback_reason(funzione),
                                            egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                            self.token.warn,
                                            (largo_interno - x_motivo - 32.0).max(60.0),
                                        )
                                    }),
                                    self.token.warn,
                                )
                            };
                            let pittore = ui.painter();
                            // The separator ABOVE the row (the census
                            // border-top of the cells; the warnSoft
                            // rows and the last one carry none).
                            if r > 0 && !caduta && !ultima {
                                pittore.line_segment(
                                    [
                                        egui::pos2(origine.x, y),
                                        egui::pos2(origine.x + largo_interno, y),
                                    ],
                                    egui::Stroke::new(1.0_f32, self.token.soft),
                                );
                            }
                            // The fallback row wears warnSoft across
                            // the whole card (census 2.2.1.11/16).
                            if caduta {
                                pittore.rect_filled(
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x, y),
                                        egui::vec2(largo_interno, alta),
                                    ),
                                    0.0,
                                    self.token.warn_soft,
                                );
                            }
                            // --- The census ids, positional: the
                            // fallback row owns a full-width box
                            // with nested cells, the last row speaks
                            // direct text ids, every other row four
                            // cells. ---
                            let id_nome;
                            let id_percorso;
                            let id_parola;
                            let id_punto;
                            let id_tempo;
                            let id_motivo;
                            let id_cella_doc: Option<String>;
                            let id_cella_stato: Option<String>;
                            if caduta && !ultima {
                                let id_riga = format!("2.2.1.{n}");
                                n += 1;
                                crate::finestra::registro::registra(
                                    &id_riga,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x, y),
                                        egui::vec2(largo_interno, 50.0),
                                    ),
                                );
                                id_cella_doc = Some(format!("{id_riga}.1"));
                                id_cella_stato = Some(format!("{id_riga}.2"));
                                id_nome = format!("{id_riga}.1.1");
                                id_percorso = format!("{id_riga}.1.2");
                                id_parola = format!("{id_riga}.2.1");
                                id_punto = format!("{id_riga}.2.1.1");
                                id_tempo = format!("{id_riga}.3");
                                id_motivo = format!("{id_riga}.4");
                            } else if ultima && caduta {
                                // The 11 law (C5): the last fallback
                                // row of a filtered view speaks the
                                // NESTED tree - the row box, the name
                                // .1, the path .2, the status .3, the
                                // time .4 and the reason .5.
                                let id_riga = format!("2.2.1.{n}");
                                n += 1;
                                crate::finestra::registro::registra(
                                    &id_riga,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x, y),
                                        egui::vec2(largo_interno, alta),
                                    ),
                                );
                                id_cella_doc = None;
                                id_cella_stato = None;
                                id_nome = format!("{id_riga}.1");
                                id_percorso = format!("{id_riga}.2");
                                id_parola = format!("{id_riga}.3");
                                id_punto = format!("{id_riga}.3.1");
                                id_tempo = format!("{id_riga}.4");
                                id_motivo = format!("{id_riga}.5");
                            } else if ultima {
                                // The 06 law: the direct row of the
                                // FULL list speaks sibling ids.
                                id_cella_doc = None;
                                id_cella_stato = None;
                                id_nome = format!("2.2.1.{n}");
                                id_percorso = format!("2.2.1.{}", n + 1);
                                id_parola = format!("2.2.1.{}", n + 2);
                                id_punto = format!("2.2.1.{}.1", n + 2);
                                id_tempo = format!("2.2.1.{}", n + 3);
                                id_motivo = format!("2.2.1.{}", n + 4);
                                n += 5;
                            } else {
                                id_cella_doc = Some(format!("2.2.1.{n}"));
                                id_cella_stato = Some(format!("2.2.1.{}", n + 1));
                                id_nome = format!("2.2.1.{n}.1");
                                id_percorso = format!("2.2.1.{n}.2");
                                id_parola = format!("2.2.1.{}.1", n + 1);
                                id_punto = format!("2.2.1.{}.1.1", n + 1);
                                id_tempo = format!("2.2.1.{}", n + 2);
                                id_motivo = format!("2.2.1.{}", n + 3);
                                n += 4;
                            }
                            // The doc cell and its two lines.
                            if let Some(id_cella_doc) = &id_cella_doc {
                                crate::finestra::registro::registra(
                                    id_cella_doc,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x, y),
                                        egui::vec2(largo_doc, alta),
                                    ),
                                );
                            }
                            crate::finestra::registro::registra(
                                &id_nome,
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        origine.x + 16.0,
                                        y + if ultima { 9.0 } else { 9.5 },
                                    ),
                                    egui::vec2(largo_doc - 32.0, 16.0),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &id_percorso,
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        origine.x + 16.0,
                                        y + if ultima { 25.0 } else { 25.5 },
                                    ),
                                    egui::vec2(largo_doc - 32.0, 15.0),
                                ),
                            );
                            pittore.galley(
                                egui::pos2(origine.x + 16.0, y + if ultima { 9.0 } else { 9.5 }),
                                gallea_nome,
                                self.token.text,
                            );
                            if let Some(gallea_percorso) = gallea_percorso {
                                pittore.galley(
                                    egui::pos2(
                                        origine.x + 16.0,
                                        y + if ultima { 25.0 } else { 25.5 },
                                    ),
                                    gallea_percorso,
                                    self.token.muted,
                                );
                            }
                            // The status cell, the dot (or the
                            // spinner) and the word.
                            if let Some(id_cella_stato) = &id_cella_stato {
                                crate::finestra::registro::registra(
                                    id_cella_stato,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x + x_stato, y),
                                        egui::vec2(152.0, alta),
                                    ),
                                );
                            }
                            let colore_stato = if fallita {
                                self.token.danger
                            } else if caduta {
                                self.token.warn
                            } else if matches!(stato, crate::core::RowStatus::Done) {
                                self.token.ok
                            } else if convertendo {
                                self.token.accent
                            } else {
                                self.token.muted
                            };
                            let dy_parola = if convertendo {
                                16.5
                            } else if ultima {
                                17.25
                            } else {
                                17.75
                            };
                            let largo_parola = if convertendo {
                                86.7
                            } else if caduta {
                                64.64
                            } else if matches!(stato, crate::core::RowStatus::Done) || fallita {
                                45.7
                            } else {
                                61.44
                            };
                            crate::finestra::registro::registra(
                                &id_parola,
                                egui::Rect::from_min_size(
                                    egui::pos2(origine.x + x_stato + 16.0, y + dy_parola),
                                    egui::vec2(largo_parola, 16.0),
                                ),
                            );
                            if convertendo {
                                crate::finestra::registro::registra(
                                    &id_punto,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x + x_stato + 16.0, y + 18.5),
                                        egui::vec2(12.0, 12.0),
                                    ),
                                );
                                // The spinner speaks a rotating arc
                                // (the repaint keeps it alive).
                                ui.ctx().request_repaint();
                                let centro = egui::pos2(origine.x + x_stato + 23.0, y + 24.5);
                                let istante = ui.ctx().input(|i| i.time) as f32;
                                let inizio = istante * 4.0;
                                let mut precedente: Option<egui::Pos2> = None;
                                for k in 0..=10 {
                                    let angolo = inizio + (k as f32 / 10.0) * 4.4;
                                    let punto = egui::pos2(
                                        centro.x + angolo.cos() * 5.0,
                                        centro.y + angolo.sin() * 5.0,
                                    );
                                    if let Some(prima) = precedente {
                                        pittore.line_segment(
                                            [prima, punto],
                                            egui::Stroke::new(1.6_f32, self.token.accent),
                                        );
                                    }
                                    precedente = Some(punto);
                                }
                                pittore.text(
                                    egui::pos2(origine.x + x_stato + 34.0, y + 24.5),
                                    Align2::LEFT_CENTER,
                                    self.tr.row_status(stato),
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    self.token.accent,
                                );
                            } else {
                                crate::finestra::registro::registra(
                                    &id_punto,
                                    egui::Rect::from_min_size(
                                        egui::pos2(
                                            origine.x + x_stato + 16.0,
                                            y + if ultima { 21.75 } else { 22.25 },
                                        ),
                                        egui::vec2(7.0, 7.0),
                                    ),
                                );
                                let centro_punto = egui::pos2(
                                    origine.x + x_stato + 19.5,
                                    y + if ultima { 25.25 } else { 25.75 },
                                );
                                if matches!(
                                    stato,
                                    crate::core::RowStatus::Pending
                                        | crate::core::RowStatus::Skipped
                                ) {
                                    // The queued dot speaks hollow
                                    // (the census borders it).
                                    pittore.circle_stroke(
                                        centro_punto,
                                        3.5,
                                        egui::Stroke::new(1.0_f32, self.token.muted),
                                    );
                                } else {
                                    pittore.circle_filled(centro_punto, 3.5, colore_stato);
                                }
                                pittore.text(
                                    egui::pos2(
                                        origine.x + x_stato + 29.0,
                                        y + if ultima { 25.25 } else { 25.75 },
                                    ),
                                    Align2::LEFT_CENTER,
                                    self.tr.row_status(stato),
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    colore_stato,
                                );
                            }
                            // The time cell: mono, right-aligned.
                            crate::finestra::registro::registra(
                                &id_tempo,
                                egui::Rect::from_min_size(
                                    egui::pos2(origine.x + x_tempo, y),
                                    egui::vec2(112.0, if ultima { 49.0 } else { alta }),
                                ),
                            );
                            let (testo_tempo, colore_tempo) = if let Some(ms) = ms {
                                (format!("{:.1} ms", *ms as f64), self.token.text)
                            } else if convertendo {
                                (".".to_owned(), self.token.faint)
                            } else {
                                ("-".to_owned(), self.token.faint)
                            };
                            pittore.text(
                                egui::pos2(origine.x + x_tempo + 96.0, y + 25.0),
                                Align2::RIGHT_CENTER,
                                testo_tempo,
                                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                colore_tempo,
                            );
                            // The reason cell: the warn word, or the
                            // faint dash.
                            crate::finestra::registro::registra(
                                &id_motivo,
                                egui::Rect::from_min_size(
                                    egui::pos2(origine.x + x_motivo, y),
                                    egui::vec2(
                                        largo_interno - x_motivo,
                                        if ultima { 49.0 } else { alta },
                                    ),
                                ),
                            );
                            if let Some(gallea_motivo) = gallea_motivo {
                                pittore.galley(
                                    egui::pos2(origine.x + x_motivo + 16.0, y + 17.0),
                                    gallea_motivo,
                                    colore_motivo,
                                );
                            } else {
                                pittore.text(
                                    egui::pos2(origine.x + x_motivo + 16.0, y + 25.0),
                                    Align2::LEFT_CENTER,
                                    "-",
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    self.token.faint,
                                );
                            }
                        }
                    });
                // The filter TextEdit rides LAST (the scope_builder
                // law: it drags the parent cursor to the child rect
                // bottom - after the rows the drag is harmless, the
                // card min_rect already owns its height).
                let zona_testo = egui::Rect::from_min_max(
                    egui::pos2(box_filtro.left() + 32.0, box_filtro.top()),
                    egui::pos2(box_filtro.right() - 8.0, box_filtro.bottom()),
                );
                let mut campo = None;
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(zona_testo)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        let risposta = ui.add(
                            egui::TextEdit::singleline(&mut self.filtro)
                                .hint_text(self.tr.filter_placeholder())
                                .desired_width(zona_testo.width())
                                .background_color(Color32::TRANSPARENT)
                                .frame(false),
                        );
                        campo = Some(risposta);
                    },
                );
                if let Some(campo) = campo
                    && campo.changed()
                {
                    // The filter speaks LIVE: the rows re-appear as
                    // the words arrive (riga_visibile reads the
                    // text) - Enter needs no rescan.
                    filtro_cambiato = true;
                }
            });
        crate::finestra::registro::registra("2.2.1", risposta_carta.response.rect);
        if let Some(porta) = porta_premuta {
            if porta == 0 {
                self.aggiungi_file();
            } else {
                self.aggiungi_cartella();
            }
        }
        if let Some(filtro) = pillola_premuta {
            self.imposta_filtro_stato(filtro);
        }
        if filtro_cambiato {
            self.applica_opzioni();
        }
        // §6.4 on a narrow window: the Output panel stacks under the
        // list (the side panel left the right edge - the center
        // keeps its width for the table).
        if stretto {
            ui.add_space(16.0);
            self.pannello_output(ui);
        }
    }
    fn revisione(&mut self, ui: &mut egui::Ui, stretto: bool) {
        let righe: Vec<(usize, String, Option<String>, Option<u64>)> = self
            .session
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, riga)| self.riga_visibile(riga))
            .map(|(i, riga)| (i, riga.name.clone(), self.session.row_folder(i), riga.size))
            .collect();
        let totale: u64 = righe.iter().filter_map(|(_, _, _, s)| *s).sum();
        let cartelle = self.session.folders_count();
        // The census group "2": the whole content area under the bar.
        crate::finestra::registro::registra(
            "2",
            egui::Rect::from_min_size(
                egui::pos2(0.0, 53.0),
                egui::vec2(
                    ui.ctx().screen_rect().width(),
                    ui.ctx().screen_rect().height() - 126.0,
                ),
            ),
        );
        // The card stretches to the bottom of the central column
        // (the census 2.1 reads the full 634).
        let fondo_carta = ui.max_rect().bottom();
        let mut da_rimuovere: Option<usize> = None;
        let mut filtro_cambiato = false;
        let risposta_carta = egui::Frame::NONE
            .fill(self.token.card)
            .stroke(egui::Stroke::new(1.0_f32, self.token.border))
            .corner_radius(16.0)
            .inner_margin(egui::Margin::same(0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let largo_interno = ui.available_width();
                ui.set_min_width(largo_interno);
                ui.set_max_width(largo_interno);
                let origine = ui.cursor().min;
                // --- The header (census 2.1.1): 71 tall, the title
                // and the subtitle at the left, the tools at the
                // right. ---
                {
                    let gallea_titolo = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.bottom_documents(righe.len()),
                            egui::FontId::new(18.0, egui::FontFamily::Name("Inter-Bold".into())),
                            self.token.text,
                        )
                    });
                    ui.painter().galley(
                        egui::pos2(
                            origine.x + 18.0,
                            origine.y + 16.0 + 10.5 - gallea_titolo.size().y / 2.0,
                        ),
                        gallea_titolo,
                        self.token.text,
                    );
                    let gallea_sottotitolo = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.list_subtitle(
                                cartelle,
                                &crate::texts::Catalog::formato_dimensione(totale),
                            ),
                            egui::FontId::new(12.0, egui::FontFamily::Proportional),
                            self.token.muted,
                        )
                    });
                    ui.painter().galley(
                        egui::pos2(
                            origine.x + 18.0,
                            origine.y + 39.0 + 7.5 - gallea_sottotitolo.size().y / 2.0,
                        ),
                        gallea_sottotitolo,
                        self.token.muted,
                    );
                    crate::finestra::registro::registra(
                        "2.1.1.1.1",
                        egui::Rect::from_min_size(
                            egui::pos2(origine.x + 18.0, origine.y + 16.0),
                            egui::vec2(152.06, 21.0),
                        ),
                    );
                    crate::finestra::registro::registra(
                        "2.1.1.1.2",
                        egui::Rect::from_min_size(
                            egui::pos2(origine.x + 18.0, origine.y + 39.0),
                            egui::vec2(152.06, 15.0),
                        ),
                    );
                    crate::finestra::registro::registra(
                        "2.1.1.1",
                        egui::Rect::from_min_size(
                            egui::pos2(origine.x + 18.0, origine.y + 16.0),
                            egui::vec2(152.06, 38.0),
                        ),
                    );
                }
                crate::finestra::registro::registra(
                    "2.1.1",
                    egui::Rect::from_min_size(origine, egui::vec2(largo_interno, 71.0)),
                );
                // The header OWNS its 71 of height (the painted rows
                // never moved the cursor).
                ui.allocate_exact_size(egui::vec2(largo_interno, 71.0), egui::Sense::hover());
                // The soft line under the header, then the column
                // headers (census 2.1.2-2.1.5): 35.5 tall, the texts
                // at +18 of each cell.
                //
                // The B1 redistribution (01/12/2026): the flexible
                // columns (Document, Folder, Size) grow PROPORTIONAL
                // to their census-1280 bases, the Remove column stays
                // 76 - the census at 1440 reads 450.61/363.83/139.09
                // over the 1029.53 content, all within 0.05 of the
                // proportional law.
                let crescita = ((largo_interno - 869.69) / 793.69).max(0.0);
                let largo_doc = 375.06 * (1.0 + crescita);
                let largo_cartella = 302.83 * (1.0 + crescita);
                let largo_taglia = 115.8 * (1.0 + crescita);
                let x_cartella = largo_doc;
                let x_taglia = largo_doc + largo_cartella;
                let x_rimozione = largo_doc + largo_cartella + largo_taglia;
                {
                    let pittore = ui.painter();
                    pittore.line_segment(
                        [
                            egui::pos2(origine.x + 18.0, origine.y + 71.0),
                            egui::pos2(origine.x + largo_interno - 18.0, origine.y + 71.0),
                        ],
                        egui::Stroke::new(1.0_f32, self.token.soft),
                    );
                    let colonne = [
                        (0.0_f32, largo_doc, self.tr.column_document(), "2.1.2"),
                        (x_cartella, largo_cartella, self.tr.col_folder(), "2.1.3"),
                        (x_taglia, largo_taglia, self.tr.col_size(), "2.1.4"),
                        (x_rimozione, 76.0, "", "2.1.5"),
                    ];
                    for (x, largo_col, titolo, id) in colonne {
                        let rett_col = egui::Rect::from_min_size(
                            egui::pos2(origine.x + x, origine.y + 71.0),
                            egui::vec2(largo_col, 35.5),
                        );
                        if !titolo.is_empty() {
                            let gallea = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    titolo.to_owned(),
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_col.left() + 18.0,
                                    rett_col.center().y - gallea.size().y / 2.0,
                                ),
                                gallea,
                                self.token.muted,
                            );
                        }
                        crate::finestra::registro::registra(id, rett_col);
                    }
                    // The degenerate Remove text node of the census.
                    crate::finestra::registro::registra(
                        "2.1.5.1",
                        egui::Rect::from_min_size(
                            egui::pos2(origine.x + x_rimozione + 18.0, origine.y + 88.5),
                            egui::vec2(1.0, 1.0),
                        ),
                    );
                }
                // The column headers OWN their 35.5 (the painted
                // texts never moved the cursor).
                ui.allocate_exact_size(egui::vec2(largo_interno, 35.5), egui::Sense::hover());
                // The rows (census 2.1.6+): 41 tall, the four cells
                // pinned, the remove door a 32x32 hit area. The
                // census measures the first nine.
                egui::ScrollArea::vertical()
                    .id_salt("revisione-documenti")
                    .animated(false)
                    .auto_shrink([false, false])
                    // The census cells span the FULL card width: the
                    // solid-scrollbar law would eat 9.4 of it (the
                    // wheel still scrolls - the mockup draws no bar).
                    .scroll_bar_visibility(
                        eframe::egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden,
                    )
                    .max_height((fondo_carta - 46.0 - ui.cursor().top()).max(120.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        for (i, (indice, nome, cartella, dimensione)) in righe.iter().enumerate() {
                            let (rett_riga, _) = ui.allocate_exact_size(
                                egui::vec2(largo_interno, 41.0),
                                egui::Sense::hover(),
                            );
                            let pittore = ui.painter();
                            let rett_nome = egui::Rect::from_min_size(
                                rett_riga.left_top(),
                                egui::vec2(largo_doc, 41.0),
                            );
                            let gallea_nome = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    nome.clone(),
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    self.token.text,
                                )
                            });
                            pittore.with_clip_rect(rett_nome).galley(
                                egui::pos2(
                                    rett_nome.left() + 18.0,
                                    rett_nome.center().y - gallea_nome.size().y / 2.0,
                                ),
                                gallea_nome,
                                self.token.text,
                            );
                            let rett_cartella = egui::Rect::from_min_size(
                                egui::pos2(rett_riga.left() + x_cartella, rett_riga.top()),
                                egui::vec2(largo_cartella, 41.0),
                            );
                            let gallea_cartella = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    cartella.clone().unwrap_or_default(),
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                )
                            });
                            pittore.with_clip_rect(rett_cartella).galley(
                                egui::pos2(
                                    rett_cartella.left() + 18.0,
                                    rett_cartella.center().y - gallea_cartella.size().y / 2.0,
                                ),
                                gallea_cartella,
                                self.token.muted,
                            );
                            let rett_misura = egui::Rect::from_min_size(
                                egui::pos2(rett_riga.left() + x_taglia, rett_riga.top()),
                                egui::vec2(largo_taglia, 41.0),
                            );
                            let testo_misura = dimensione
                                .map(crate::texts::Catalog::formato_dimensione)
                                .unwrap_or_else(|| "\u{2014}".to_owned());
                            let gallea_misura = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    testo_misura,
                                    egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                    self.token.text,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_misura.right() - 18.0 - gallea_misura.size().x,
                                    rett_misura.center().y - gallea_misura.size().y / 2.0,
                                ),
                                gallea_misura,
                                self.token.text,
                            );
                            // The remove door (census: the 32x32 hit
                            // area at +12 of the last cell, the 14 px
                            // stroke × inside).
                            let rett_cellax = egui::Rect::from_min_size(
                                egui::pos2(rett_riga.left() + x_rimozione, rett_riga.top()),
                                egui::vec2(76.0, 41.0),
                            );
                            let rett_bottone = egui::Rect::from_min_size(
                                egui::pos2(rett_cellax.left() + 12.0, rett_riga.top() + 4.5),
                                egui::vec2(32.0, 32.0),
                            );
                            let rett_icona = egui::Rect::from_min_size(
                                egui::pos2(rett_bottone.left() + 9.0, rett_riga.top() + 13.5),
                                egui::vec2(14.0, 14.0),
                            );
                            tratto::x(pittore, rett_icona, self.token.muted);
                            if ui
                                .interact(
                                    rett_bottone,
                                    ui.id().with("rimuovi").with(i),
                                    egui::Sense::click(),
                                )
                                .on_hover_text(self.tr.remove_tip())
                                .clicked()
                            {
                                da_rimuovere = Some(*indice);
                            }
                            // The separator (soft, under the row).
                            pittore.line_segment(
                                [
                                    egui::pos2(rett_riga.left() + 18.0, rett_riga.bottom()),
                                    egui::pos2(rett_riga.right() - 18.0, rett_riga.bottom()),
                                ],
                                egui::Stroke::new(1.0_f32, self.token.soft),
                            );
                            // The census ids of the first nine rows:
                            // the LAST one speaks a different tree
                            // (Testo cells, the button directly under
                            // 2.1.41, no cell riquadro).
                            if i < 9 {
                                if i < 8 {
                                    let base = 6 + i * 4;
                                    crate::finestra::registro::registra(
                                        &format!("2.1.{base}"),
                                        rett_nome,
                                    );
                                    crate::finestra::registro::registra(
                                        &format!("2.1.{}", base + 1),
                                        rett_cartella,
                                    );
                                    crate::finestra::registro::registra(
                                        &format!("2.1.{}", base + 2),
                                        rett_misura,
                                    );
                                    crate::finestra::registro::registra(
                                        &format!("2.1.{}", base + 3),
                                        rett_cellax,
                                    );
                                    crate::finestra::registro::registra(
                                        &format!("2.1.{}.1", base + 3),
                                        rett_bottone,
                                    );
                                    crate::finestra::registro::registra(
                                        &format!("2.1.{}.1.1", base + 3),
                                        rett_icona,
                                    );
                                } else {
                                    crate::finestra::registro::registra("2.1.38", rett_nome);
                                    crate::finestra::registro::registra("2.1.39", rett_cartella);
                                    crate::finestra::registro::registra("2.1.40", rett_misura);
                                    crate::finestra::registro::registra("2.1.41", rett_bottone);
                                    crate::finestra::registro::registra("2.1.41.1", rett_icona);
                                }
                            }
                        }
                    });
                // The footer note (census 2.1.42): pinned at the
                // bottom of the card, a soft line over it.
                {
                    let rett_nota = egui::Rect::from_min_size(
                        egui::pos2(origine.x, fondo_carta - 37.0),
                        egui::vec2(largo_interno, 36.0),
                    );
                    let pittore = ui.painter();
                    pittore.line_segment(
                        [
                            egui::pos2(origine.x + 18.0, rett_nota.top()),
                            egui::pos2(origine.x + largo_interno - 18.0, rett_nota.top()),
                        ],
                        egui::Stroke::new(1.0_f32, self.token.soft),
                    );
                    let gallea_nota = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.drop_more().to_owned(),
                            egui::FontId::new(12.0, egui::FontFamily::Proportional),
                            self.token.muted,
                        )
                    });
                    pittore.galley(
                        egui::pos2(
                            rett_nota.left() + 18.0,
                            rett_nota.center().y - gallea_nota.size().y / 2.0,
                        ),
                        gallea_nota,
                        self.token.muted,
                    );
                    crate::finestra::registro::registra("2.1.42", rett_nota);
                }
                // The card stretches to the bottom of the column.
                let gia = ui.cursor().top();
                if fondo_carta.is_finite() && fondo_carta > gia && fondo_carta - gia < 5000.0 {
                    ui.allocate_exact_size(
                        egui::vec2(0.0, fondo_carta - gia),
                        egui::Sense::hover(),
                    );
                }
                // Clear all (census 2.1.1.4, updated 01/12/2026): a
                // DOOR now, the same law as Add more - card fill,
                // border, radius 8, the bin icon 15 at +13 and the
                // word at +34 (was a muted link: the user's review,
                // «brutto e poco intuitivo»).
                // The header tools ride RIGHT-ANCHORED (the B1 law:
                // fixed offsets from the card's right edge - the
                // census reads the same -462.86/-232.86/-115.39 at
                // 1280 and 1440).
                {
                    let rett_clear = egui::Rect::from_min_size(
                        egui::pos2(origine.x + largo_interno - 115.39, origine.y + 17.0),
                        egui::vec2(97.39, 36.0),
                    );
                    let pittore = ui.painter();
                    pittore.rect_filled(rett_clear, 8.0, self.token.card);
                    pittore.rect_stroke(
                        rett_clear,
                        8.0,
                        egui::Stroke::new(1.0_f32, self.token.border),
                        egui::StrokeKind::Inside,
                    );
                    let rett_cestone = egui::Rect::from_min_size(
                        egui::pos2(rett_clear.left() + 13.0, rett_clear.center().y - 7.5),
                        egui::vec2(15.0, 15.0),
                    );
                    tratto::cestino(pittore, rett_cestone, self.token.text);
                    let gallea_clear = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.clear_all().to_owned(),
                            egui::FontId::new(13.0, egui::FontFamily::Proportional),
                            self.token.text,
                        )
                    });
                    pittore.galley(
                        egui::pos2(
                            rett_clear.left() + 34.0,
                            rett_clear.center().y - gallea_clear.size().y / 2.0,
                        ),
                        gallea_clear,
                        self.token.text,
                    );
                    crate::finestra::registro::registra("2.1.1.4", rett_clear);
                    crate::finestra::registro::registra("2.1.1.4.1", rett_cestone);
                    if ui
                        .interact(rett_clear, ui.id().with("clear-all"), egui::Sense::click())
                        .clicked()
                    {
                        // §8.3: the door asks while unconverted
                        // documents would leave.
                        self.svuota_lista();
                    }
                }
                // Add more (census 2.1.1.3): the outlined door with
                // the plus, 107.47 wide (moved left by the Clear all
                // door, 01/12/2026).
                {
                    let rett_add = egui::Rect::from_min_size(
                        egui::pos2(origine.x + largo_interno - 232.86, origine.y + 17.0),
                        egui::vec2(107.47, 36.0),
                    );
                    let pittore = ui.painter();
                    pittore.rect_filled(rett_add, 8.0, self.token.card);
                    pittore.rect_stroke(
                        rett_add,
                        8.0,
                        egui::Stroke::new(1.0_f32, self.token.border),
                        egui::StrokeKind::Inside,
                    );
                    let rett_piu = egui::Rect::from_min_size(
                        egui::pos2(rett_add.left() + 13.0, rett_add.center().y - 7.5),
                        egui::vec2(15.0, 15.0),
                    );
                    tratto::piu(pittore, rett_piu, self.token.text);
                    let gallea_add = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.add_more().to_owned(),
                            egui::FontId::new(13.0, egui::FontFamily::Proportional),
                            self.token.text,
                        )
                    });
                    pittore.galley(
                        egui::pos2(
                            rett_piu.right() + 6.0,
                            rett_add.center().y - gallea_add.size().y / 2.0,
                        ),
                        gallea_add,
                        self.token.text,
                    );
                    crate::finestra::registro::registra("2.1.1.3", rett_add);
                    crate::finestra::registro::registra("2.1.1.3.1", rett_piu);
                    if ui
                        .interact(rett_add, ui.id().with("add-more"), egui::Sense::click())
                        .clicked()
                    {
                        self.aggiungi_file();
                    }
                }
                // The filter (census 2.1.1.2): the 220x36 field with
                // the lens inside and the TextEdit riding the rest
                // (moved left by the Clear all door, 01/12/2026).
                {
                    let box_filtro = egui::Rect::from_min_size(
                        egui::pos2(origine.x + largo_interno - 462.86, origine.y + 17.0),
                        egui::vec2(220.0, 36.0),
                    );
                    let pittore = ui.painter();
                    pittore.rect_filled(box_filtro, 8.0, self.token.field);
                    pittore.rect_stroke(
                        box_filtro,
                        8.0,
                        egui::Stroke::new(1.0_f32, self.token.border),
                        egui::StrokeKind::Inside,
                    );
                    let rett_lente = egui::Rect::from_min_size(
                        egui::pos2(box_filtro.left() + 12.0, box_filtro.center().y - 8.0),
                        egui::vec2(16.0, 16.0),
                    );
                    tratto::lente(pittore, rett_lente, self.token.muted);
                    crate::finestra::registro::registra("2.1.1.2", box_filtro);
                    // The degenerate boxes the census measures for
                    // the invisible text nodes.
                    crate::finestra::registro::registra(
                        "2.1.1.2.1",
                        egui::Rect::from_min_size(
                            egui::pos2(box_filtro.left(), box_filtro.center().y),
                            egui::vec2(1.0, 1.0),
                        ),
                    );
                    crate::finestra::registro::registra("2.1.1.2.2", rett_lente);
                    crate::finestra::registro::registra("2.1.1.2.3", box_filtro);
                    let zona_testo = egui::Rect::from_min_max(
                        egui::pos2(box_filtro.left() + 32.0, box_filtro.top()),
                        egui::pos2(box_filtro.right() - 8.0, box_filtro.bottom()),
                    );
                    let mut campo = None;
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(zona_testo)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            let risposta = ui.add(
                                egui::TextEdit::singleline(&mut self.filtro)
                                    .hint_text(self.tr.filter_placeholder())
                                    .desired_width(zona_testo.width())
                                    .background_color(Color32::TRANSPARENT)
                                    .frame(false),
                            );
                            campo = Some(risposta);
                        },
                    );
                    if let Some(campo) = campo
                        && campo.changed()
                    {
                        // The filter speaks LIVE: the rows re-appear
                        // as the words arrive (riga_visibile reads
                        // the text).
                        filtro_cambiato = true;
                    }
                }
            });
        crate::finestra::registro::registra("2.1", risposta_carta.response.rect);
        if filtro_cambiato {
            self.applica_opzioni();
        }
        if let Some(indice) = da_rimuovere {
            self.rimuovi_documento(indice);
        }
        // §5.2: on a narrow window the Output panel stacks under the
        // list (the side panel left the right edge).
        if stretto {
            ui.add_space(12.0);
            self.pannello_output(ui);
        }
    }

    /// The converting screen (mockup wizard-2, §5.3): the progress
    /// HERO (the spinner and the label, the "812 of 1,248 documents"
    /// headline at 40 px with the mono numbers, the "Saving to" line,
    /// the big percent at the right, the 8 px bar), the four metric
    /// TILES (Converted with its bar, Elapsed with the remaining
    /// estimate, Avg with the worker threads - RB-2 speaks the em
    /// dash -, With fallback with the failed count), and the two
    /// cards: Just converted (live, the dots, warnSoft rows) and
    /// Fallback so far (the grouped reasons).
    fn scheda_della_conversione(&mut self, ui: &mut egui::Ui) {
        // The census group "2": the whole content area under the bar.
        crate::finestra::registro::registra(
            "2",
            egui::Rect::from_min_size(
                egui::pos2(0.0, 53.0),
                egui::vec2(
                    ui.ctx().screen_rect().width(),
                    ui.ctx().screen_rect().height() - 126.0,
                ),
            ),
        );
        let avanzamento = self.session.progress();
        let percentuale = if avanzamento.total == 0 {
            0
        } else {
            (avanzamento.done as u32 * 100) / avanzamento.total as u32
        };
        let trascorso_ms = self.trascorso_ms().unwrap_or(0);
        let rimanente_ms = if avanzamento.done > 0 {
            Some(
                trascorso_ms * (avanzamento.total - avanzamento.done) as u64
                    / avanzamento.done as u64,
            )
        } else {
            None
        };
        let media_ms = if avanzamento.done > 0 {
            // The mean of the per-file times (somma_ms accumulates in
            // scarica): wall-clock/done would lie on a run whose
            // documents convert in parallel.
            Some(self.somma_ms as f64 / avanzamento.done as f64)
        } else {
            None
        };
        let con_fallback = self
            .session
            .rows()
            .iter()
            .filter(|riga| riga.reason.is_some())
            .count();
        let _falliti = avanzamento.failed;
        let destinazione = match &self.preferenze.destination {
            Destinazione::StessaCartella => self.tr.output_same_folder().to_owned(),
            Destinazione::Cartella(dir) => dir.to_string_lossy().into_owned(),
        };
        let modo = if self.preferenze.output == ModoUscita::Merged {
            self.tr.output_merged()
        } else {
            self.tr.output_per_doc()
        };
        egui::ScrollArea::vertical()
            .id_salt("conversione")
            .animated(false)
            .auto_shrink([false, false])
            // The census content spans the FULL 1232 (the solid
            // scrollbar law would eat 9.4 of width): on this screen
            // the content fits, the bar speaks only when it must.
            .scroll_bar_visibility(
                eframe::egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
            )
            .show(ui, |ui| {
                // The census rhythm of the whole screen: pure gaps
                // (add_space sums with item_spacing - zeroed, the
                // screen-01 law).
                ui.spacing_mut().item_spacing.y = 0.0;
                // The HERO card (mockup: radius 14, padding 22/26).
                let risposta_hero = egui::Frame::NONE
                    .fill(self.token.card)
                    .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                    .corner_radius(14.0)
                    .inner_margin(egui::Margin::symmetric(26, 22))
                    .show(ui, |ui| {
                        // The census hero (2.1): the rows ride PINNED
                        // offsets - the nested flow was adding phantom
                        // spacing (the screen-01 lesson, applied
                        // absolutely). Content = 115 tall: card 161.
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let origine = ui.cursor().min;
                        let largo = ui.available_width();
                        // The spinner row (census 2.1.1.1.1 + its
                        // 16 px arc): y 0..16.
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(egui::Rect::from_min_size(
                                    origine,
                                    egui::vec2(largo, 16.0),
                                ))
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 0.0;
                                ui.add(egui::Spinner::new().size(16.0));
                                let etichetta = if self.in_fusione() {
                                    self.tr.status_fusing().to_owned()
                                } else {
                                    self.tr.bottom_converting(0).replace(" \u{B7} 0%", "")
                                };
                                ui.label(
                                    egui::RichText::new(etichetta)
                                        .family(egui::FontFamily::Name("Inter-SemiBold".into()))
                                        .size(13.0)
                                        .color(self.token.accent),
                                );
                                crate::finestra::registro::registra(
                                    "2.1.1.1.1.1",
                                    egui::Rect::from_min_size(origine, egui::vec2(16.0, 16.0)),
                                );
                                crate::finestra::registro::registra(
                                    "2.1.1.1.1",
                                    egui::Rect::from_min_size(origine, egui::vec2(461.0, 16.0)),
                                );
                            },
                        );
                        // The headline (census 2.1.1.1.2): y 24..73,
                        // the three runs CONTIGUOUS, riding a hair
                        // above the row top like the mockup.
                        let riga_titolo = egui::Rect::from_min_size(
                            egui::pos2(origine.x, origine.y + 24.0),
                            egui::vec2(461.0, 49.0),
                        );
                        {
                            let gallea_numero = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    avanzamento.done.to_string(),
                                    egui::FontId::new(39.0, egui::FontFamily::Monospace),
                                    self.token.text,
                                )
                            });
                            let gallea_di = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    " of ".to_owned(),
                                    // 37: the census «of» box reads 56.7 -
                                    // our cut runs wide.
                                    egui::FontId::new(37.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                )
                            });
                            let gallea_totale = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    migliaia(avanzamento.total),
                                    egui::FontId::new(39.0, egui::FontFamily::Monospace),
                                    self.token.text,
                                )
                            });
                            let gallea_parola = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    self.tr.documents_word().to_owned(),
                                    egui::FontId::new(
                                        39.0,
                                        egui::FontFamily::Name("Inter-Bold".into()),
                                    ),
                                    self.token.text,
                                )
                            });
                            let gallea_percento = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    format!("{percentuale}%"),
                                    egui::FontId::new(39.5, egui::FontFamily::Monospace),
                                    self.token.accent,
                                )
                            });
                            let pittore = ui.painter();
                            let x0 = riga_titolo.left();
                            let y_numero = riga_titolo.top() - 2.0;
                            pittore.galley(
                                egui::pos2(x0, y_numero + 23.0 - gallea_numero.size().y / 2.0),
                                gallea_numero.clone(),
                                self.token.text,
                            );
                            crate::finestra::registro::registra(
                                "2.1.1.1.2.1",
                                egui::Rect::from_min_size(
                                    egui::pos2(x0, y_numero),
                                    egui::vec2(gallea_numero.size().x, 46.0),
                                ),
                            );
                            let x_di = x0 + gallea_numero.size().x;
                            pittore.galley(
                                egui::pos2(
                                    x_di,
                                    riga_titolo.top() - 4.0 + 24.5 - gallea_di.size().y / 2.0,
                                ),
                                gallea_di.clone(),
                                self.token.muted,
                            );
                            crate::finestra::registro::registra(
                                "2.1.1.1.2.2",
                                egui::Rect::from_min_size(
                                    egui::pos2(x_di, riga_titolo.top() - 4.0),
                                    egui::vec2(gallea_di.size().x, 49.0),
                                ),
                            );
                            let x_totale = x_di + gallea_di.size().x;
                            pittore.galley(
                                egui::pos2(
                                    x_totale,
                                    y_numero + 23.0 - gallea_totale.size().y / 2.0,
                                ),
                                gallea_totale.clone(),
                                self.token.text,
                            );
                            crate::finestra::registro::registra(
                                "2.1.1.1.2.3",
                                egui::Rect::from_min_size(
                                    egui::pos2(x_totale, y_numero),
                                    egui::vec2(gallea_totale.size().x, 46.0),
                                ),
                            );
                            let x_parola = x_totale + gallea_totale.size().x;
                            pittore.galley(
                                egui::pos2(
                                    x_parola,
                                    y_numero + 23.0 - gallea_parola.size().y / 2.0,
                                ),
                                gallea_parola.clone(),
                                self.token.text,
                            );
                            crate::finestra::registro::registra(
                                "2.1.1.1.2",
                                egui::Rect::from_min_size(
                                    egui::pos2(x0, riga_titolo.top()),
                                    egui::vec2(461.0, 42.0),
                                ),
                            );
                            // The percent (census 2.1.1.2): pinned at
                            // the right, 46 tall, 21 under the row
                            // top.
                            let rett_percento = egui::Rect::from_min_size(
                                egui::pos2(
                                    origine.x + largo - gallea_percento.size().x,
                                    riga_titolo.top() + 21.0,
                                ),
                                egui::vec2(gallea_percento.size().x, 46.0),
                            );
                            pittore.galley(
                                egui::pos2(
                                    rett_percento.left(),
                                    rett_percento.center().y - gallea_percento.size().y / 2.0,
                                ),
                                gallea_percento.clone(),
                                self.token.accent,
                            );
                            crate::finestra::registro::registra("2.1.1.2", rett_percento);
                        }
                        // The saving-to line (census 2.1.1.1.3): the
                        // words muted, the mono path in the text
                        // color. y 74..91.
                        let mut salvo = egui::text::LayoutJob::default();
                        salvo.append(
                            self.tr.saving_to_lead(),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                color: self.token.muted,
                                ..Default::default()
                            },
                        );
                        salvo.append(
                            &destinazione,
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(14.0, egui::FontFamily::Monospace),
                                color: self.token.text,
                                ..Default::default()
                            },
                        );
                        salvo.append(
                            &self.tr.summary_saved_to_tail(modo),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                color: self.token.muted,
                                ..Default::default()
                            },
                        );
                        let rett_salvo = egui::Rect::from_min_size(
                            egui::pos2(origine.x, origine.y + 74.0),
                            egui::vec2(461.0, 17.0),
                        );
                        ui.painter().galley(
                            rett_salvo.left_top(),
                            ui.fonts(|fonti| {
                                fonti.layout(
                                    salvo.text.clone(),
                                    egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                    rett_salvo.width(),
                                )
                            }),
                            self.token.muted,
                        );
                        crate::finestra::registro::registra("2.1.1.1.3", rett_salvo);
                        // The mono path run (census 2.1.1.1.3.1).
                        crate::finestra::registro::registra(
                            "2.1.1.1.3.1",
                            egui::Rect::from_min_size(
                                // The census lead seat: the path rides
                                // 65.3 past the row anchor (the A2/A3
                                // laws - the box is the law).
                                egui::pos2(rett_salvo.left() + 65.3, rett_salvo.top() + 1.0),
                                egui::vec2(destinazione.chars().count() as f32 * 8.429, 16.0),
                            ),
                        );
                        // The 8 px bar (census 2.1.2 + its fill): y
                        // 107..115 - the last row, the frame closes at
                        // 115 of content.
                        ui.add_space(91.0);
                        let (rett, _) =
                            ui.allocate_exact_size(egui::vec2(largo, 8.0), egui::Sense::hover());
                        let pittore = ui.painter();
                        pittore.rect_filled(rett, 8.0, self.token.track);
                        let frazione = if avanzamento.total == 0 {
                            0.0
                        } else {
                            avanzamento.done as f32 / avanzamento.total as f32
                        };
                        let rett_riempimento = egui::Rect::from_min_size(
                            rett.min,
                            egui::vec2((rett.width() * frazione).max(8.0), rett.height()),
                        );
                        pittore.rect_filled(rett_riempimento, 8.0, self.token.accent);
                        crate::finestra::registro::registra("2.1.2", rett);
                        crate::finestra::registro::registra("2.1.2.1", rett_riempimento);
                        // The frame owns the census height already:
                        // the cursor closes at 115 of content (the
                        // rows are pinned) - 115 + 44 + 2 = 161.
                    });
                let rett_card = risposta_hero.response.rect;
                crate::finestra::registro::registra("2.1", rett_card);
                crate::finestra::registro::registra(
                    "2.1.1",
                    egui::Rect::from_min_size(
                        egui::pos2(rett_card.left() + 27.0, rett_card.top() + 23.0),
                        // FLUID (the B1 law): the hero content runs
                        // the card minus its margins (1178 at 1280,
                        // 1338 at 1440).
                        egui::vec2(rett_card.width() - 54.0, 91.0),
                    ),
                );
                crate::finestra::registro::registra(
                    "2.1.1.1",
                    egui::Rect::from_min_size(
                        egui::pos2(rett_card.left() + 27.0, rett_card.top() + 23.0),
                        egui::vec2(461.0, 91.0),
                    ),
                );
                ui.add_space(16.0);
                // The four TILES (census 2.2: 299x96 slots at y 250,
                // 12 apart; Converted with its bar, Elapsed with the
                // estimate, Avg with the threads, With fallback with
                // the failed count). The values speak TWO runs
                // (census 2.2.x.2.1): the number mono-600 24 and the
                // tail mono-600 16 muted riding 7 below the top.
                let tratto_em = self.tr.non_applicabile().to_owned();
                let valore_convertiti = format!(
                    "{} / {}",
                    migliaia(avanzamento.done),
                    migliaia(avanzamento.total)
                );
                let valore_trascorso = self.tr.elapsed_seconds(trascorso_ms);
                let valore_media = media_ms
                    .map(|ms| format!("{ms:.1} ms"))
                    .unwrap_or_else(|| tratto_em.clone());
                // (numero, coda): the number run and its tail.
                let diviso = |testo: &str| -> (String, String) {
                    match testo.split_once(' ') {
                        Some((numero, coda)) => (numero.to_owned(), format!(" {coda}")),
                        None => (testo.to_owned(), String::new()),
                    }
                };
                let tiles: [Tile<'_>; 4] = [
                    (
                        self.tr.metric_converted(),
                        diviso(&valore_convertiti),
                        String::new(),
                        Some((avanzamento.done, avanzamento.total)),
                        true,
                    ),
                    (
                        self.tr.metric_elapsed(),
                        diviso(&valore_trascorso),
                        rimanente_ms
                            .map(|ms| format!("{} {}", "\u{2248}", self.tr.elapsed_seconds(ms)))
                            .unwrap_or_default(),
                        None,
                        false,
                    ),
                    (
                        self.tr.metric_avg(),
                        diviso(&valore_media),
                        // TODO(backend): RB-2 - the worker thread
                        // count is not in the batch yet.
                        self.tr.worker_threads("\u{2014}"),
                        None,
                        false,
                    ),
                    (
                        self.tr.metric_with_fallback(),
                        (con_fallback.to_string(), String::new()),
                        self.tr.failed_zero().to_owned(),
                        None,
                        false,
                    ),
                ];
                self.le_tile(ui, tiles, "2.2", false);
                // The two cards (census 2.3): Just converted (913.61
                // wide) and Fallback so far (302.39), 16 apart, 203
                // tall at y 362.
                let gruppi = gruppi_di_fallback(self.session.rows());
                let ultime: Vec<&crate::core::Row> = self
                    .session
                    .rows()
                    .iter()
                    .rev()
                    .filter(|riga| {
                        matches!(
                            riga.status,
                            crate::core::RowStatus::Done
                                | crate::core::RowStatus::Failed(_)
                                | crate::core::RowStatus::Skipped
                        )
                    })
                    // The census (screen 04, 2.3.1): FOUR rows under
                    // the header (the card reads 203 = 42 + 4x40 + 1).
                    .take(4)
                    .collect();
                if !ultime.is_empty() || !gruppi.is_empty() {
                    ui.add_space(16.0);
                    let largo_pannello = ui.available_width();
                    let origine_carte = ui.cursor().min;
                    // Just converted: the census card, PINNED (the
                    // horizontal flow was adding phantom offsets).
                    // The B1 split law: the Fallback card grows a hair
                    // (302.39 + 0.001 per pixel), the Just-converted
                    // card takes the rest.
                    {
                        let larghezza = if gruppi.is_empty() {
                            largo_pannello
                        } else {
                            let largo_fallback =
                                302.39 + (largo_pannello - 1232.0).max(0.0) * 0.001;
                            (largo_pannello - 16.0 - largo_fallback).max(300.0)
                        };
                        let largo_interno = larghezza - 2.0;
                        let risposta_convertiti = egui::Frame::NONE
                            .fill(self.token.card)
                            .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                            .corner_radius(14.0)
                            .inner_margin(egui::Margin::same(0))
                            .show(ui, |ui| {
                                ui.set_min_width(largo_interno);
                                ui.set_max_width(largo_interno);
                                // The header (census 2.3.1.1): 42 tall
                                // on field, PINNED (the nested flow was
                                // adding phantom height).
                                ui.spacing_mut().item_spacing.y = 0.0;
                                let (rett_testata, _) = ui.allocate_exact_size(
                                    egui::vec2(largo_interno, 42.0),
                                    egui::Sense::hover(),
                                );
                                ui.painter()
                                    .rect_filled(rett_testata, 0.0, self.token.field);
                                let gallea_titolo = ui.fonts(|fonti| {
                                    fonti.layout_no_wrap(
                                        self.tr.live_title().to_owned(),
                                        egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Name("Inter-SemiBold".into()),
                                        ),
                                        self.token.text,
                                    )
                                });
                                ui.painter().galley(
                                    egui::pos2(
                                        rett_testata.left() + 18.0,
                                        rett_testata.center().y - gallea_titolo.size().y / 2.0,
                                    ),
                                    gallea_titolo,
                                    self.token.text,
                                );
                                crate::finestra::registro::registra(
                                    "2.3.1.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(
                                            rett_testata.left() + 18.0,
                                            rett_testata.top() + 12.0,
                                        ),
                                        egui::vec2(101.73, 17.0),
                                    ),
                                );
                                // The Live word (census 2.3.1.1.2):
                                // the 23.2 x 15 box at the right.
                                let rett_vivo = egui::Rect::from_min_size(
                                    egui::pos2(
                                        rett_testata.right() - 18.0 - 23.2,
                                        rett_testata.top() + 13.0,
                                    ),
                                    egui::vec2(23.2, 15.0),
                                );
                                let gallea_vivo = ui.fonts(|fonti| {
                                    fonti.layout_no_wrap(
                                        self.tr.live_word().to_owned(),
                                        egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                        self.token.muted,
                                    )
                                });
                                ui.painter().galley(
                                    egui::pos2(
                                        rett_vivo.right() - gallea_vivo.size().x,
                                        rett_vivo.center().y - gallea_vivo.size().y / 2.0,
                                    ),
                                    gallea_vivo,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra("2.3.1.1.2", rett_vivo);
                                crate::finestra::registro::registra("2.3.1.1", rett_testata);
                                // The rows (census 2.3.1.2+): 40 tall
                                // each, the 7 px dot, the name, the
                                // fallback reason, the mono time at
                                // the right.
                                let id_riga = ["2.3.1.2", "2.3.1.3", "2.3.1.4", "2.3.1.5"];
                                let id_pallino =
                                    ["2.3.1.2.1", "2.3.1.3.1", "2.3.1.4.1", "2.3.1.5.1"];
                                let id_nome = ["2.3.1.2.2", "2.3.1.3.2", "2.3.1.4.2", "2.3.1.5.2"];
                                let id_motivo = ["", "2.3.1.3.3", "", ""];
                                let id_tempo = ["2.3.1.2.3", "2.3.1.3.4", "2.3.1.4.3", "2.3.1.5.3"];
                                for (i, riga) in ultime.iter().enumerate() {
                                    let caduta = riga.reason.is_some();
                                    let fallita =
                                        matches!(riga.status, crate::core::RowStatus::Failed(_),);
                                    let (rett_riga, _) = ui.allocate_exact_size(
                                        egui::vec2(largo_interno, 40.0),
                                        egui::Sense::hover(),
                                    );
                                    if caduta {
                                        ui.painter().rect_filled(
                                            rett_riga,
                                            0.0,
                                            self.token.warn_soft,
                                        );
                                    }
                                    crate::finestra::registro::registra(id_riga[i], rett_riga);
                                    let pittore = ui.painter();
                                    // The dot (census: 7 px at +18,
                                    // centered).
                                    let pallino = egui::Rect::from_min_size(
                                        egui::pos2(
                                            rett_riga.left() + 18.0,
                                            rett_riga.center().y - 3.5,
                                        ),
                                        egui::vec2(7.0, 7.0),
                                    );
                                    pittore.circle_filled(
                                        pallino.center(),
                                        3.5,
                                        if fallita {
                                            self.token.danger
                                        } else if caduta {
                                            self.token.warn
                                        } else {
                                            self.token.ok
                                        },
                                    );
                                    crate::finestra::registro::registra(id_pallino[i], pallino);
                                    // The name (census: the flex slot
                                    // from +38, 17 tall - NARROWER on
                                    // the reason rows, which carry
                                    // their own slot; both FLUID, the
                                    // B1 law: card - 127 clean,
                                    // card - 233.28 with the reason).
                                    let nome = egui::Rect::from_min_size(
                                        egui::pos2(rett_riga.left() + 38.0, rett_riga.top() + 11.5),
                                        egui::vec2(
                                            if riga.reason.is_some() {
                                                largo_interno - 233.28
                                            } else {
                                                largo_interno - 127.0
                                            },
                                            17.0,
                                        ),
                                    );
                                    let gallea_nome = ui.fonts(|fonti| {
                                        fonti.layout_no_wrap(
                                            riga.name.clone(),
                                            egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                            self.token.text,
                                        )
                                    });
                                    pittore.galley(
                                        egui::pos2(
                                            nome.left(),
                                            nome.center().y - gallea_nome.size().y / 2.0,
                                        ),
                                        gallea_nome,
                                        self.token.text,
                                    );
                                    crate::finestra::registro::registra(id_nome[i], nome);
                                    // The fallback reason (census
                                    // 2.3.1.3.3): the feature word
                                    // only, right before the time -
                                    // and the TYPED FAILURE of a
                                    // failed row speaks in danger
                                    // (the user's review: «perché i
                                    // failed non hanno una
                                    // descrizione del motivo?»).
                                    let messaggio_cella = match (&riga.reason, &riga.status) {
                                        (Some(motivo), _) => Some((
                                            motivo.split('@').next().unwrap_or(motivo).to_owned(),
                                            self.token.warn,
                                        )),
                                        (None, crate::core::RowStatus::Failed(errore)) => {
                                            Some((errore.clone(), self.token.danger))
                                        }
                                        _ => None,
                                    };
                                    if let Some((testo_cella, colore_cella)) = messaggio_cella {
                                        let rett_motivo = egui::Rect::from_min_max(
                                            egui::pos2(
                                                rett_riga.right() - 78.0 - 12.0 - 94.28,
                                                rett_riga.top() + 12.0,
                                            ),
                                            egui::pos2(
                                                rett_riga.right() - 78.0 - 12.0,
                                                rett_riga.top() + 27.0,
                                            ),
                                        );
                                        let gallea_motivo = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                testo_cella,
                                                egui::FontId::new(
                                                    12.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                colore_cella,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_motivo.right() - gallea_motivo.size().x,
                                                rett_motivo.center().y
                                                    - gallea_motivo.size().y / 2.0,
                                            ),
                                            gallea_motivo,
                                            colore_cella,
                                        );
                                        if !id_motivo[i].is_empty() {
                                            crate::finestra::registro::registra(
                                                id_motivo[i],
                                                rett_motivo,
                                            );
                                        }
                                    }
                                    // The mono time (census: the 60x14
                                    // slot at the right).
                                    let rett_tempo = egui::Rect::from_min_size(
                                        egui::pos2(
                                            rett_riga.right() - 78.0,
                                            rett_riga.top() + 11.5,
                                        ),
                                        egui::vec2(60.0, 14.0),
                                    );
                                    if let Some(ms) = riga.ms {
                                        let gallea_tempo = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                format!("{ms}.0 ms"),
                                                egui::FontId::new(
                                                    12.0,
                                                    egui::FontFamily::Monospace,
                                                ),
                                                self.token.faint,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_tempo.right() - gallea_tempo.size().x,
                                                rett_tempo.center().y - gallea_tempo.size().y / 2.0,
                                            ),
                                            gallea_tempo,
                                            self.token.faint,
                                        );
                                    }
                                    crate::finestra::registro::registra(id_tempo[i], rett_tempo);
                                }
                            });
                        crate::finestra::registro::registra(
                            "2.3.1",
                            risposta_convertiti.response.rect,
                        );
                        // Fallback so far (census 2.3.2): beside the
                        // first card - the B1 hair growth (302.39 +
                        // 0.001 per pixel), the grouped reasons with
                        // their counts.
                        if !gruppi.is_empty() {
                            let largo_fallback =
                                302.39 + (largo_pannello - 1232.0).max(0.0) * 0.001;
                            let rett_fallback = egui::Rect::from_min_size(
                                egui::pos2(origine_carte.x + larghezza + 16.0, origine_carte.y),
                                egui::vec2(largo_fallback, 203.0),
                            );
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .max_rect(rett_fallback)
                                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
                                |ui| {
                                    let risposta_fallback = egui::Frame::NONE
                                        .fill(self.token.card)
                                        .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                                        .corner_radius(14.0)
                                        .inner_margin(egui::Margin::same(0))
                                        .show(ui, |ui| {
                                            ui.set_min_width(largo_fallback - 2.0);
                                            ui.set_max_width(largo_fallback - 2.0);
                                            ui.spacing_mut().item_spacing.y = 0.0;
                                            // The header (census 2.3.2.1):
                                            // 42 tall on field, pinned.
                                            let (rett_testata, _) = ui.allocate_exact_size(
                                                egui::vec2(largo_fallback - 2.0, 42.0),
                                                egui::Sense::hover(),
                                            );
                                            ui.painter().rect_filled(
                                                rett_testata,
                                                0.0,
                                                self.token.field,
                                            );
                                            let gallea_titolo = ui.fonts(|fonti| {
                                                fonti.layout_no_wrap(
                                                    self.tr.fallback_so_far().to_owned(),
                                                    egui::FontId::new(
                                                        14.0,
                                                        egui::FontFamily::Name(
                                                            "Inter-SemiBold".into(),
                                                        ),
                                                    ),
                                                    self.token.text,
                                                )
                                            });
                                            ui.painter().galley(
                                                egui::pos2(
                                                    rett_testata.left() + 18.0,
                                                    rett_testata.center().y
                                                        - gallea_titolo.size().y / 2.0,
                                                ),
                                                gallea_titolo,
                                                self.token.text,
                                            );
                                            crate::finestra::registro::registra(
                                                "2.3.2.1.1",
                                                egui::Rect::from_min_size(
                                                    egui::pos2(
                                                        rett_testata.left() + 18.0,
                                                        rett_testata.top() + 12.0,
                                                    ),
                                                    egui::vec2(98.44, 17.0),
                                                ),
                                            );
                                            crate::finestra::registro::registra(
                                                "2.3.2.1",
                                                rett_testata,
                                            );
                                            let id_riga_fb = ["2.3.2.2", "2.3.2.3", "2.3.2.4"];
                                            for (i, (conta, feature, dettaglio)) in
                                                gruppi.into_iter().enumerate()
                                            {
                                                if i >= 3 {
                                                    break;
                                                }
                                                let (rett_riga, _) = ui.allocate_exact_size(
                                                    egui::vec2(largo_fallback - 2.0, 40.0),
                                                    egui::Sense::hover(),
                                                );
                                                crate::finestra::registro::registra(
                                                    id_riga_fb[i],
                                                    rett_riga,
                                                );
                                                let pittore = ui.painter();
                                                // The count (census: mono 13
                                                // warn at +18).
                                                let rett_conta = egui::Rect::from_min_size(
                                                    egui::pos2(
                                                        rett_riga.left() + 18.0,
                                                        rett_riga.top() + 12.0,
                                                    ),
                                                    egui::vec2(28.0, 15.0),
                                                );
                                                let gallea_conta = ui.fonts(|fonti| {
                                                    fonti.layout_no_wrap(
                                                        conta.to_string(),
                                                        egui::FontId::new(
                                                            13.0,
                                                            egui::FontFamily::Monospace,
                                                        ),
                                                        self.token.warn,
                                                    )
                                                });
                                                pittore.galley(
                                                    egui::pos2(
                                                        rett_conta.left(),
                                                        rett_conta.center().y
                                                            - gallea_conta.size().y / 2.0,
                                                    ),
                                                    gallea_conta,
                                                    self.token.warn,
                                                );
                                                crate::finestra::registro::registra(
                                                    &format!("{}.1", id_riga_fb[i]),
                                                    rett_conta,
                                                );
                                                // The reason word (census:
                                                // the flex slot after the
                                                // count).
                                                let rett_motivo = egui::Rect::from_min_size(
                                                    egui::pos2(
                                                        rett_riga.left() + 58.0,
                                                        rett_riga.top() + 11.5,
                                                    ),
                                                    egui::vec2(224.39, 17.0),
                                                );
                                                let testo = if dettaglio.is_empty() {
                                                    feature.clone()
                                                } else {
                                                    format!("{feature} \u{B7} {dettaglio}")
                                                };
                                                let gallea_motivo = ui.fonts(|fonti| {
                                                    fonti.layout_no_wrap(
                                                        testo,
                                                        egui::FontId::new(
                                                            13.0,
                                                            egui::FontFamily::Proportional,
                                                        ),
                                                        self.token.text,
                                                    )
                                                });
                                                pittore.galley(
                                                    egui::pos2(
                                                        rett_motivo.left(),
                                                        rett_motivo.center().y
                                                            - gallea_motivo.size().y / 2.0,
                                                    ),
                                                    gallea_motivo,
                                                    self.token.text,
                                                );
                                                crate::finestra::registro::registra(
                                                    &format!("{}.2", id_riga_fb[i]),
                                                    rett_motivo,
                                                );
                                            }
                                            // The card stretches to the
                                            // census 203 (the content
                                            // alone reads shorter): pad
                                            // to 201 of content.
                                            let gia = ui.min_rect().height();
                                            if gia < 201.0 {
                                                ui.allocate_exact_size(
                                                    egui::vec2(0.0, 201.0 - gia),
                                                    egui::Sense::hover(),
                                                );
                                            }
                                        });
                                    crate::finestra::registro::registra(
                                        "2.3.2",
                                        risposta_fallback.response.rect,
                                    );
                                },
                            );
                            let _ = rett_fallback;
                        }
                    }
                    // The cards group (census 2.3).
                    crate::finestra::registro::registra(
                        "2.3",
                        egui::Rect::from_min_size(origine_carte, egui::vec2(largo_pannello, 203.0)),
                    );
                }
            });
    }

    /// The four metric tiles (census 2.2 on the converting screen
    /// and the summary, 2.1 on the single screen): 299x96 slots,
    /// label 12 muted, the value as TWO runs (the mono-600 24 number
    /// and the 16 muted tail), the sub-line or the 4 px bar. Shared
    /// by scheda_della_conversione, riepilogo and le_metriche - the
    /// screens speak the same tiles with different sub-lines and
    /// census prefixes.
    /// The Output panel width (the B1 law of the 01/12/2026 census):
    /// base 300.36 on the single screen (340.31 on the wizard), a
    /// hair wider per pixel of window beyond 1280, capped (340/380).
    /// The census reads 300.36 at 1280 and 300.52 at 1440 (the
    /// wizard 340.31/340.47).
    fn largo_pannello(&self, single: bool, larghezza_finestra: f32) -> f32 {
        let base = if single { 300.36 } else { 340.31 };
        let tetto = if single { 340.0 } else { 380.0 };
        (base + (larghezza_finestra - 1280.0).max(0.0) * 0.001)
            .min(tetto)
            .max(base)
    }

    fn le_tile(&self, ui: &mut egui::Ui, tiles: [Tile<'_>; 4], prefisso: &str, singola: bool) {
        // The census ids of the four tiles. The WIZARD screens speak
        // four equal columns (2.2.1-2.2.4); the SINGLE screen speaks
        // the SPLIT law of the 01/12/2026 census: three tiles over
        // the list (2.1.1.1-.3) and the fourth over the Output panel
        // (2.1.2) - the tile row follows the same law of the row
        // below, no shift between them.
        let id_tile: Vec<String> = if singola {
            ["2.1.1.1", "2.1.1.2", "2.1.1.3", "2.1.2"]
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        } else {
            (1..=4).map(|i| format!("{prefisso}.{i}")).collect()
        };
        let id_valore: Vec<String> = id_tile.iter().map(|t| format!("{t}.2")).collect();
        let id_coda: Vec<String> = id_tile.iter().map(|t| format!("{t}.2.1")).collect();
        let id_etichetta: Vec<String> = id_tile.iter().map(|t| format!("{t}.1")).collect();
        let id_sotto: Vec<String> = id_tile.iter().map(|t| format!("{t}.3")).collect();
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Min), |ui| {
            let largo_riga = ui.available_width();
            let larghi: [f32; 4] = if singola {
                // The groups of the split law: the whole strip and
                // the three-tiles run over the list.
                let origine = ui.cursor().min;
                crate::finestra::registro::registra(
                    "2.1",
                    egui::Rect::from_min_size(origine, egui::vec2(largo_riga, 96.0)),
                );
                let largo_pannello = self.largo_pannello(true, ui.clip_rect().width());
                let largo_lista = (largo_riga - largo_pannello - 16.0).max(220.0);
                crate::finestra::registro::registra(
                    "2.1.1",
                    egui::Rect::from_min_size(origine, egui::vec2(largo_lista, 96.0)),
                );
                // Three equal tiles over the list (gap 12), then the
                // gutter 16, then the fourth as wide as the panel.
                let slot = ((largo_lista - 24.0) / 3.0).max(80.0);
                [slot, slot, slot, largo_pannello]
            } else {
                // The wizard law: 4 equal columns over the whole width
                // (the B1 redistribution: (L - 36) / 4 - 299 at 1280,
                // 339 at 1440).
                [((largo_riga - 36.0) / 4.0).max(80.0); 4]
            };
            for (i, (tile, largo_slot)) in tiles.into_iter().zip(larghi).enumerate() {
                // The gutter between the third tile and the panel
                // tile (the spacing 12 + 4 = 16 of the census).
                if singola && i == 3 {
                    ui.add_space(4.0);
                }
                self.una_tile(
                    ui,
                    tile,
                    largo_slot,
                    &id_tile,
                    &id_valore,
                    &id_coda,
                    &id_etichetta,
                    &id_sotto,
                    i,
                );
            }
            if !singola {
                // The census group of the wizard tiles row (2.2 on
                // the screens 04/05).
                let retti = ui.min_rect();
                crate::finestra::registro::registra(
                    prefisso,
                    egui::Rect::from_min_size(retti.min, egui::vec2(retti.width(), 96.0)),
                );
            }
        });
    }

    /// One metric tile (the census rhythm inside: the label 15, the
    /// number run 28 + its coda, the bar 4 or the sub-line 15).
    #[allow(clippy::too_many_arguments)]
    fn una_tile(
        &self,
        ui: &mut egui::Ui,
        tile: Tile<'_>,
        slot: f32,
        id_tile: &[String],
        id_valore: &[String],
        id_coda: &[String],
        id_etichetta: &[String],
        id_sotto: &[String],
        i: usize,
    ) {
        let (etichetta, (numero, coda), sotto, barra, _) = tile;
        let (rett_tile, _) = ui.allocate_exact_size(egui::vec2(slot, 96.0), egui::Sense::hover());
        crate::finestra::registro::registra(&id_tile[i], rett_tile);
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rett_tile)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
            |ui| {
                egui::Frame::NONE
                    .fill(self.token.card)
                    .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                    .corner_radius(14.0)
                    .inner_margin(egui::Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        let contenuto = slot - 34.0;
                        ui.set_min_width(contenuto);
                        ui.set_max_width(contenuto);
                        // The census rhythm inside the
                        // tile: label 15, value 28,
                        // sub 15 - the gaps ride 4.
                        ui.spacing_mut().item_spacing.y = 4.0;
                        ui.set_min_height(66.0);
                        let risposta_etichetta = ui.label(
                            egui::RichText::new(etichetta)
                                .size(12.0)
                                .color(self.token.muted),
                        );
                        crate::finestra::registro::registra(
                            &id_etichetta[i],
                            egui::Rect::from_min_size(
                                risposta_etichetta.rect.left_top(),
                                egui::vec2(contenuto, 15.0),
                            ),
                        );
                        // The value: number + tail runs. The A2 law
                        // (01/12/2026): the mono boxes speak
                        // CHARACTERS × STEP - the census reads
                        // 14.45/char at 24 px and 9.6325/char at
                        // 16 px (the browser renders sub-pixel, our
                        // rung rounds): the boxes land exact, the
                        // galleys ride inside.
                        let passo_numero = 14.45_f32;
                        let largo_numero = numero.chars().count() as f32 * passo_numero;
                        let (rett_numero, _) = ui.allocate_exact_size(
                            egui::vec2(largo_numero, 28.0),
                            egui::Sense::hover(),
                        );
                        let pittore = ui.painter();
                        let gallea_numero = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                numero.clone(),
                                egui::FontId::new(24.0, egui::FontFamily::Monospace),
                                self.token.text,
                            )
                        });
                        pittore.galley(
                            egui::pos2(
                                rett_numero.left(),
                                rett_numero.center().y - gallea_numero.size().y / 2.0,
                            ),
                            gallea_numero,
                            self.token.text,
                        );
                        if !coda.is_empty() {
                            let gallea_coda = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    coda.clone(),
                                    egui::FontId::new(16.0, egui::FontFamily::Monospace),
                                    self.token.muted,
                                )
                            });
                            // The census coda box: 19 tall, as wide
                            // as its characters × the 16 px step
                            // (the A2 law).
                            let rett_coda = egui::Rect::from_min_size(
                                egui::pos2(rett_numero.right(), rett_numero.top() + 7.0),
                                egui::vec2(coda.chars().count() as f32 * 9.6325, 19.0),
                            );
                            pittore.galley(
                                egui::pos2(
                                    rett_coda.left(),
                                    rett_coda.center().y - gallea_coda.size().y / 2.0,
                                ),
                                gallea_coda,
                                self.token.muted,
                            );
                            crate::finestra::registro::registra(&id_coda[i], rett_coda);
                        }
                        crate::finestra::registro::registra(
                            &id_valore[i],
                            egui::Rect::from_min_size(
                                rett_numero.left_top(),
                                egui::vec2(contenuto, 28.0),
                            ),
                        );
                        if let Some((fatti, totale)) = barra {
                            ui.add_space(6.0);
                            let (rett, _) = ui.allocate_exact_size(
                                egui::vec2(ui.available_width(), 4.0),
                                egui::Sense::hover(),
                            );
                            let pittore = ui.painter();
                            pittore.rect_filled(rett, 2.0, self.token.track);
                            let frazione = if totale == 0 {
                                0.0
                            } else {
                                fatti as f32 / totale as f32
                            };
                            let rett_riempimento = egui::Rect::from_min_size(
                                rett.min,
                                egui::vec2((rett.width() * frazione).max(2.0), rett.height()),
                            );
                            pittore.rect_filled(rett_riempimento, 2.0, self.token.accent);
                            crate::finestra::registro::registra(&id_sotto[i], rett);
                            // The fill run of the bar
                            // The fill run of the bar
                            // (census {p}.{i+1}.3.1 - the
                            // Converted tile of the screen).
                            crate::finestra::registro::registra(
                                &format!("{}.1", id_sotto[i]),
                                rett_riempimento,
                            );
                        } else if !sotto.is_empty() {
                            let in_warn = etichetta == self.tr.metric_with_fallback();
                            let risposta_sotto =
                                ui.label(egui::RichText::new(sotto).size(12.0).color(if in_warn {
                                    self.token.warn
                                } else {
                                    self.token.muted
                                }));
                            crate::finestra::registro::registra(
                                &id_sotto[i],
                                egui::Rect::from_min_size(
                                    risposta_sotto.rect.left_top(),
                                    egui::vec2(contenuto, 15.0),
                                ),
                            );
                        }
                    });
            },
        );
    }

    fn riepilogo(&mut self, ui: &mut egui::Ui) {
        // The census group "2": the whole content area under the bar.
        crate::finestra::registro::registra(
            "2",
            egui::Rect::from_min_size(
                egui::pos2(0.0, 53.0),
                egui::vec2(
                    ui.ctx().screen_rect().width(),
                    ui.ctx().screen_rect().height() - 126.0,
                ),
            ),
        );
        let avanzamento = self.session.progress();
        let tempo = self
            .testo_tempo()
            .unwrap_or_else(|| self.tr.non_applicabile().to_owned());
        let destinazione = match &self.preferenze.destination {
            Destinazione::StessaCartella => self.tr.output_same_folder().to_owned(),
            Destinazione::Cartella(dir) => dir.to_string_lossy().into_owned(),
        };
        let modo = if self.preferenze.output == ModoUscita::Merged {
            self.tr.output_merged()
        } else {
            self.tr.output_per_doc()
        };
        let porta_attiva = self.rivela.is_some();
        // The cards data (§5.4): the fallback reasons grouped by
        // feature, the three slowest documents.
        let gruppi = gruppi_di_fallback(self.session.rows());
        let lente: Vec<(String, u128)> = {
            let mut lente: Vec<(String, u128)> = self
                .session
                .rows()
                .iter()
                .filter_map(|riga| riga.ms.map(|ms| (riga.name.clone(), ms)))
                .collect();
            lente.sort_by_key(|(_, ms)| std::cmp::Reverse(*ms));
            lente.truncate(3);
            lente
        };
        let con_fallback = self
            .session
            .rows()
            .iter()
            .filter(|riga| riga.reason.is_some())
            .count();
        // The tiles (census 2.2): the same four slots of the
        // converting screen, the sub-lines of the SUMMARY - the
        // threads under Elapsed (RB-2), the slowest under Avg.
        let media_ms = if avanzamento.done > 0 {
            Some(self.somma_ms as f64 / avanzamento.done as f64)
        } else {
            None
        };
        let tratto_em = self.tr.non_applicabile().to_owned();
        let valore_media = media_ms
            .map(|ms| format!("{ms:.1} ms"))
            .unwrap_or_else(|| tratto_em.clone());
        let lento = self
            .session
            .rows()
            .iter()
            .filter_map(|riga| riga.ms)
            .max()
            .map(|ms| self.tr.slowest_inline(ms))
            .unwrap_or_default();
        let thread_testo = self
            .thread_lavoratori
            .map(|n| n.to_string())
            .unwrap_or_else(|| "\u{2014}".to_owned());
        let valore_convertiti = format!(
            "{} / {}",
            migliaia(avanzamento.done),
            migliaia(avanzamento.total)
        );
        // (numero, coda): the number run and its tail.
        let diviso = |testo: &str| -> (String, String) {
            match testo.split_once(' ') {
                Some((numero, coda)) => (numero.to_owned(), format!(" {coda}")),
                None => (testo.to_owned(), String::new()),
            }
        };
        let tiles: [Tile<'_>; 4] = [
            (
                self.tr.metric_converted(),
                diviso(&valore_convertiti),
                String::new(),
                Some((avanzamento.done, avanzamento.total)),
                true,
            ),
            (
                self.tr.metric_elapsed(),
                diviso(&tempo),
                self.tr.worker_threads(&thread_testo),
                None,
                false,
            ),
            (
                self.tr.metric_avg(),
                diviso(&valore_media),
                lento,
                None,
                false,
            ),
            (
                self.tr.metric_with_fallback(),
                (con_fallback.to_string(), String::new()),
                self.tr.failed_zero().to_owned(),
                None,
                false,
            ),
        ];
        // The Show-documents link of the fallback card walks back to
        // the filtered list - handled after the paint (the closures
        // borrow the window).
        let mut link_cliccato = false;
        egui::ScrollArea::vertical()
            .id_salt("riepilogo")
            .animated(false)
            .auto_shrink([false, false])
            // The census content spans the FULL 1232 (the
            // solid-scrollbar law would eat 9.4 of width): the
            // screen-04 law.
            .scroll_bar_visibility(
                eframe::egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
            )
            .show(ui, |ui| {
                // The census rhythm of the whole screen: pure gaps
                // (add_space sums with item_spacing - zeroed, the
                // screen-01 law).
                ui.spacing_mut().item_spacing.y = 0.0;
                // The HERO card (census 2.1: radius 14, padding
                // 22/26, content 117 - card 163). The rows ride
                // PINNED offsets, the screen-04 law applied
                // absolutely.
                let risposta_hero = egui::Frame::NONE
                    .fill(self.token.card)
                    .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                    .corner_radius(14.0)
                    .inner_margin(egui::Margin::symmetric(26, 22))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let origine = ui.cursor().min;
                        let largo = ui.available_width();
                        // The check row (census 2.1.1.1): y 0..18.
                        {
                            let rett_spunta =
                                egui::Rect::from_min_size(origine, egui::vec2(18.0, 18.0));
                            tratto::spunta_cerchio(ui.painter(), rett_spunta, self.token.ok);
                            let gallea_ok = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    self.tr.summary_complete().to_owned(),
                                    egui::FontId::new(
                                        13.0,
                                        egui::FontFamily::Name("Inter-SemiBold".into()),
                                    ),
                                    self.token.ok,
                                )
                            });
                            ui.painter().galley(
                                egui::pos2(
                                    rett_spunta.right() + 8.0,
                                    rett_spunta.center().y - gallea_ok.size().y / 2.0,
                                ),
                                gallea_ok,
                                self.token.ok,
                            );
                            crate::finestra::registro::registra("2.1.1.1.1", rett_spunta);
                        }
                        // The headline (census 2.1.1.2): y 26..68, the
                        // runs ride a hair above the row top like the
                        // mockup (the screen-04 law).
                        let riga_titolo = egui::Rect::from_min_size(
                            egui::pos2(origine.x, origine.y + 26.0),
                            egui::vec2(397.0, 42.0),
                        );
                        {
                            let (numero, parola) = self
                                .tr
                                .summary_pdfs(avanzamento.converted)
                                .split_once(' ')
                                .map(|(n, p)| (n.to_owned(), p.to_owned()))
                                .unwrap_or_else(|| {
                                    (self.tr.summary_pdfs(avanzamento.converted), String::new())
                                });
                            let gallea_numero = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    numero,
                                    egui::FontId::new(39.0, egui::FontFamily::Monospace),
                                    self.token.text,
                                )
                            });
                            let gallea_parola = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    parola,
                                    egui::FontId::new(
                                        39.0,
                                        egui::FontFamily::Name("Inter-Bold".into()),
                                    ),
                                    self.token.text,
                                )
                            });
                            let gallea_in = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    self.tr.summary_in().to_owned(),
                                    egui::FontId::new(37.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                )
                            });
                            let gallea_tempo = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    tempo.clone(),
                                    egui::FontId::new(39.0, egui::FontFamily::Monospace),
                                    self.token.accent,
                                )
                            });
                            let pittore = ui.painter();
                            let y_numero = riga_titolo.top() - 2.0;
                            pittore.galley(
                                egui::pos2(
                                    riga_titolo.left(),
                                    y_numero + 23.0 - gallea_numero.size().y / 2.0,
                                ),
                                gallea_numero.clone(),
                                self.token.text,
                            );
                            let x_parola = riga_titolo.left() + gallea_numero.size().x;
                            pittore.galley(
                                egui::pos2(
                                    x_parola,
                                    y_numero + 23.0 - gallea_parola.size().y / 2.0,
                                ),
                                gallea_parola.clone(),
                                self.token.text,
                            );
                            // The «in» (census 2.1.1.2.1): the box is
                            // the law (32.14 wide, 49 tall at -4) -
                            // pinned at 216.89 from the row left, the
                            // gap before it absorbs our font cut (a
                            // floor keeps the words apart should our
                            // cut ever run wider than the mockup's).
                            let x_in = (riga_titolo.left() + 216.89).max(
                                riga_titolo.left()
                                    + gallea_numero.size().x
                                    + gallea_parola.size().x
                                    + 3.0,
                            );
                            let rett_in = egui::Rect::from_min_size(
                                egui::pos2(x_in, riga_titolo.top() - 4.0),
                                egui::vec2(32.14, 49.0),
                            );
                            pittore.galley(
                                egui::pos2(
                                    rett_in.center().x - gallea_in.size().x / 2.0,
                                    rett_in.top() + 24.5 - gallea_in.size().y / 2.0,
                                ),
                                gallea_in,
                                self.token.muted,
                            );
                            crate::finestra::registro::registra("2.1.1.2.1", rett_in);
                            // The time run (census 2.1.1.2.2): 46
                            // tall at -2, mono accent.
                            let rett_tempo = egui::Rect::from_min_size(
                                egui::pos2(rett_in.right() + 8.49, riga_titolo.top() - 2.0),
                                egui::vec2(gallea_tempo.size().x, 46.0),
                            );
                            pittore.galley(
                                egui::pos2(
                                    rett_tempo.left(),
                                    rett_tempo.center().y - gallea_tempo.size().y / 2.0,
                                ),
                                gallea_tempo,
                                self.token.accent,
                            );
                            crate::finestra::registro::registra("2.1.1.2.2", rett_tempo);
                        }
                        crate::finestra::registro::registra("2.1.1.2", riga_titolo);
                        // The saved-to line (census 2.1.1.3): y
                        // 76..93, the words muted, the mono path in
                        // the text color.
                        let mut salvo = egui::text::LayoutJob::default();
                        salvo.append(
                            self.tr.summary_saved_to_lead(),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                color: self.token.muted,
                                ..Default::default()
                            },
                        );
                        salvo.append(
                            &destinazione,
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(14.0, egui::FontFamily::Monospace),
                                color: self.token.text,
                                ..Default::default()
                            },
                        );
                        salvo.append(
                            &self.tr.summary_saved_to_tail(modo),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                color: self.token.muted,
                                ..Default::default()
                            },
                        );
                        let rett_salvo = egui::Rect::from_min_size(
                            egui::pos2(origine.x, origine.y + 76.0),
                            egui::vec2(397.0, 17.0),
                        );
                        let gallea_salvo = ui.fonts(|fonti| fonti.layout_job(salvo));
                        ui.painter().galley(
                            egui::pos2(
                                rett_salvo.left(),
                                rett_salvo.center().y - gallea_salvo.size().y / 2.0,
                            ),
                            gallea_salvo,
                            self.token.text,
                        );
                        crate::finestra::registro::registra("2.1.1.3", rett_salvo);
                        // The mono path run (census 2.1.1.3.1).
                        crate::finestra::registro::registra(
                            "2.1.1.3.1",
                            egui::Rect::from_min_size(
                                // The census lead seat: the path rides
                                // 61.52 past the row anchor (our «Saved
                                // to» galley runs 1.2 wide; the box is
                                // the law).
                                egui::pos2(rett_salvo.left() + 61.52, rett_salvo.top() + 1.0),
                                egui::vec2(destinazione.chars().count() as f32 * 8.429, 16.0),
                            ),
                        );
                        // §5.4: the bin line speaks only when the bin
                        // was used (census 2.1.1.4: y 101..117).
                        if let Some(n) = self.cestinati.filter(|n| *n > 0) {
                            let rett_cestone = egui::Rect::from_min_size(
                                egui::pos2(origine.x, origine.y + 101.0),
                                egui::vec2(397.0, 16.0),
                            );
                            let rett_icona = egui::Rect::from_min_size(
                                egui::pos2(rett_cestone.left(), rett_cestone.top() + 1.0),
                                egui::vec2(14.0, 14.0),
                            );
                            tratto::cestino(ui.painter(), rett_icona, self.token.muted);
                            let gallea_cestone = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    self.tr.summary_trashed(n),
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                )
                            });
                            ui.painter().galley(
                                egui::pos2(
                                    rett_icona.right() + 8.0,
                                    rett_cestone.center().y - gallea_cestone.size().y / 2.0,
                                ),
                                gallea_cestone,
                                self.token.muted,
                            );
                            crate::finestra::registro::registra("2.1.1.4", rett_cestone);
                            crate::finestra::registro::registra("2.1.1.4.1", rett_icona);
                        }
                        // The card rides the census content height
                        // (117): the painted rows never moved the
                        // cursor, one allocation sizes the card.
                        ui.allocate_exact_size(egui::vec2(largo, 117.0), egui::Sense::hover());
                        (origine, largo)
                    });
                let rett_card = risposta_hero.response.rect;
                let (origine, largo) = risposta_hero.inner;
                crate::finestra::registro::registra("2.1", rett_card);
                crate::finestra::registro::registra(
                    "2.1.1",
                    egui::Rect::from_min_size(
                        egui::pos2(rett_card.left() + 27.0, rett_card.top() + 23.0),
                        egui::vec2(397.0, 117.0),
                    ),
                );
                crate::finestra::registro::registra(
                    "2.1.1.1",
                    egui::Rect::from_min_size(
                        egui::pos2(rett_card.left() + 27.0, rett_card.top() + 23.0),
                        egui::vec2(397.0, 18.0),
                    ),
                );
                // The Open output folder door (census 2.1.2): 46
                // tall, PINNED at the right of the card, vertically
                // centered - the flow could not land it.
                {
                    let colore = if porta_attiva {
                        self.token.on_accent
                    } else {
                        self.token.faint
                    };
                    let gallea_porta = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.action_open_output().to_owned(),
                            egui::FontId::new(
                                14.0,
                                egui::FontFamily::Name("Inter-SemiBold".into()),
                            ),
                            colore,
                        )
                    });
                    // The census width (193.56): the right pad absorbs
                    // our font cut (the asymmetric-pad law).
                    let pad_destro = (193.56 - 20.0 - 18.0 - 6.0 - gallea_porta.size().x).max(8.0);
                    let largo_porta = 20.0 + 18.0 + 6.0 + gallea_porta.size().x + pad_destro;
                    let rett_porta = egui::Rect::from_min_size(
                        egui::pos2(origine.x + largo - largo_porta, rett_card.center().y - 23.0),
                        egui::vec2(largo_porta, 46.0),
                    );
                    let pittore = ui.painter();
                    pittore.rect_filled(
                        rett_porta,
                        10.0,
                        if porta_attiva {
                            self.token.accent
                        } else {
                            self.token.field
                        },
                    );
                    let rett_icona = egui::Rect::from_min_size(
                        egui::pos2(rett_porta.left() + 20.0, rett_porta.center().y - 9.0),
                        egui::vec2(18.0, 18.0),
                    );
                    tratto::cartella(pittore, rett_icona, colore);
                    pittore.galley(
                        egui::pos2(
                            rett_icona.right() + 6.0,
                            rett_porta.center().y - gallea_porta.size().y / 2.0,
                        ),
                        gallea_porta,
                        colore,
                    );
                    crate::finestra::registro::registra("2.1.2", rett_porta);
                    crate::finestra::registro::registra("2.1.2.1", rett_icona);
                    if porta_attiva
                        && ui
                            .interact(
                                rett_porta,
                                ui.id().with("porta-uscita"),
                                egui::Sense::click(),
                            )
                            .clicked()
                    {
                        self.apri_uscita();
                    }
                }
                ui.add_space(16.0);
                // The four TILES (census 2.2): the shared paint of
                // the converting screen, the sub-lines of the
                // summary.
                self.le_tile(ui, tiles, "2.2", false);
                // The two cards of the details (census 2.3, y 364,
                // 163 tall): the fallback reasons with the
                // Show-documents link on the left (913.61), the
                // slowest documents on the right (302.39).
                if !gruppi.is_empty() || !lente.is_empty() {
                    ui.add_space(16.0);
                    let largo_pannello = ui.available_width();
                    let origine_carte = ui.cursor().min;
                    let (rett_carte, _) = ui.allocate_exact_size(
                        egui::vec2(largo_pannello, 163.0),
                        egui::Sense::hover(),
                    );
                    let largo_sinistra = if lente.is_empty() {
                        largo_pannello
                    } else {
                        (largo_pannello - 318.39).max(300.0)
                    };
                    // The fallback card.
                    if !gruppi.is_empty() {
                        let rett_sinistra = egui::Rect::from_min_size(
                            origine_carte,
                            egui::vec2(largo_sinistra, 163.0),
                        );
                        let mostra_link = gruppi.iter().map(|(conta, _, _)| conta).sum::<usize>();
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(rett_sinistra)
                                .layout(egui::Layout::top_down(egui::Align::LEFT)),
                            |ui| {
                                let risposta_carta = egui::Frame::NONE
                                    .fill(self.token.card)
                                    .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                                    .corner_radius(14.0)
                                    .inner_margin(egui::Margin::same(0))
                                    .show(ui, |ui| {
                                        let largo_interno = largo_sinistra - 2.0;
                                        ui.set_min_width(largo_interno);
                                        ui.set_max_width(largo_interno);
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        // The header (census
                                        // 2.3.1.1): 42 on field.
                                        let (rett_testata, _) = ui.allocate_exact_size(
                                            egui::vec2(largo_interno, 42.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            rett_testata,
                                            0.0,
                                            self.token.field,
                                        );
                                        let gallea_titolo = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.summary_fallback_reasons().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        ui.painter().galley(
                                            egui::pos2(
                                                rett_testata.left() + 18.0,
                                                rett_testata.top() + 12.0,
                                            ),
                                            gallea_titolo,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra(
                                            "2.3.1.1.1",
                                            egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_testata.left() + 18.0,
                                                    rett_testata.top() + 12.0,
                                                ),
                                                egui::vec2(114.08, 17.0),
                                            ),
                                        );
                                        // The link (census
                                        // 2.3.1.1.2): «Show 14
                                        // documents», accent, at the
                                        // right edge.
                                        let rett_link = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rett_testata.right() - 18.0 - 125.03,
                                                rett_testata.top() + 12.5,
                                            ),
                                            egui::vec2(125.03, 16.0),
                                        );
                                        let gallea_link = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.summary_show_n(mostra_link),
                                                egui::FontId::new(
                                                    13.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.accent,
                                            )
                                        });
                                        ui.painter().galley(
                                            egui::pos2(
                                                rett_link.right() - gallea_link.size().x,
                                                rett_link.center().y - gallea_link.size().y / 2.0,
                                            ),
                                            gallea_link,
                                            self.token.accent,
                                        );
                                        crate::finestra::registro::registra("2.3.1.1.2", rett_link);
                                        crate::finestra::registro::registra(
                                            "2.3.1.1",
                                            rett_testata,
                                        );
                                        if ui
                                            .interact(
                                                rett_link,
                                                ui.id().with("link-fallback"),
                                                egui::Sense::click(),
                                            )
                                            .clicked()
                                        {
                                            link_cliccato = true;
                                        }
                                        // The reason rows (census
                                        // 2.3.1.2+): 40 tall, the
                                        // mono count, the feature,
                                        // the static detail at the
                                        // right (RB-7).
                                        let id_riga = ["2.3.1.2", "2.3.1.3", "2.3.1.4"];
                                        let larghe_dettaglio = [210.59_f32, 96.55, 173.55];
                                        for (i, (conta, feature, _)) in
                                            gruppi.iter().take(3).enumerate()
                                        {
                                            let (rett_riga, _) = ui.allocate_exact_size(
                                                egui::vec2(largo_interno, 40.0),
                                                egui::Sense::hover(),
                                            );
                                            crate::finestra::registro::registra(
                                                id_riga[i], rett_riga,
                                            );
                                            let pittore = ui.painter();
                                            // The count (census:
                                            // mono 13 warn, the 28x15
                                            // slot at +18).
                                            let rett_conta = egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_riga.left() + 18.0,
                                                    rett_riga.top() + 12.0,
                                                ),
                                                egui::vec2(28.0, 15.0),
                                            );
                                            let gallea_conta = ui.fonts(|fonti| {
                                                fonti.layout_no_wrap(
                                                    conta.to_string(),
                                                    egui::FontId::new(
                                                        13.0,
                                                        egui::FontFamily::Monospace,
                                                    ),
                                                    self.token.warn,
                                                )
                                            });
                                            pittore.galley(
                                                egui::pos2(
                                                    rett_conta.left(),
                                                    rett_conta.center().y
                                                        - gallea_conta.size().y / 2.0,
                                                ),
                                                gallea_conta,
                                                self.token.warn,
                                            );
                                            crate::finestra::registro::registra(
                                                &format!("{}.1", id_riga[i]),
                                                rett_conta,
                                            );
                                            // The detail (census
                                            // .3): the fixed box at
                                            // the right edge, the
                                            // galley right-aligned
                                            // inside.
                                            let rett_dettaglio = egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_riga.right() - 18.0 - larghe_dettaglio[i],
                                                    rett_riga.top() + 12.0,
                                                ),
                                                egui::vec2(larghe_dettaglio[i], 15.0),
                                            );
                                            if !self.tr.fallback_detail(feature).is_empty() {
                                                let gallea_dettaglio = ui.fonts(|fonti| {
                                                    fonti.layout_no_wrap(
                                                        self.tr.fallback_detail(feature).to_owned(),
                                                        egui::FontId::new(
                                                            12.0,
                                                            egui::FontFamily::Proportional,
                                                        ),
                                                        self.token.muted,
                                                    )
                                                });
                                                pittore.galley(
                                                    egui::pos2(
                                                        rett_dettaglio.right()
                                                            - gallea_dettaglio.size().x,
                                                        rett_dettaglio.center().y
                                                            - gallea_dettaglio.size().y / 2.0,
                                                    ),
                                                    gallea_dettaglio,
                                                    self.token.muted,
                                                );
                                            }
                                            crate::finestra::registro::registra(
                                                &format!("{}.3", id_riga[i]),
                                                rett_dettaglio,
                                            );
                                            // The feature (census
                                            // .2): the flex slot
                                            // between the count and
                                            // the detail.
                                            let rett_feature = egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_riga.left() + 58.0,
                                                    rett_riga.top() + 11.0,
                                                ),
                                                egui::vec2(
                                                    (rett_dettaglio.left()
                                                        - 12.0
                                                        - rett_riga.left()
                                                        - 58.0)
                                                        .max(60.0),
                                                    17.0,
                                                ),
                                            );
                                            let gallea_feature = ui.fonts(|fonti| {
                                                fonti.layout_no_wrap(
                                                    feature.clone(),
                                                    egui::FontId::new(
                                                        13.0,
                                                        egui::FontFamily::Proportional,
                                                    ),
                                                    self.token.text,
                                                )
                                            });
                                            pittore.galley(
                                                egui::pos2(
                                                    rett_feature.left(),
                                                    rett_feature.center().y
                                                        - gallea_feature.size().y / 2.0,
                                                ),
                                                gallea_feature,
                                                self.token.text,
                                            );
                                            crate::finestra::registro::registra(
                                                &format!("{}.2", id_riga[i]),
                                                rett_feature,
                                            );
                                        }
                                        // The card stretches to the
                                        // census 163 (the content
                                        // alone reads shorter).
                                        let gia = ui.min_rect().height();
                                        if gia < 161.0 {
                                            ui.allocate_exact_size(
                                                egui::vec2(0.0, 161.0 - gia),
                                                egui::Sense::hover(),
                                            );
                                        }
                                    });
                                crate::finestra::registro::registra(
                                    "2.3.1",
                                    risposta_carta.response.rect,
                                );
                            },
                        );
                    }
                    // The slowest card.
                    if !lente.is_empty() {
                        let scarto = if gruppi.is_empty() {
                            0.0
                        } else {
                            largo_sinistra + 16.0
                        };
                        let rett_destra = egui::Rect::from_min_size(
                            egui::pos2(origine_carte.x + scarto, origine_carte.y),
                            egui::vec2(302.39, 163.0),
                        );
                        ui.scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(rett_destra)
                                .layout(egui::Layout::top_down(egui::Align::LEFT)),
                            |ui| {
                                let risposta_carta = egui::Frame::NONE
                                    .fill(self.token.card)
                                    .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                                    .corner_radius(14.0)
                                    .inner_margin(egui::Margin::same(0))
                                    .show(ui, |ui| {
                                        let largo_interno = 300.39;
                                        ui.set_min_width(largo_interno);
                                        ui.set_max_width(largo_interno);
                                        ui.spacing_mut().item_spacing.y = 0.0;
                                        // The header (census
                                        // 2.3.2.1): 42 on field.
                                        let (rett_testata, _) = ui.allocate_exact_size(
                                            egui::vec2(largo_interno, 42.0),
                                            egui::Sense::hover(),
                                        );
                                        ui.painter().rect_filled(
                                            rett_testata,
                                            0.0,
                                            self.token.field,
                                        );
                                        let gallea_titolo = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.summary_slowest().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        ui.painter().galley(
                                            egui::pos2(
                                                rett_testata.left() + 18.0,
                                                rett_testata.top() + 12.0,
                                            ),
                                            gallea_titolo,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra(
                                            "2.3.2.1.1",
                                            egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_testata.left() + 18.0,
                                                    rett_testata.top() + 12.0,
                                                ),
                                                egui::vec2(133.02, 17.0),
                                            ),
                                        );
                                        crate::finestra::registro::registra(
                                            "2.3.2.1",
                                            rett_testata,
                                        );
                                        // The rows (census
                                        // 2.3.2.2+): the name, the
                                        // mono time at the right.
                                        let id_riga = ["2.3.2.2", "2.3.2.3", "2.3.2.4"];
                                        let larghe_tempo = [50.58_f32, 50.58, 43.36];
                                        for (i, (nome, ms)) in lente.iter().take(3).enumerate() {
                                            let (rett_riga, _) = ui.allocate_exact_size(
                                                egui::vec2(largo_interno, 40.0),
                                                egui::Sense::hover(),
                                            );
                                            crate::finestra::registro::registra(
                                                id_riga[i], rett_riga,
                                            );
                                            let pittore = ui.painter();
                                            // The time (census .2):
                                            // the fixed box at the
                                            // right, mono 12 faint.
                                            let rett_tempo = egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_riga.right() - 18.0 - larghe_tempo[i],
                                                    rett_riga.top() + 12.5,
                                                ),
                                                egui::vec2(larghe_tempo[i], 14.0),
                                            );
                                            let gallea_tempo = ui.fonts(|fonti| {
                                                fonti.layout_no_wrap(
                                                    format!("{:.1} ms", *ms as f64),
                                                    egui::FontId::new(
                                                        12.0,
                                                        egui::FontFamily::Monospace,
                                                    ),
                                                    self.token.faint,
                                                )
                                            });
                                            pittore.galley(
                                                egui::pos2(
                                                    rett_tempo.right() - gallea_tempo.size().x,
                                                    rett_tempo.center().y
                                                        - gallea_tempo.size().y / 2.0,
                                                ),
                                                gallea_tempo,
                                                self.token.faint,
                                            );
                                            crate::finestra::registro::registra(
                                                &format!("{}.2", id_riga[i]),
                                                rett_tempo,
                                            );
                                            // The name (census .1):
                                            // the flex slot, clipped
                                            // when our cut runs
                                            // wider.
                                            let rett_nome = egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_riga.left() + 18.0,
                                                    rett_riga.top() + 11.0,
                                                ),
                                                egui::vec2(
                                                    (rett_tempo.left()
                                                        - 12.0
                                                        - rett_riga.left()
                                                        - 18.0)
                                                        .max(60.0),
                                                    17.0,
                                                ),
                                            );
                                            let gallea_nome = ui.fonts(|fonti| {
                                                fonti.layout_no_wrap(
                                                    nome.clone(),
                                                    egui::FontId::new(
                                                        13.0,
                                                        egui::FontFamily::Proportional,
                                                    ),
                                                    self.token.text,
                                                )
                                            });
                                            pittore.with_clip_rect(rett_nome).galley(
                                                egui::pos2(
                                                    rett_nome.left(),
                                                    rett_nome.center().y
                                                        - gallea_nome.size().y / 2.0,
                                                ),
                                                gallea_nome,
                                                self.token.text,
                                            );
                                            crate::finestra::registro::registra(
                                                &format!("{}.1", id_riga[i]),
                                                rett_nome,
                                            );
                                        }
                                        // The card stretches to the
                                        // census 163.
                                        let gia = ui.min_rect().height();
                                        if gia < 161.0 {
                                            ui.allocate_exact_size(
                                                egui::vec2(0.0, 161.0 - gia),
                                                egui::Sense::hover(),
                                            );
                                        }
                                    });
                                crate::finestra::registro::registra(
                                    "2.3.2",
                                    risposta_carta.response.rect,
                                );
                            },
                        );
                    }
                    crate::finestra::registro::registra("2.3", rett_carte);
                }
            });
        // The Show-documents link walks back to the review with the
        // Fallback filter on (the link counts the fallback rows).
        if link_cliccato {
            self.filtro_stato = FiltroStato::Fallback;
            self.torna_alla_revisione();
        }
    }

    /// (`Documents`, `Convert`, `Summary`) as circles and connecting
    /// lines, derived from the phase. Not clickable, an indicator
    /// only.
    fn indicatore_dei_passi(&self, ui: &mut egui::Ui) {
        // The zero-based index of the phase: 0 the review, 1 the
        // conversion, 2 the summary. UX05: the indicator follows the
        // SCREEN (the manual step of Back included), not the derived
        // phase alone.
        let indice = match self.passo_corrente() {
            PassoWizard::Uno | PassoWizard::Revisione => 0,
            PassoWizard::Conversione => 1,
            PassoWizard::Riepilogo => 2,
        };
        let passi = [
            (1, self.tr.step_documents()),
            (2, self.tr.step_convert()),
            (3, self.tr.step_summary()),
        ];
        // The indicator ADAPTS to the room the bar leaves it: full
        // on a mockup-wide window (1280), compact on a narrow one,
        // and bare circles when even the words do not fit - never an
        // overflow into the right cluster.
        let stanza = ui.available_width();
        let (con_parole, lato, connettore, corpo) = if stanza < 280.0 {
            (false, 16.0, 14.0, 10.0)
        } else if stanza < 400.0 {
            (true, 18.0, 16.0, 11.0)
        } else {
            // The census stepper: 22 px circles, 32 x 1 connectors,
            // labels 13 with 7 of gap after the circle (the census
            // text groups: 22 + 7 + word).
            (true, 22.0, 32.0, 13.0)
        };
        // MEASURE FIRST: the census group (373 wide on screen 01)
        // rides CENTERED in the free span - a justified or wrapped
        // label would eat the whole band, so the words are laid out
        // by hand and a pinned scope owns the exact group rect.
        // The A1 rule (01/12/2026): the ACTIVE step label speaks
        // Inter 600 (SemiBold), the others Inter 400 - the bold is
        // wider, the group re-centers on it.
        let gallee: Vec<_> = passi
            .iter()
            .enumerate()
            .map(|(i, (_, nome))| {
                let raggiunto = i <= indice;
                let famiglia = if i == indice {
                    egui::FontFamily::Name("Inter-SemiBold".into())
                } else {
                    egui::FontFamily::Proportional
                };
                ui.fonts(|fonti| {
                    fonti.layout_no_wrap(
                        nome.to_string(),
                        egui::FontId::new(corpo, famiglia),
                        if raggiunto {
                            self.token.text
                        } else {
                            self.token.muted
                        },
                    )
                })
            })
            .collect();
        let respiro_interno = if con_parole { 8.0 } else { 4.0 };
        let respiro_esterno = if con_parole { 10.0 } else { 4.0 };
        let largo_parole: f32 = if con_parole {
            gallee.iter().map(|g| g.size().x).sum::<f32>()
                + respiro_interno * passi.len() as f32
                + lato * passi.len() as f32
        } else {
            lato * passi.len() as f32
        };
        let largo_gruppo = largo_parole
            + if passi.len() > 1 {
                respiro_esterno * 2.0 * (passi.len() - 1) as f32
                    + connettore * (passi.len() - 1) as f32
            } else {
                0.0
            };
        let banda = ui.max_rect();
        let inizio = banda.left() + (banda.width() - largo_gruppo) / 2.0;
        let rett_gruppo = egui::Rect::from_min_size(
            egui::pos2(inizio, banda.top()),
            egui::vec2(largo_gruppo, lato),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rett_gruppo)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // The census rects (the group, the per-step texts,
                // the circles, the separators) speak the loop
                // counters.
                let mut inizio_gruppo = egui::Pos2::ZERO;
                let mut fine_gruppo = egui::Pos2::ZERO;
                for (i, (numero, _)) in passi.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(respiro_esterno);
                        // The connecting line: `accent` up to the
                        // reached step, `strong` after it (census:
                        // 32 x 1).
                        let colore = if i <= indice {
                            self.token.accent
                        } else {
                            self.token.strong
                        };
                        let (rett, _) = ui
                            .allocate_exact_size(egui::vec2(connettore, 1.0), egui::Sense::hover());
                        ui.painter().rect_filled(rett, 0.5_f32, colore);
                        crate::finestra::registro::registra(
                            if i == 1 { "1.2.2" } else { "1.2.4" },
                            rett,
                        );
                        ui.add_space(respiro_esterno);
                    }
                    // The circle: painted by hand - a Button would
                    // floor at interact_size (36). A COMPLETED step
                    // (census 04: 1.2.1.1.1) wears the 12 px stroke
                    // CHECK, only the CURRENT one speaks its number.
                    let raggiunto = i <= indice;
                    let completato = i < indice;
                    let (rett_c, _) =
                        ui.allocate_exact_size(egui::vec2(lato, lato), egui::Sense::hover());
                    let pittore = ui.painter();
                    if raggiunto {
                        pittore.rect_filled(rett_c, lato / 2.0, self.token.accent);
                    } else {
                        pittore.rect_filled(rett_c, lato / 2.0, self.token.chrome);
                        pittore.rect_stroke(
                            rett_c,
                            lato / 2.0,
                            egui::Stroke::new(1.0_f32, self.token.strong),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let colore_numero = if raggiunto {
                        self.token.on_accent
                    } else {
                        self.token.muted
                    };
                    if completato {
                        tratto::spunta(
                            pittore,
                            egui::Rect::from_center_size(rett_c.center(), egui::vec2(12.0, 12.0)),
                            self.token.on_accent,
                        );
                        crate::finestra::registro::registra(
                            match i {
                                0 => "1.2.1.1.1",
                                1 => "1.2.3.1.1",
                                _ => "1.2.5.1.1",
                            },
                            egui::Rect::from_center_size(rett_c.center(), egui::vec2(12.0, 12.0)),
                        );
                    } else {
                        let gallea_numero = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                numero.to_string(),
                                egui::FontId::new(corpo, egui::FontFamily::Proportional),
                                colore_numero,
                            )
                        });
                        pittore.galley(
                            egui::pos2(
                                rett_c.center().x - gallea_numero.size().x / 2.0,
                                rett_c.center().y - gallea_numero.size().y / 2.0,
                            ),
                            gallea_numero,
                            colore_numero,
                        );
                    }
                    crate::finestra::registro::registra(
                        match i {
                            0 => "1.2.1.1",
                            1 => "1.2.3.1",
                            _ => "1.2.5.1",
                        },
                        rett_c,
                    );
                    if i == 0 {
                        inizio_gruppo = rett_c.left_top();
                    }
                    if con_parole {
                        ui.add_space(respiro_interno);
                        // The word: the pre-measured galley, painted
                        // beside the circle at the census height.
                        let (rett_t, _) = ui.allocate_exact_size(
                            egui::vec2(gallee[i].size().x, lato),
                            egui::Sense::hover(),
                        );
                        let colore_parola = if raggiunto {
                            self.token.text
                        } else {
                            self.token.muted
                        };
                        ui.painter().galley(
                            egui::pos2(rett_t.left(), rett_t.center().y - gallee[i].size().y / 2.0),
                            gallee[i].clone(),
                            colore_parola,
                        );
                        fine_gruppo = egui::pos2(rett_t.right(), rett_c.bottom());
                        crate::finestra::registro::registra(
                            match i {
                                0 => "1.2.1",
                                1 => "1.2.3",
                                _ => "1.2.5",
                            },
                            egui::Rect::from_min_max(
                                rett_c.left_top(),
                                egui::pos2(rett_t.right(), rett_c.bottom()),
                            ),
                        );
                    }
                }
                crate::finestra::registro::registra(
                    "1.2",
                    egui::Rect::from_min_max(inizio_gruppo, fine_gruppo),
                );
            },
        );
    }

    /// Whether a run resolved and the summary is still due (the phase
    /// derivation of `Fase` reads this).
    fn corsa_chiusa(&self) -> bool {
        self.ultimo_tempo_ms.is_some() && !self.in_corsa
    }

    // --- the native dialogs (Windows only: the stubs keep the crate
    // compilable on the CI's ubuntu, where rfd has no backend) ---

    /// The add-documents dialog door.
    fn aggiungi_file(&mut self) {
        if let Some(percorsi) = scegli_docx() {
            self.aggiungi(&percorsi);
        }
    }

    /// The add-folder dialog door.
    fn aggiungi_cartella(&mut self) {
        if let Some(cartella) = scegli_cartella() {
            self.aggiungi(&[cartella]);
        }
    }

    /// The choose-output dialog door: a directory for the separate
    /// mode, the merged PDF for the merge.
    fn scegli_uscita(&mut self) {
        if self.unione {
            if let Some(file) = scegli_pdf() {
                self.uscita_scelta(&file);
            }
        } else if let Some(cartella) = scegli_cartella() {
            self.uscita_scelta(&cartella);
        }
    }
}

impl eframe::App for Finestra {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.giro(ctx);
    }
}

/// A no-wrap galley cut with a trailing ellipsis when wider than
/// `largo` (the painter does not truncate by itself). The name of
/// a row and the FULL path below it both wear it.
fn galley_con_puntini(
    ui: &mut egui::Ui,
    testo: String,
    font: egui::FontId,
    colore: Color32,
    largo: f32,
) -> std::sync::Arc<egui::Galley> {
    let gal = ui.fonts(|fonti| fonti.layout_no_wrap(testo.clone(), font.clone(), colore));
    if gal.size().x <= largo {
        return gal;
    }
    let caratteri: Vec<char> = testo.chars().collect();
    let mut prefisso: String = caratteri.iter().take(10).collect();
    while ui.fonts(|fonti| {
        fonti
            .layout_no_wrap(format!("{prefisso}\u{2026}"), font.clone(), colore)
            .size()
            .x
    }) < largo
        && prefisso.chars().count() < caratteri.len()
    {
        let prossimo = caratteri[prefisso.chars().count()];
        prefisso.push(prossimo);
    }
    // The loop exits when the ellipsized text overflows the slot by
    // one char: give that char back.
    prefisso.pop();
    ui.fonts(|fonti| fonti.layout_no_wrap(format!("{prefisso}\u{2026}"), font, colore))
}

/// A no-wrap galley cut in the MIDDLE when wider than `largo`: the
/// head and the tail stay, the ellipsis speaks the cut (the way
/// Windows truncates long paths - the scratch folder at the end
/// matters more than the middle of "C:\Users\...\AppData").
fn galley_con_puntini_in_mezzo(
    ui: &mut egui::Ui,
    testo: String,
    font: egui::FontId,
    colore: Color32,
    largo: f32,
) -> std::sync::Arc<egui::Galley> {
    let intero = ui.fonts(|fonti| fonti.layout_no_wrap(testo.clone(), font.clone(), colore));
    if intero.size().x <= largo || testo.chars().count() < 16 {
        return intero;
    }
    let caratteri: Vec<char> = testo.chars().collect();
    let lungo = caratteri.len();
    let mut testa = 6;
    let mut coda = 6;
    let ricomponi = |testa: usize, coda: usize| -> String {
        caratteri[..testa].iter().collect::<String>()
            + "\u{2026}"
            + &caratteri[lungo - coda..].iter().collect::<String>()
    };
    loop {
        let larghezza = ui.fonts(|fonti| {
            fonti
                .layout_no_wrap(ricomponi(testa, coda), font.clone(), colore)
                .size()
                .x
        });
        if larghezza >= largo {
            // One char too far: give it back from the tail.
            coda = coda.saturating_sub(1).max(2);
            return ui.fonts(|fonti| fonti.layout_no_wrap(ricomponi(testa, coda), font, colore));
        }
        if larghezza >= largo - 7.0 || testa + coda >= lungo {
            return ui.fonts(|fonti| fonti.layout_no_wrap(ricomponi(testa, coda), font, colore));
        }
        // Grow the shorter side.
        if testa <= coda {
            testa += 1;
        } else {
            coda += 1;
        }
    }
}

/// One visible row of the single-screen list, owned before the
/// paint (the doors inside the card borrow the window mutably, so
/// the row data leaves the session first).
struct RigaLista {
    /// The file name of the input document.
    nome: String,
    /// Its parent folder, when the session knows one.
    cartella: Option<String>,
    /// What happened to it.
    stato: crate::core::RowStatus,
    /// The wall-clock conversion time.
    ms: Option<u128>,
    /// The formatted fallback reasons, when it recommends
    /// LibreOffice.
    motivo: Option<String>,
    /// The typed failure message, when the conversion failed (the
    /// user's review, 1 dic 2026: «perché i failed non hanno una
    /// descrizione del motivo?»).
    errore: Option<String>,
}

/// The fallback reasons grouped by feature (UX07 §5.4): how many
/// documents speak each feature, with its distinct locations (the
/// first two, then the ellipsis). Sorted by count, the loudest
/// first.
/// A tile of the metric row: (label, (number run, tail run),
/// sub-line, the bar fraction, warn?).
type Tile<'a> = (
    &'a str,
    (String, String),
    String,
    Option<(usize, usize)>,
    bool,
);

fn gruppi_di_fallback(righe: &[crate::core::Row]) -> Vec<(usize, String, String)> {
    let mut mappa: std::collections::BTreeMap<String, (usize, Vec<String>)> =
        std::collections::BTreeMap::new();
    for riga in righe {
        let Some(motivi) = riga.reason.as_deref() else {
            continue;
        };
        let mut parlati: Vec<&str> = Vec::new();
        for motivo in motivi.split(", ") {
            let (feature, luogo) = motivo.split_once('@').unwrap_or((motivo, ""));
            if parlati.contains(&feature) {
                continue;
            }
            parlati.push(feature);
            let voce = mappa.entry(feature.to_owned()).or_insert((0, Vec::new()));
            voce.0 += 1;
            if !luogo.is_empty() && !voce.1.iter().any(|visto| visto == luogo) && voce.1.len() < 2 {
                voce.1.push(luogo.to_owned());
            }
        }
    }
    let mut gruppi: Vec<(usize, String, String)> = mappa
        .into_iter()
        .map(|(feature, (conta, luoghi))| {
            let dettaglio = if luoghi.len() == 2 {
                format!("{} \u{2026}", luoghi.join(", "))
            } else {
                luoghi.join(", ")
            };
            (conta, feature, dettaglio)
        })
        .collect();
    gruppi.sort_by_key(|(conta, _, _)| std::cmp::Reverse(*conta));
    gruppi
}

/// The dashed border of the drop zone (§5.1: "bordo tratteggiato 2px
/// strong"): egui strokes no dash of its own, the painter walks the
/// perimeter of the card with short segments.
fn bordo_tratteggiato(pittore: &egui::Painter, rett: egui::Rect, colore: Color32, spessore: f32) {
    let tratto = egui::Stroke::new(spessore, colore);
    let passo = 12.0_f32;
    let segmento = 7.0_f32;
    let mut x = rett.left();
    while x < rett.right() {
        let fine = (x + segmento).min(rett.right());
        pittore.line_segment(
            [egui::pos2(x, rett.top()), egui::pos2(fine, rett.top())],
            tratto,
        );
        pittore.line_segment(
            [
                egui::pos2(x, rett.bottom()),
                egui::pos2(fine, rett.bottom()),
            ],
            tratto,
        );
        x += passo;
    }
    let mut y = rett.top();
    while y < rett.bottom() {
        let fine = (y + segmento).min(rett.bottom());
        pittore.line_segment(
            [egui::pos2(rett.left(), y), egui::pos2(rett.left(), fine)],
            tratto,
        );
        pittore.line_segment(
            [egui::pos2(rett.right(), y), egui::pos2(rett.right(), fine)],
            tratto,
        );
        y += passo;
    }
}

/// The resize handles of the undecorated window (UX03, reviser law,
/// 28 nov 2026: the window behaves like a normal Windows one): eight
/// drag zones on the borders and corners of the screen, each asking
/// the viewport to begin a resize in its direction and wearing its
/// resize cursor on hover.
fn maniglie_del_bordo(ctx: &Context) {
    let schermo = ctx.screen_rect();
    let s = 7.0_f32;
    let lt = schermo.left_top();
    let rb = schermo.right_bottom();
    #[rustfmt::skip]
    let zone = [
        (egui::Rect::from_min_max(egui::pos2(lt.x + s, lt.y), egui::pos2(rb.x - s, lt.y + s)),
            egui::ResizeDirection::North, egui::CursorIcon::ResizeNorth),
        (egui::Rect::from_min_max(egui::pos2(lt.x + s, rb.y - s), egui::pos2(rb.x - s, rb.y)),
            egui::ResizeDirection::South, egui::CursorIcon::ResizeSouth),
        (egui::Rect::from_min_max(egui::pos2(lt.x, lt.y + s), egui::pos2(lt.x + s, rb.y - s)),
            egui::ResizeDirection::West, egui::CursorIcon::ResizeWest),
        (egui::Rect::from_min_max(egui::pos2(rb.x - s, lt.y + s), egui::pos2(rb.x, rb.y - s)),
            egui::ResizeDirection::East, egui::CursorIcon::ResizeEast),
        (egui::Rect::from_min_max(lt, egui::pos2(lt.x + s, lt.y + s)),
            egui::ResizeDirection::NorthWest, egui::CursorIcon::ResizeNorthWest),
        (egui::Rect::from_min_max(egui::pos2(rb.x - s, lt.y), egui::pos2(rb.x, lt.y + s)),
            egui::ResizeDirection::NorthEast, egui::CursorIcon::ResizeNorthEast),
        (egui::Rect::from_min_max(egui::pos2(lt.x, rb.y - s), egui::pos2(lt.x + s, rb.y)),
            egui::ResizeDirection::SouthWest, egui::CursorIcon::ResizeSouthWest),
        (egui::Rect::from_min_max(egui::pos2(rb.x - s, rb.y - s), rb),
            egui::ResizeDirection::SouthEast, egui::CursorIcon::ResizeSouthEast),
    ];
    for (i, (rett, direzione, cursore)) in zone.into_iter().enumerate() {
        let risposta = egui::Area::new(egui::Id::new("bordo-finestra").with(i))
            .order(egui::Order::Foreground)
            .fixed_pos(rett.min)
            .interactable(true)
            .show(ctx, |ui| {
                let (_, risposta) = ui.allocate_exact_size(rett.size(), egui::Sense::drag());
                risposta
            })
            .inner;
        if risposta.drag_started() {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direzione));
        }
        risposta.on_hover_cursor(cursore);
    }
}

/// The production worker body: the engine is built ONCE (the font
/// cascade is the expensive half of a conversion) and serves every
/// plan the window sends; every event and every outcome travels home
/// with a repaint request. An engine that cannot build speaks the
/// typed failure and kills the worker - the window refuses further
/// conversions with the worker-gone message.
fn corpo_motore(piani: Receiver<BatchPlan>, a_casa: Sender<ToUi>, ctx: Context) {
    let motore = match Engine::new(&EngineOptions::default()) {
        Ok(motore) => motore,
        Err(errore) => {
            let _ = a_casa.send(ToUi::EngineFailed(errore.to_string()));
            ctx.request_repaint();
            return;
        }
    };
    for piano in piani {
        let avanzamento = Avanzamento {
            a_casa: a_casa.clone(),
        };
        match batch::run(&motore, &piano, &avanzamento) {
            Ok(rapporto) => {
                let _ = a_casa.send(ToUi::Report(rapporto));
            }
            Err(errore) => {
                let _ = a_casa.send(ToUi::RunFailed(errore.to_string()));
            }
        }
        ctx.request_repaint();
    }
}

/// The worker-side progress: every batch event becomes one channel
/// message home (no repaint per event - UX05 §5.3: the window wakes
/// on its own 50 ms cadence while the run is open).
struct Avanzamento {
    a_casa: Sender<ToUi>,
}

impl Progress for Avanzamento {
    fn event(&self, evento: BatchEvent) {
        // No repaint here (UX05 §5.3): the window wakes on its own
        // 50 ms cadence while the run is open - one redraw per file
        // would put the engine behind the interface.
        let _ = self.a_casa.send(ToUi::Event(evento));
    }
}

// --- the native dialog doors ---

/// The document-open dialog. Windows only (ADR-0015).
#[cfg(windows)]
fn scegli_docx() -> Option<Vec<PathBuf>> {
    rfd::FileDialog::new()
        .add_filter("Word documents (*.docx)", &["docx"])
        .pick_files()
}

#[cfg(not(windows))]
fn scegli_docx() -> Option<Vec<PathBuf>> {
    None
}

/// The folder-pick dialog. Windows only (ADR-0015).
#[cfg(windows)]
fn scegli_cartella() -> Option<PathBuf> {
    rfd::FileDialog::new().pick_folder()
}

#[cfg(not(windows))]
fn scegli_cartella() -> Option<PathBuf> {
    None
}

/// The merged-PDF save dialog. Windows only (ADR-0015).
#[cfg(windows)]
fn scegli_pdf() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("PDF documents (*.pdf)", &["pdf"])
        .set_file_name("merged.pdf")
        .save_file()
}

#[cfg(not(windows))]
fn scegli_pdf() -> Option<PathBuf> {
    None
}

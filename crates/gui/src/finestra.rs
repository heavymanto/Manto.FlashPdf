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

/// The floor of the window: the tiles and the Output panel are the
/// binding constraints. The SbS screens speak four equal slots, (W - 84) / 4;
/// the Single screen speaks three slots over the list, (W - 364 - 24) / 3
/// with the 300 px Output panel + 16 of gap - readable at W >= 958. The
/// panel rides BESIDE the list at every legal width now (the stacked
/// variant is gone, the user's verdict of the 3 dic 2026), so the floor
/// sits at the width where that split reads well: 980 (the panel keeps
/// its 300, the list keeps its table, the tiles keep their ~197 slots).
/// The builder asks the OS for it (`with_min_inner_size`) AND
/// [`prepara`](Finestra::prepara) enforces it every pass: the OS resize
/// of an undecorated window does not always honor the builder's minimum.
pub const MINIMO_FINESTRA: egui::Vec2 = egui::Vec2::new(980.0, 640.0);

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Instant;

use batch::{BatchEvent, BatchPlan, Progress};
use eframe::egui::{self, Color32, Context, Vec2};

use engine::{Engine, EngineOptions};

use crate::core::{Chiave, GuiError, OutputChoice, Session, SessionOptions, StatusState};
use crate::fonti;
use crate::lang::Lang;
use crate::settings::{Destinazione, Layout, ModoUscita, Settings};
use crate::stato::{Fase, FiltroStato};
use crate::tema::{self, ThemeId, Tinta, Token};
use crate::texts::{Catalog, migliaia};
use crate::tratto;

mod about;
/// The doc collages of the manual (screen 07): census pages that lay
/// real components on a documentation grid - `mockup` only.
#[cfg(feature = "mockup")]
mod collage;
mod comandi;
mod componenti;
mod conversione;
mod dialoghi;
mod documenti;
mod giro;
mod griglia;
mod navigazione;
mod pannello;
mod report;
mod revisione;
mod riepilogo;
mod single;
mod tabella;
use componenti::Porta;

/// The detail cards under the wizard tiles (Just converted / Fallback so
/// far on the converting screen, Fallback reasons / Slowest on the
/// summary) ride the TILE GRID (the user's review, voce 10): the left
/// card spans three columns, the right one the fourth - gap 12, the
/// column (L - 36) / 4. Returns (left width, right width).
fn carte_sulla_griglia(largo: f32) -> (f32, f32) {
    let colonna = ((largo - 36.0) / 4.0).max(80.0);
    (largo - 12.0 - colonna, colonna)
}
use tabella::{Larghezza, Tabella};
mod tile;
mod titolo;
mod toast;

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

/// The name sorting of the list (Sprint B): the three states of the
/// Document header click. A drag takes the order back to `Aggiunta`
/// - the manual order rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ordinamento {
    /// The order the documents arrived in (and any manual drag).
    #[default]
    Aggiunta,
    /// By the column's key, ascending (names natural: doc-2 before
    /// doc-10).
    Crescente(Chiave),
    /// By the column's key, descending.
    Decrescente(Chiave),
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

/// The production mover: the Recycle Bin on Windows, the Finder
/// Trash on macOS, the freedesktop Trash on Linux - all with undo
/// support; a typed refusal elsewhere.
fn sposta_nel_cestino(percorso: &Path) -> Result<(), String> {
    #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
    {
        trash::delete(percorso).map_err(|errore| errore.to_string())
    }
    #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
    {
        let _ = percorso;
        Err("the Recycle Bin is a desktop courtesy".to_owned())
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

/// The window of `MantoFlashPdf-GUI.exe`.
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
    /// The mockup fixtures freeze the toast (`fissa_toast`): it never
    /// expires on its own, so the golden frame does not depend on the
    /// machine load. Always `false` in the product.
    toast_fisso: bool,
    /// The status filter of the list (§6.3, Single screen): which
    /// pill speaks. At the end of a run with fallbacks it passes to
    /// Fallback by itself.
    filtro_stato: FiltroStato,
    /// The name sorting of the list (Sprint B): the three states of
    /// the Document header click - add order, ascending, descending.
    /// A drag takes the order back to manual (`Aggiunta`).
    ordinamento: Ordinamento,
    /// The row a drag is carrying (Sprint B): the index of the row
    /// in the SESSION order, `None` at rest.
    trascina: Option<usize>,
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
    /// The auto-scroll of the Single list follows the run front
    /// (CLAUDE's voice 19): `true` when the USER took the list and
    /// the following waits for the front to return into the dead
    /// zone. Resets at every Convert.
    segui_sospeso: bool,
    /// The chase is riding (CLAUDE's voice 19): the front left the
    /// dead zone and the view is travelling to the ⅓ anchor - the
    /// dead zone decides WHEN a chase starts, never when it stops.
    segui_in_caccia: bool,
    /// The filters drawer of the Single toolbar (CLAUDE's voice 21):
    /// `false` = closed (the default, the user's «cosi' e' pulito»).
    /// Session state only - it never persists, it reopens closed.
    cassetto_filtri: bool,
    /// The user touched the Filters toggle during THIS run
    /// (CLAUDE's voice 21): their choice wins over the auto-open.
    /// Resets at every Convert.
    cassetto_toccato: bool,
    /// The drawer's animated opening (CLAUDE's voice 21): 0 closed,
    /// 40 open - the table slides, the same chase of the auto-scroll.
    cassetto_apertura: f32,
    /// The scroll offset the auto-scroll itself wrote last frame
    /// (CLAUDE's voice 19): any drift from it is the USER's hand
    /// (wheel or bar) and suspends the following. `None` = baseline
    /// at the next frame.
    offset_atteso: Option<f32>,
    /// The resizable column widths (B6): `None` = the census default
    /// (the Larghezza spec speaks), `Some(w)` = fixed at w. One array
    /// per view; session state, not persisted.
    colonne_1b: [Option<f32>; 4],
    colonne_single: [Option<f32>; 6],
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

    /// The mockup NRT only: the view-switch toast stays until dismissed
    /// (its five-second expiry reads the wall clock).
    #[cfg(feature = "mockup")]
    pub fn fissa_toast(&mut self) {
        self.toast_fisso = true;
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
            toast_fisso: false,
            filtro_stato: FiltroStato::All,
            ordinamento: Ordinamento::Aggiunta,
            trascina: None,
            pulisce_destinazione: false,
            passo_manuale: None,
            soglia_passo_2_ms: SOGLIA_PASSO_2_MS,
            conferma: None,
            segui_sospeso: false,
            segui_in_caccia: false,
            cassetto_filtri: false,
            cassetto_toccato: false,
            cassetto_apertura: 0.0,
            offset_atteso: None,
            colonne_1b: [None; 4],
            colonne_single: [None; 6],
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
}

impl eframe::App for Finestra {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.giro(ctx);
    }
}

/// The painter helpers of the shell.
trait PittoreExt {
    /// Paint `gallea` at `x`, vertically centered in `rett`.
    fn testo_centrato_v(
        &self,
        x: f32,
        rett: egui::Rect,
        gallea: Arc<egui::Galley>,
        colore: Color32,
    );

    /// The table-cell twin of `testo_centrato_v`: same paint, but the
    /// text never leaves its cell - a narrowed column CLIPS its
    /// content instead of spilling it over the neighbour (the user's
    /// voice of the 4 dic: «le colonne si possono sovrapporre e le X
    /// passano sotto»). The clip rides ONLY when the galley's INK
    /// would really cross: every clip rect splits the tessellation
    /// into its own mesh and the golden fingerprint reads the mesh
    /// count (the lesson of the one grid: same vertices, different
    /// grouping, red baseline), so a resting cell keeps the plain
    /// path and the baseline bytes. Outside the tables a text may
    /// lawfully breathe past its rect (the long reasons of the
    /// details panel) - those callers keep `testo_centrato_v`.
    fn testo_in_cella(&self, x: f32, rett: egui::Rect, gallea: Arc<egui::Galley>, colore: Color32);
}

impl PittoreExt for egui::Painter {
    fn testo_centrato_v(
        &self,
        x: f32,
        rett: egui::Rect,
        gallea: Arc<egui::Galley>,
        colore: Color32,
    ) {
        self.galley(
            egui::pos2(x, rett.center().y - gallea.size().y / 2.0),
            gallea,
            colore,
        );
    }

    fn testo_in_cella(&self, x: f32, rett: egui::Rect, gallea: Arc<egui::Galley>, colore: Color32) {
        let pos = egui::pos2(x, rett.center().y - gallea.size().y / 2.0);
        let inchiostro = gallea.mesh_bounds.translate(pos.to_vec2());
        if inchiostro.left() < rett.left() - 1.0
            || inchiostro.right() > rett.right() + 1.0
            || inchiostro.top() < rett.top() - 1.0
            || inchiostro.bottom() > rett.bottom() + 1.0
        {
            self.with_clip_rect(rett.intersect(self.clip_rect()))
                .galley(pos, gallea, colore);
        } else {
            self.galley(pos, gallea, colore);
        }
    }
}

/// One no-wrap galley (the plain `layout_no_wrap` of the fonts).
fn galley_semplice(
    ui: &egui::Ui,
    testo: impl Into<String>,
    font: egui::FontId,
    colore: Color32,
) -> Arc<egui::Galley> {
    ui.fonts(|fonti| fonti.layout_no_wrap(testo.into(), font, colore))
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
    let gal = galley_semplice(ui, testo.clone(), font.clone(), colore);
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
    galley_semplice(ui, format!("{prefisso}\u{2026}"), font, colore)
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
    let intero = galley_semplice(ui, testo.clone(), font.clone(), colore);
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
            return galley_semplice(ui, ricomponi(testa, coda), font, colore);
        }
        if larghezza >= largo - 7.0 || testa + coda >= lungo {
            return galley_semplice(ui, ricomponi(testa, coda), font, colore);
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
    /// The SESSION index of the row (Sprint B): the drag target
    /// speaks session positions, so a filtered list still drops to
    /// the right place.
    indice: usize,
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

/// The document-open dialog (Windows, macOS NSOpenPanel, the Linux
/// xdg-portal - F3 of the port).
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn scegli_docx() -> Option<Vec<PathBuf>> {
    rfd::FileDialog::new()
        .add_filter("Word documents (*.docx)", &["docx"])
        .pick_files()
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn scegli_docx() -> Option<Vec<PathBuf>> {
    None
}

/// The folder-pick dialog.
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn scegli_cartella() -> Option<PathBuf> {
    rfd::FileDialog::new().pick_folder()
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn scegli_cartella() -> Option<PathBuf> {
    None
}

/// The merged-PDF save dialog.
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
fn scegli_pdf() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("PDF documents (*.pdf)", &["pdf"])
        .set_file_name("merged.pdf")
        .save_file()
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn scegli_pdf() -> Option<PathBuf> {
    None
}

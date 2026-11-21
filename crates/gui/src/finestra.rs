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

//! Layer 2 of I-13 (series T15p-T15t, ADR-0013): the egui shell. It
//! paints every pixel, so the MantoPad themes apply to the letter;
//! it owns no conversion, discovery or merge logic - the injected
//! [`Session`] decides everything, the window only carves it at
//! every pass. The `giro` of one pass is the same `update` eframe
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
use eframe::egui::{self, Align2, Color32, Context, FontId, Stroke};

use engine::{Engine, EngineOptions};

use crate::core::{GuiError, OutputChoice, Session, SessionOptions, StatusState};
use crate::icone;
use crate::lang::Lang;
use crate::settings::{Settings, StilePulsanti};
use crate::temi::stile::{self, Tavolozza};
use crate::temi::term::ThemeId;
use crate::texts::Catalog;

/// The draft of the settings popup (T15y, the reviser's law of 20
/// nov 2026): what the combos edit - and wear LIVE, the window
/// applies it the moment it changes. `*_prima` remember what the
/// window wore when the popup OPENED: Cancel (and the X) go back
/// there; OK keeps what is worn and saves it.
struct ImpostazioniBozza {
    lingua: Lang,
    tema: ThemeId,
    stile: StilePulsanti,
    /// What the window spoke when the popup opened.
    lingua_prima: Lang,
    /// What the window wore when the popup opened.
    tema_prima: ThemeId,
    /// What the window wore on its doors when the popup opened.
    stile_prima: StilePulsanti,
}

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
    /// The palette of the theme (recomputed when the theme changes).
    tavolozza: Tavolozza,
    /// The theme the palette and the egui visuals were computed for.
    tema_applicato: Option<ThemeId>,
    /// The button style the window wears (T15-icone): written labels
    /// or the ratified glyphs.
    stile: StilePulsanti,
    /// Whether the icon family was registered on the context (once:
    /// `set_fonts` is not cheap, and the family never changes).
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
    /// The elapsed time of the last RESOLVED run (T15w): the fused
    /// status row keeps speaking it after the run closes, until the
    /// next one starts.
    ultimo_tempo_ms: Option<u64>,
    /// The first output (or the merged PDF) the open-folder door
    /// reveals, set when a run resolves.
    rivela: Option<PathBuf>,
    /// The typed message of the popup (add failures, engine and run
    /// failures, the empty-session refusal), closed by its OK.
    messaggio: Option<String>,
    /// The draft of the settings popup: `None` when the popup is
    /// closed. It always starts from what the window wears NOW.
    bozza: Option<ImpostazioniBozza>,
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

    /// The window over a scripted worker body: the test door of the
    /// marshalling (a body without an engine, `tests\azioni.rs`).
    pub fn con_corpo(session: Session, theme: ThemeId, corpo: CorpoDelWorker) -> Finestra {
        let (a_casa_tx, a_casa) = mpsc::channel::<ToUi>();
        Finestra {
            session,
            tr: Catalog::default(),
            theme,
            tavolozza: Tavolozza::di(theme),
            tema_applicato: None,
            stile: StilePulsanti::DEFAULT,
            fonti_pronti: false,
            filtro: String::new(),
            ricorsivo: false,
            unione: false,
            salta_esistenti: false,
            in_corsa: false,
            motore_morto: false,
            corsa_iniziata: None,
            ultimo_tempo_ms: None,
            rivela: None,
            messaggio: None,
            bozza: None,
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

    /// Whether the settings popup is open.
    pub fn impostazioni_aperti(&self) -> bool {
        self.bozza.is_some()
    }

    /// Opens the settings popup: the draft starts from what the
    /// window wears NOW - never from a draft thrown away before -
    /// and REMEMBERS it: that is where Cancel goes back to.
    pub fn apri_impostazioni(&mut self) {
        self.bozza = Some(ImpostazioniBozza {
            lingua: self.lingua_corrente(),
            tema: self.theme,
            stile: self.stile,
            lingua_prima: self.lingua_corrente(),
            tema_prima: self.theme,
            stile_prima: self.stile,
        });
    }

    /// Writes the draft's language (the combo door; a closed popup
    /// keeps the no-op honest): it applies NOW - the window speaks it
    /// while the popup is still open (the live preview of T15y).
    pub fn bozza_lingua(&mut self, lingua: Lang) {
        if let Some(bozza) = self.bozza.as_mut() {
            bozza.lingua = lingua;
        } else {
            return;
        }
        self.set_language(lingua);
    }

    /// Writes the draft's theme (the combo door): it applies NOW -
    /// the window wears it while the popup is still open.
    pub fn bozza_tema(&mut self, tema: ThemeId) {
        if let Some(bozza) = self.bozza.as_mut() {
            bozza.tema = tema;
        } else {
            return;
        }
        self.set_theme(tema);
    }

    /// Writes the draft's button style (the combo door, T15-icone):
    /// it applies NOW - the doors wear the glyphs while the popup is
    /// still open (the live preview of T15y).
    pub fn bozza_stile(&mut self, stile: StilePulsanti) {
        if let Some(bozza) = self.bozza.as_mut() {
            bozza.stile = stile;
        } else {
            return;
        }
        self.set_stile(stile);
    }

    /// OK: what the window wears NOW (the combos applied it live) is
    /// confirmed and `settings.txt` is written to the settings path.
    /// A write failure speaks the typed message; the settings still
    /// apply for this session.
    pub fn conferma_impostazioni(&mut self) {
        let Some(bozza) = self.bozza.take() else {
            return;
        };
        self.set_language(bozza.lingua);
        self.set_theme(bozza.tema);
        self.set_stile(bozza.stile);
        let salvate = Settings {
            lang: bozza.lingua,
            theme: bozza.tema,
            stile: bozza.stile,
        };
        if let Err(errore) = Settings::save(&self.percorso_impostazioni, &salvate) {
            self.messaggio = Some(self.tr.msg_settings_save_failed(&errore));
        }
    }

    /// Cancel (and the X of the popup): the window goes back to what
    /// it wore when the popup OPENED - the live preview is undone,
    /// nothing is written.
    pub fn annulla_impostazioni(&mut self) {
        let Some(bozza) = self.bozza.take() else {
            return;
        };
        self.set_language(bozza.lingua_prima);
        self.set_theme(bozza.tema_prima);
        self.set_stile(bozza.stile_prima);
    }

    /// Where OK writes the settings (the test door: the exe's own
    /// file is never touched by a test).
    pub fn imposta_percorso_impostazioni(&mut self, percorso: PathBuf) {
        self.percorso_impostazioni = percorso;
    }

    /// The language the window speaks right now: that of its
    /// catalog (the session keeps its own, in step via
    /// `set_language` - one door, they cannot diverge).
    fn lingua_corrente(&self) -> Lang {
        self.tr.lang()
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

    /// Swaps the button style of a live window (T15-icone): the next
    /// pass repaints the doors - written labels or glyphs.
    pub fn set_stile(&mut self, stile: StilePulsanti) {
        self.stile = stile;
    }

    /// The button style the window wears right now.
    pub fn stile(&self) -> StilePulsanti {
        self.stile
    }

    /// Speaks a language for the window (columns) and for the session
    /// (status lines) together.
    pub fn set_language(&mut self, lang: Lang) {
        self.tr = Catalog::new(lang);
        self.session.set_language(lang);
    }

    /// The face of a door button (T15-icone): the localized label -
    /// or the ratified glyph in the icon family, "un po' grandi",
    /// when the window wears icons. The tooltip is the T15v tip in
    /// both styles: it is self-describing, so the icon keeps it as
    /// is.
    fn pulsante(&self, glifo: &'static str, etichetta: &str) -> egui::RichText {
        match self.stile {
            StilePulsanti::Testo => egui::RichText::new(etichetta),
            StilePulsanti::Icone => egui::RichText::new(glifo)
                .family(egui::FontFamily::Name(icone::FAMIGLIA.into()))
                .size(icone::CORPO),
        }
    }

    /// The status line color of a core state (the T15l D5 law on the
    /// MantoPad palette): ok is the green of the theme, a stale
    /// filter the warning yellow, a failure the error red.
    pub fn status_color(&self, state: StatusState) -> Color32 {
        match state {
            StatusState::Ok => self.tavolozza.log_info,
            StatusState::Stale => self.tavolozza.log_avviso,
            StatusState::Failed => self.tavolozza.log_errore,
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
    /// mode re-anchors on a directory.
    pub fn imposta_unione(&mut self, unione: bool) {
        self.unione = unione;
        let attuale = self.session.output().cloned();
        let dir = match &attuale {
            Some(OutputChoice::Separate { dir, .. }) => Some(dir.clone()),
            Some(OutputChoice::Merge { file }) => file.parent().map(Path::to_path_buf),
            None => None,
        };
        match (unione, attuale) {
            (true, Some(OutputChoice::Merge { .. }))
            | (false, Some(OutputChoice::Separate { .. })) => {}
            (true, _) => {
                let file = dir.unwrap_or_default().join("merged.pdf");
                self.session.set_output(OutputChoice::Merge { file });
            }
            (false, _) => {
                self.session.set_output(OutputChoice::Separate {
                    dir: dir.unwrap_or_default(),
                    existing: self.politica(),
                });
            }
        }
    }

    /// Sets the collision policy of the surface (the checkbox door):
    /// it reaches the options AND the current separate output (the
    /// composition choice of the old shell, T15e).
    pub fn imposta_salta_esistenti(&mut self, salta: bool) {
        self.salta_esistenti = salta;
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
    /// merge mode (a missing extension becomes `.pdf`).
    pub fn uscita_scelta(&mut self, percorso: &Path) {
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
        if self.in_corsa {
            return;
        }
        if self.motore_morto {
            self.messaggio = Some(self.tr.msg_worker_gone().to_owned());
            return;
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
                Ok(ToUi::Event(evento)) => self.session.apply(evento),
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
            let _ = std::process::Command::new("explorer")
                .arg(format!("/select,{}", percorso.display()))
                .spawn();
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
        match self.corsa_iniziata {
            Some(iniziata) => Some(
                self.tr
                    .elapsed_seconds(iniziata.elapsed().as_millis() as u64),
            ),
            None => self.ultimo_tempo_ms.map(|ms| self.tr.elapsed_seconds(ms)),
        }
    }

    /// One pass of the window: the same `update` eframe calls on
    /// every frame, and what the tests call headless.
    pub fn giro(&mut self, ctx: &Context) {
        // The colors of egui (panels, menus, popups) are those of the
        // theme: recomputed only when the theme changes.
        if self.tema_applicato != Some(self.theme) {
            self.tavolozza = Tavolozza::di(self.theme);
            ctx.set_visuals(stile::visuals(&self.tavolozza));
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
        // The icon family (T15-icone), registered ONCE as a safety
        // net: `main` registers it at creation (active from the
        // first pass), and a headless context gets it here - but
        // `set_fonts` only becomes active at the START of THE NEXT
        // pass, so this cannot serve the pass that runs it. The
        // glyphs of the icon buttons speak only the bundled
        // emoji-icon-font: in the default Proportional chain
        // NotoEmoji would win every natural emoji codepoint and
        // paint an outline emoji instead of the solid icon (passo 0
        // sonda). In text style this is a no-op comparison.
        if !self.fonti_pronti {
            ctx.set_fonts(icone::definizioni());
            self.fonti_pronti = true;
        }
        // The palette of the pass, registered for the popups (T15s).
        stile::registra(ctx, &self.tavolozza);
        // The marshalling drain, first thing: what the worker sent
        // home since the last pass folds into the session now (the
        // repaint request is what woke the window).
        self.scarica();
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
        // The fused status strip (T15w): the bottom-most row carries
        // everything about the run together - the current message on
        // the left (the whole sentence comes from the core, the window
        // only colors it by state; hand-placed so the color is the
        // state color, a plain Label would keep the style text color),
        // the processed counter, the progress bar and the elapsed
        // time on the right.
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.set_min_height(26.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // The elapsed time of the run: live while it is open,
                // the final one of the last run afterwards.
                if let Some(testo) = self.testo_tempo() {
                    ui.label(testo);
                }
                // The bar owns its width: without one the widget
                // collapses to a dot (the T15r sonda caught it). The
                // percent speaks in the counter, not twice. The bar
                // and the counter speak about a RUN: at rest (queue
                // loaded, no run yet) the strip carries the message
                // only - the probe on the real window caught the
                // zero-progress pill painting its minimum fill with
                // nothing to say.
                let avanzamento = self.session.progress();
                if avanzamento.state != crate::core::RunState::Idle {
                    let barra = if self.in_fusione() {
                        egui::ProgressBar::new(0.0)
                            .animate(true)
                            .desired_width(140.0)
                    } else {
                        let frazione = if avanzamento.total == 0 {
                            0.0
                        } else {
                            avanzamento.done as f32 / avanzamento.total as f32
                        };
                        egui::ProgressBar::new(frazione).desired_width(140.0)
                    };
                    ui.add(barra);
                    // The processed counter: "Elaborati: 12/50 | 24%".
                    if avanzamento.total > 0 {
                        ui.label(self.tr.processed_count(avanzamento.done, avanzamento.total));
                    }
                }
                // The message fills what remains of the row, clipped
                // at the counter's edge (a long summary line is cut,
                // never pushed under the cluster).
                let line = self.session.status_text();
                let color = self.status_color(self.session.status_state());
                let larghezza = ui.available_width().max(0.0);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(larghezza, 20.0), egui::Sense::hover());
                let pittore = ui.painter().with_clip_rect(rect);
                pittore.text(
                    rect.left_center() + egui::vec2(8.0, 0.0),
                    Align2::LEFT_CENTER,
                    line,
                    FontId::default(),
                    color,
                );
            });
        });
        // The output zone (T15x, the reviser's correction on the real
        // window): a STACK - the mode choice and the destination row
        // speak first, and the BIG Convert door stands below them,
        // horizontally centered: the door of the whole window, in the
        // middle of it. The input row above only feeds the queue.
        egui::TopBottomPanel::bottom("uscita").show(ctx, |ui| {
            egui::Frame::NONE.inner_margin(6.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    let schermo_fg = self.tavolozza.schermo_fg;
                    etichette_fisse(ui, schermo_fg, |ui| {
                        ui.radio_value(&mut self.unione, false, self.tr.separate());
                        ui.radio_value(&mut self.unione, true, self.tr.merge());
                        if ui
                            .checkbox(&mut self.salta_esistenti, self.tr.skip_existing())
                            .changed()
                        {
                            self.imposta_salta_esistenti(self.salta_esistenti);
                        }
                    });
                });
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add_enabled(
                                self.rivela.is_some(),
                                egui::Button::new(
                                    self.pulsante(icone::OPEN_OUTPUT, self.tr.open_output()),
                                ),
                            )
                            .on_hover_text(self.tr.open_output_tip())
                            .clicked()
                        {
                            self.apri_uscita();
                        }
                        if ui
                            .add(egui::Button::new(
                                self.pulsante(icone::CHOOSE_OUTPUT, self.tr.choose_output()),
                            ))
                            .on_hover_text(self.tr.choose_output_tip())
                            .clicked()
                        {
                            self.scegli_uscita();
                        }
                        // The destination line fills the rest of the
                        // row, cut at the doors' edge (a long path
                        // never pushes them away) - and it SPEAKS
                        // FROM THE LEFT (T15z, the reviser's
                        // correction): a label inherits the layout
                        // direction of its ui, so a right-to-left row
                        // would right-justify the text against the
                        // doors; the text is allocated in its own
                        // left-to-right rect and starts where the row
                        // starts.
                        let testo = self.tr.output_row(self.session.output());
                        let larghezza = ui.available_width().max(0.0);
                        ui.allocate_ui_with_layout(
                            egui::vec2(larghezza, ui.spacing().interact_size.y),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(egui::Label::new(testo).truncate());
                            },
                        );
                    });
                });
                ui.add_space(4.0);
                // "CONVERTI grande in centro": a bigger font and a
                // floor size make the door of the whole window, and it
                // stands in the middle of the zone.
                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    // In icon style the door wears its bolt BESIDE its
                    // word (T15-icone-ter): one galley, the glyph in
                    // the icon family, both sections at the door body.
                    // The sections carry a PLACEHOLDER color: the
                    // button replaces it with its own live text color
                    // (idle or hovered) at paint time.
                    let converti = match self.stile {
                        StilePulsanti::Testo => egui::Button::new(
                            egui::RichText::new(self.tr.convert()).size(FONTE_CONVERTI),
                        ),
                        StilePulsanti::Icone => {
                            let mut porta = egui::text::LayoutJob::default();
                            porta.append(
                                icone::CONVERTI,
                                0.0,
                                egui::TextFormat::simple(
                                    egui::FontId::new(
                                        FONTE_CONVERTI,
                                        egui::FontFamily::Name(icone::FAMIGLIA.into()),
                                    ),
                                    Color32::PLACEHOLDER,
                                ),
                            );
                            porta.append(
                                format!(" {}", self.tr.convert()).as_str(),
                                0.0,
                                egui::TextFormat::simple(
                                    egui::FontId::new(
                                        FONTE_CONVERTI,
                                        egui::FontFamily::Proportional,
                                    ),
                                    Color32::PLACEHOLDER,
                                ),
                            );
                            egui::Button::new(porta)
                        }
                    };
                    let converti = converti.min_size(egui::vec2(130.0, 36.0));
                    if ui
                        .add_enabled(!self.in_corsa, converti)
                        .on_hover_text(self.tr.convert_tip())
                        .clicked()
                    {
                        self.converti(ctx);
                    }
                });
            });
        });
        // The input zone (T15w): every input door on ONE top row -
        // add documents, add folder, the filter with its recursion
        // flag, refresh, and the settings door at the far right.
        // Nothing about the OUTPUT lives here anymore: the queue
        // feeds from the top, the run is decided below the list.
        egui::TopBottomPanel::top("azioni").show(ctx, |ui| {
            egui::Frame::NONE.inner_margin(6.0).show(ui, |ui| {
                ui.horizontal(|ui| {
                    if ui
                        .add(egui::Button::new(
                            self.pulsante(icone::ADD_FILES, self.tr.add_files()),
                        ))
                        .on_hover_text(self.tr.add_files_tip())
                        .clicked()
                    {
                        self.aggiungi_file();
                    }
                    if ui
                        .add(egui::Button::new(
                            self.pulsante(icone::ADD_FOLDER, self.tr.add_folder()),
                        ))
                        .on_hover_text(self.tr.add_folder_tip())
                        .clicked()
                    {
                        self.aggiungi_cartella();
                    }
                    ui.separator();
                    ui.label(self.tr.filter_label());
                    let campo_filtro =
                        ui.add(egui::TextEdit::singleline(&mut self.filtro).desired_width(110.0));
                    if campo_filtro.changed() {
                        self.applica_opzioni();
                    }
                    // The Enter law of the field (the reviser's ask,
                    // 21 Nov 2026): with text in it, Enter speaks as
                    // the refresh button; an empty field stays silent.
                    if campo_filtro.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        self.conferma_filtro();
                    }
                    // T15v law, applied here too: the recursion
                    // checkbox paints no frame of its own, so its
                    // label keeps the screen text color on hover.
                    let schermo_fg = self.tavolozza.schermo_fg;
                    etichette_fisse(ui, schermo_fg, |ui| {
                        if ui
                            .checkbox(&mut self.ricorsivo, self.tr.recursive())
                            .changed()
                        {
                            self.applica_opzioni();
                        }
                    });
                    if ui
                        .add(egui::Button::new(
                            self.pulsante(icone::REFRESH, self.tr.refresh()),
                        ))
                        .on_hover_text(self.tr.refresh_tip())
                        .clicked()
                    {
                        self.aggiorna();
                    }
                    // The settings door, at the far right of the
                    // input row (the popup of T15s speaks here).
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(egui::Button::new(
                                self.pulsante(icone::SETTINGS, self.tr.settings_title()),
                            ))
                            .on_hover_text(self.tr.settings_tip())
                            .clicked()
                        {
                            self.apri_impostazioni();
                        }
                    });
                });
            });
        });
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
        egui::CentralPanel::default().show(ctx, |ui| {
            riga_della_lista(
                ui,
                [
                    self.tr.column_document(),
                    self.tr.column_status(),
                    self.tr.column_time(),
                    self.tr.column_reasons(),
                ],
            );
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt("lista-documenti")
                .animated(false)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    for row in self.session.rows() {
                        let tempo = row.ms.map(|ms| format!("{ms} ms")).unwrap_or_default();
                        let motivo = row.reason.clone().unwrap_or_default();
                        let stato = self.tr.row_status(&row.status);
                        riga_della_lista(ui, [&row.name, stato, &tempo, &motivo]);
                    }
                });
        });
        // The typed message of the popup, if one is open.
        if let Some(testo) = self.messaggio.clone() {
            egui::Window::new(crate::texts::TITLE)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(testo);
                    ui.add_space(6.0);
                    if ui.button(self.tr.settings_ok()).clicked() {
                        self.chiudi_messaggio();
                    }
                });
        }
        // The settings popup (T15y): the LIVE law - a combo change
        // applies the moment it happens (the window wears the draft
        // while the popup is open), OK keeps what is worn and saves
        // it, Cancel - and the X - go back to what the window wore
        // when the popup opened. The draft is taken OUT of the window
        // for the pass, so the closure edits a local while `self`
        // stays readable for the captions.
        if self.bozza.is_some() {
            let mut bozza = self.bozza.take().expect("the draft was checked");
            let prima_lingua = bozza.lingua;
            let prima_tema = bozza.tema;
            let prima_stile = bozza.stile;
            let mut aperta = true;
            let mut premuto_ok = false;
            let mut premuto_annulla = false;
            egui::Window::new(self.tr.settings_title())
                .open(&mut aperta)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    // The window must wear its FULL content width
                    // (T15-icone-bis): the egui window opens at its
                    // default width (340), wider than the widest
                    // painted row - so the frame shrink-wraps to the
                    // tip line while a centered row centers on the
                    // full width, landing ~2.6 px off the painted
                    // frame. Pinning the min width to the available
                    // width makes the frame and the centering agree
                    // exactly.
                    ui.set_min_width(ui.available_width());
                    // The tip sentence LEAVES the body (T15-icone-ter,
                    // reviser: «in mezzo alla schermata è orribile,
                    // metti il testo come tool tip»): a small round
                    // info glyph takes the top right corner of the
                    // popup and speaks the sentence as its tooltip
                    // (the T15v mechanism).
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 22.0),
                        egui::Layout::right_to_left(egui::Align::Min),
                        |ui| {
                            let info = egui::Button::new(egui::RichText::new("i").strong())
                                .min_size(egui::vec2(20.0, 20.0))
                                .corner_radius(10.0);
                            ui.add(info).on_hover_text(self.tr.settings_tip());
                        },
                    );
                    ui.add_space(2.0);
                    // The three rows DISTRIBUTE across the popup
                    // (T15-icone-ter, reviser: «distribuisci meglio il
                    // testo e le combo che sono allineate bene, ma
                    // ammassate in mezza finestra»): every label speaks
                    // from a slot as wide as the widest label (the
                    // value column stays a column, T15-icone-bis) and
                    // its combo FILLS the rest of the row, reaching the
                    // right margin of the frame.
                    let font_corpo = egui::TextStyle::Body.resolve(ui.style());
                    let slot = [
                        self.tr.settings_language(),
                        self.tr.settings_theme(),
                        self.tr.settings_buttons(),
                    ]
                    .iter()
                    .map(|e| {
                        ui.fonts(|f| {
                            f.layout_delayed_color(
                                (*e).to_owned(),
                                font_corpo.clone(),
                                f32::INFINITY,
                            )
                            .size()
                            .x
                        })
                    })
                    .fold(0.0_f32, f32::max)
                        + ui.spacing().item_spacing.x;
                    /// One settings row: the label in its fixed slot,
                    /// the combo filling the rest of the width.
                    fn riga(
                        ui: &mut egui::Ui,
                        slot: f32,
                        etichetta: &str,
                        combo: &mut dyn FnMut(&mut egui::Ui),
                    ) {
                        let alta = ui.spacing().interact_size.y;
                        let larghezza = ui.available_width();
                        ui.allocate_ui_with_layout(
                            egui::vec2(larghezza, alta),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.allocate_ui(egui::vec2(slot, alta), |ui| {
                                    ui.set_min_width(slot);
                                    ui.label(etichetta);
                                });
                                combo(ui);
                            },
                        );
                        // A breath between rows (the retired grid
                        // carried a 10 px vertical spacing; the bare
                        // row stride measured ~22 px, under the
                        // T15-icone-bis law of 26).
                        ui.add_space(7.0);
                    }
                    riga(ui, slot, self.tr.settings_language(), &mut |ui| {
                        egui::ComboBox::from_id_salt("impostazioni-lingua")
                            .selected_text(bozza.lingua.name())
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for lingua in Lang::ALL {
                                    ui.selectable_value(&mut bozza.lingua, lingua, lingua.name());
                                }
                            });
                    });
                    riga(ui, slot, self.tr.settings_theme(), &mut |ui| {
                        egui::ComboBox::from_id_salt("impostazioni-tema")
                            .selected_text(self.tr.settings_theme_name(bozza.tema))
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                for tema in ThemeId::ALL {
                                    ui.selectable_value(
                                        &mut bozza.tema,
                                        tema,
                                        self.tr.settings_theme_name(tema),
                                    );
                                }
                            });
                    });
                    riga(ui, slot, self.tr.settings_buttons(), &mut |ui| {
                        egui::ComboBox::from_id_salt("impostazioni-stile")
                            .selected_text(match bozza.stile {
                                StilePulsanti::Testo => self.tr.settings_style_text(),
                                StilePulsanti::Icone => self.tr.settings_style_icons(),
                            })
                            .width(ui.available_width())
                            .show_ui(ui, |ui| {
                                ui.selectable_value(
                                    &mut bozza.stile,
                                    StilePulsanti::Testo,
                                    self.tr.settings_style_text(),
                                );
                                ui.selectable_value(
                                    &mut bozza.stile,
                                    StilePulsanti::Icone,
                                    self.tr.settings_style_icons(),
                                );
                            });
                    });
                    // OK/Cancel stand in the MIDDLE of the popup
                    // (T15-icone-bis: they were left-aligned). The
                    // centered parent (`top_down(Align::Center)`,
                    // the CONVERTI pattern) centers any child
                    // NARROWER than the row - but `ui.horizontal`
                    // grabs the full available width, and an
                    // ANALYTICAL row width (galley + padding) drifts
                    // a few px from the real button frame. So each
                    // button is FORCED to its measured size
                    // (`add_sized`): the row width is then exact by
                    // construction, the parent centers it exactly,
                    // and each button centers its own text.
                    let font = egui::TextStyle::Button.resolve(ui.style());
                    let pad = ui.style().spacing.button_padding.x;
                    let tra = ui.style().spacing.item_spacing.x;
                    let misura = |testo: &str| -> f32 {
                        ui.fonts(|f| {
                            f.layout_delayed_color(testo.to_owned(), font.clone(), f32::INFINITY)
                                .size()
                                .x
                        })
                    };
                    let w_ok = misura(self.tr.settings_ok()) + 2.0 * pad;
                    let w_no = misura(self.tr.settings_cancel()) + 2.0 * pad;
                    ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                        let alta = ui.spacing().interact_size.y;
                        ui.allocate_ui_with_layout(
                            egui::vec2(w_ok + w_no + tra, alta),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                if ui
                                    .add_sized(
                                        [w_ok, alta],
                                        egui::Button::new(self.tr.settings_ok()),
                                    )
                                    .clicked()
                                {
                                    premuto_ok = true;
                                }
                                if ui
                                    .add_sized(
                                        [w_no, alta],
                                        egui::Button::new(self.tr.settings_cancel()),
                                    )
                                    .clicked()
                                {
                                    premuto_annulla = true;
                                }
                            },
                        );
                    });
                });
            if premuto_ok {
                self.bozza = Some(bozza);
                self.conferma_impostazioni();
            } else if aperta && !premuto_annulla {
                // A combo change of THIS pass applies now: the live
                // preview (the next repaint wears it - the interaction
                // itself asks for the repaint).
                if bozza.tema != prima_tema {
                    self.set_theme(bozza.tema);
                }
                if bozza.lingua != prima_lingua {
                    self.set_language(bozza.lingua);
                }
                if bozza.stile != prima_stile {
                    self.set_stile(bozza.stile);
                }
                self.bozza = Some(bozza);
            } else {
                // Cancel - or the X: the same law, the window goes
                // back to what it wore at open.
                self.bozza = Some(bozza);
                self.annulla_impostazioni();
            }
        }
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

/// The column widths of the retired nwg ListView (the T15e shell),
/// in pixels: the reviser asked the list back "as it was" and the
/// nwg drawing IS the fixed-slot detailed list.
const COLONNE_DELLA_LISTA: [f32; 4] = [280.0, 110.0, 90.0, 400.0];

/// The font size of the BIG Convert door (T15w: "CONVERTI grande a
/// destra") - the body speaks at 12.5, the door of the whole window
/// shouts.
/// The body of the CONVERTI door: the reviser grew it once more on
/// the real window (T15-icone-bis, 20 nov 2026: «un po' più grande
/// il tasto converti») - 20 px, a head over the 18 px icons.
const FONTE_CONVERTI: f32 = 20.0;

/// The T15v law, as a scope (the reviser's report on the real
/// window): the frame-less widgets (radios, checkboxes) paint no
/// background of their own - egui allocates them a transparent
/// `Frame::default()` - so the MantoPad hover reversal of `colora()`
/// (right for the FILLED widgets: buttons paint their own risalto
/// background) would paint their labels in `risalto_fg` straight
/// over the panel: unreadable (white on Chiaro, near-black on
/// Night). Inside this scope the hovered, active and open labels of
/// the frame-less widgets keep the SCREEN text color; the markers
/// still take the risalto fill, so the hover feedback stays.
fn etichette_fisse(ui: &mut egui::Ui, schermo_fg: Color32, contenuto: impl FnOnce(&mut egui::Ui)) {
    ui.scope(|ui| {
        let testo = Stroke::new(1.0_f32, schermo_fg);
        let w = &mut ui.style_mut().visuals.widgets;
        for parte in [&mut w.hovered, &mut w.active, &mut w.open] {
            parte.fg_stroke = testo;
        }
        contenuto(ui);
    });
}

/// One row of the document list (the header included): four cells in
/// the fixed nwg slots. A cell longer than its slot is cut at the
/// slot edge - it never pushes the next column away.
fn riga_della_lista(ui: &mut egui::Ui, celle: [&str; 4]) {
    ui.horizontal(|ui| {
        let altezza = ui.spacing().interact_size.y;
        for (testo, larghezza) in celle.iter().zip(COLONNE_DELLA_LISTA) {
            ui.add_sized([larghezza, altezza], egui::Label::new(*testo).truncate());
        }
    });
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
            ctx: ctx.clone(),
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
/// message home, with the repaint that wakes the window.
struct Avanzamento {
    a_casa: Sender<ToUi>,
    ctx: Context,
}

impl Progress for Avanzamento {
    fn event(&self, evento: BatchEvent) {
        let _ = self.a_casa.send(ToUi::Event(evento));
        self.ctx.request_repaint();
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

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

//! The public commands and the state transitions of the window (no painting).

use super::*;

impl Finestra {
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

    /// The header of a column was clicked (Sprint B, the user's
    /// voice of the 4 dic: «mettere l'ordinamento su tutte le
    /// colonne»): the three-state cycle speaks the column's key -
    /// ascending, descending, back to the add order. The session
    /// physically reorders (the plan follows: with One merged PDF
    /// the list order IS the page order), so what the user sees is
    /// what the merge does.
    pub fn clic_intestazione(&mut self, chiave: Chiave) {
        let prossima = match self.ordinamento {
            Ordinamento::Aggiunta => Ordinamento::Crescente(chiave),
            Ordinamento::Crescente(k) if k == chiave => Ordinamento::Decrescente(chiave),
            Ordinamento::Decrescente(k) if k == chiave => Ordinamento::Aggiunta,
            _ => Ordinamento::Crescente(chiave),
        };
        match prossima {
            Ordinamento::Aggiunta => self.session.ordina_per_aggiunta(),
            Ordinamento::Crescente(k) => self.session.ordina_per_chiave(k, true),
            Ordinamento::Decrescente(k) => self.session.ordina_per_chiave(k, false),
        }
        self.ordinamento = prossima;
    }

    /// A row drag ends (Sprint B): the row moves to its new place and
    /// the MANUAL order takes over - any name sorting switches off,
    /// from here the user commands.
    pub fn trascina_riga(&mut self, da: usize, a: usize) {
        self.session.riordina(da, a);
        self.ordinamento = Ordinamento::Aggiunta;
    }

    /// The name sorting the list speaks (Sprint B): the arrow of the
    /// Document header.
    pub fn ordinamento(&self) -> Ordinamento {
        self.ordinamento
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
    pub(super) fn scarica_spostamento(&mut self, ctx: &Context) {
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
    pub(super) fn passo_corrente(&self) -> PassoWizard {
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
    pub(super) fn svuota_davvero(&mut self) {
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
    pub(super) fn conteggio(&self, filtro: FiltroStato) -> usize {
        self.session
            .rows()
            .iter()
            .filter(|riga| filtro.corrisponde(&riga.status, riga.reason.is_some()))
            .count()
    }

    /// Whether a row belongs to the current view of the list: the
    /// status pill speaks in the Single screen only (§6.3), the
    /// wizard table shows everything.
    pub(super) fn riga_visibile(&self, riga: &crate::core::Row) -> bool {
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
    pub(super) fn salva_preferenze(&mut self) {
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

    /// Sets the recursive flag of folder adds (the checkbox door):
    /// ONE value for the whole app (CLAUDE's voice 18) - the
    /// drop-zone checkbox of step 1 and the Sources checkbox of the
    /// Options panel speak it, and it persists in settings. It rules
    /// the NEXT adds only; the current list never rescans.
    pub fn imposta_ricorsivo(&mut self, ricorsivo: bool) {
        self.preferenze.subfolders = ricorsivo;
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
    pub(super) fn converti_davvero(&mut self, ctx: &Context) {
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
        // The auto-scroll of the run (CLAUDE's voice 19) starts
        // fresh: no suspension carried over, the offset baselines
        // at the first frame of the run.
        self.segui_sospeso = false;
        self.segui_in_caccia = false;
        self.offset_atteso = None;
        // The filters drawer's auto-open (CLAUDE's voice 21) waits
        // for the run to end: the user's touch during THIS run wins.
        self.cassetto_toccato = false;
        // The run owns the screen now: the manual step goes, the bin
        // memory of the previous run goes with it (the confirm door
        // sets it back when the bin was used).
        self.passo_manuale = None;
        self.cestinati = None;
        self.thread_lavoratori = None;
    }

    // --- internals ---

    /// The collision policy the surface asks for.
    pub(super) fn politica(&self) -> batch::ExistingFiles {
        if self.salta_esistenti {
            batch::ExistingFiles::Skip
        } else {
            batch::ExistingFiles::Overwrite
        }
    }

    /// Writes the composition state of the surface into the session
    /// options (they shape FUTURE folder adds - the T15d D3 law).
    pub(super) fn applica_opzioni(&mut self) {
        let filtro = self.filtro.trim().to_owned();
        self.session.set_options(SessionOptions {
            pattern: if filtro.is_empty() {
                None
            } else {
                Some(filtro)
            },
            recursive: self.preferenze.subfolders,
            existing: self.politica(),
        });
    }

    /// Speaks a typed planning failure as the message popup.
    pub(super) fn parla_di(&mut self, errore: GuiError) {
        self.messaggio = Some(match errore {
            GuiError::InvalidRoot(percorso) => self.tr.msg_invalid_root(&percorso),
            GuiError::InvalidPattern(testo) => self.tr.msg_invalid_pattern(&testo),
        });
    }

    /// Drains the marshalling channel: every message home folds into
    /// the session, the report closes the run. Events outside the
    /// plan change nothing (the core law; the drain adds nothing).
    pub(super) fn scarica(&mut self) {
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
    /// The filters drawer's auto-open (CLAUDE's voice 21, his
    /// recommendation, the mockup 11 speaks it): at the run's end,
    /// with errors or fallbacks, the drawer opens ONCE - the exact
    /// moment the pills serve. It rides WITH the §6.3 Fallback pass
    /// (his verdict, 5 dic 16:25): the short list and the pill that
    /// shortened it speak together. The user's touch during the run
    /// (the toggle or a pill) wins over both automations. A PUB
    /// door: the production path speaks it from
    /// [`Self::chiudi_corsa`]; the census fixture speaks it after
    /// planting the fallback reasons (in the real flow they ride the
    /// report the close already drained).
    pub fn valuta_auto_apertura_cassetto(&mut self) {
        if !self.cassetto_toccato
            && self.session.rows().iter().any(|riga| {
                matches!(riga.status, crate::core::RowStatus::Failed(_)) || riga.reason.is_some()
            })
        {
            self.cassetto_filtri = true;
        }
    }

    pub(super) fn chiudi_corsa(&mut self) {
        self.in_corsa = false;
        if let Some(iniziata) = self.corsa_iniziata.take() {
            let ms = iniziata.elapsed().as_millis() as u64;
            self.session.set_run_elapsed(ms);
            self.ultimo_tempo_ms = Some(ms);
        }
        // The filters drawer's auto-open (CLAUDE's voice 21).
        self.valuta_auto_apertura_cassetto();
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
        // §6.3 (CLAUDE's verdict, 5 dic 16:25 - it WINS over voice
        // 21's point 2, withdrawn): at the end of a run with
        // fallbacks the filter passes by itself to Fallback and the
        // drawer opens with it - the short list and its explanation
        // speak in the same instant. But the user's touch during the
        // run (the Filters toggle or a pill) wins over BOTH
        // automations: the pill stays where the user left it.
        if !self.cassetto_toccato && self.session.rows().iter().any(|riga| riga.reason.is_some()) {
            self.filtro_stato = FiltroStato::Fallback;
        }
        self.rivela = self.session.plan().and_then(|piano| match &piano.output {
            batch::OutputMode::Merge { file } => Some(file.clone()),
            batch::OutputMode::SeparateFiles { .. } => {
                piano.entries.first().map(|voce| voce.output.clone())
            }
        });
    }

    /// Reveals the first output in the file manager (the Windows
    /// explorer `/select`, the macOS Finder `open -R`; on Linux the
    /// XDG law, with the WSL courtesy of the Windows explorer on
    /// the WSL share; a no-op elsewhere).
    pub(super) fn apri_uscita(&self) {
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
        // F2 of the macOS port (7 dic 2026): the Finder reveal -
        // `open -R` selects the file in its folder, the plain `open`
        // brings the folder up when the target left.
        #[cfg(target_os = "macos")]
        {
            if percorso.exists() {
                let _ = std::process::Command::new("open")
                    .arg("-R")
                    .arg(percorso)
                    .spawn();
            } else if let Some(cartella) = percorso.parent().filter(|p| p.exists()) {
                let _ = std::process::Command::new("open").arg(cartella).spawn();
            }
        }
        // F3/F4 of the port (7 dic 2026): the Linux reveal. Under
        // WSL the courtesy speaks the Windows explorer on the WSL
        // share (`\\wsl.localhost\<distro>...` - the WSL_DISTRO_NAME
        // the environment carries): the user's file manager is the
        // Windows one, and a bare WSL carries no xdg-open nor a
        // Linux file manager at all (the collaudo caught the dead
        // door). A real Linux desktop keeps the XDG law.
        #[cfg(target_os = "linux")]
        {
            let wsl = std::env::var_os("WSL_DISTRO_NAME").is_some();
            if wsl {
                let distro = std::env::var("WSL_DISTRO_NAME").unwrap_or_default();
                // explorer.exe wants a true UNC: the Unix forward
                // slashes make it slide to a default folder (the
                // collaudo caught the home opening) - backslashes
                // all the way.
                let in_windows = |percorso: &Path| {
                    format!(
                        "\\\\wsl.localhost\\{}{}",
                        distro,
                        percorso.display().to_string().replace('/', "\\")
                    )
                };
                let seleziona = |percorso: &Path| {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(format!("/select,{}", in_windows(percorso)))
                        .spawn();
                };
                let apre = |cartella: &Path| {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(in_windows(cartella))
                        .spawn();
                };
                if percorso.exists() {
                    seleziona(percorso);
                } else if let Some(cartella) = percorso.parent().filter(|p| p.exists()) {
                    apre(cartella);
                }
            } else if let Some(cartella) = percorso.parent().filter(|p| p.exists()) {
                let _ = std::process::Command::new("xdg-open").arg(cartella).spawn();
            }
        }
        #[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
        {
            let _ = percorso;
        }
    }

    /// Whether the run is in its merge phase (every entry resolved, a
    /// merge output, no `Merged` event yet): the progress bar runs
    /// indeterminate.
    pub(super) fn in_fusione(&self) -> bool {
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
    pub(super) fn testo_tempo(&self) -> Option<String> {
        match self.trascorso_ms() {
            Some(ms) => Some(self.tr.elapsed_seconds(ms)),
            None => self.ultimo_tempo_ms.map(|ms| self.tr.elapsed_seconds(ms)),
        }
    }

    /// Whether a run resolved and the summary is still due (the phase
    /// derivation of `Fase` reads this).
    pub(super) fn corsa_chiusa(&self) -> bool {
        self.ultimo_tempo_ms.is_some() && !self.in_corsa
    }

    // --- the native dialogs (Windows only: the stubs keep the crate
    // compilable on the CI's ubuntu, where rfd has no backend) ---

    /// The add-documents dialog door.
    pub(super) fn aggiungi_file(&mut self) {
        if let Some(percorsi) = scegli_docx() {
            self.aggiungi(&percorsi);
        }
    }

    /// The add-folder dialog door.
    pub(super) fn aggiungi_cartella(&mut self) {
        if let Some(cartella) = scegli_cartella() {
            self.aggiungi(&[cartella]);
        }
    }

    /// The choose-output dialog door: a directory for the separate
    /// mode, the merged PDF for the merge.
    pub(super) fn scegli_uscita(&mut self) {
        if self.unione {
            if let Some(file) = scegli_pdf() {
                self.uscita_scelta(&file);
            }
        } else if let Some(cartella) = scegli_cartella() {
            self.uscita_scelta(&cartella);
        }
    }
}

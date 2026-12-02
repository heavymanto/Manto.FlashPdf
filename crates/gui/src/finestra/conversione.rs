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

//! Wizard step 2: the converting card and its metrics.

use super::*;

impl Finestra {
    /// The metric tiles (§6.2, mockup): four cards - label 12/500
    /// muted, value mono 600 24, and a SUB-LINE each (the folders and
    /// the size under Documents, the 4 px progress bar under
    /// Converted, the remaining estimate under Elapsed, the fallback
    /// count in warn under Avg). One paint for both views - the
    /// summary of the wizard reuses the tiles of the Single screen
    pub(super) fn le_metriche(&self, ui: &mut egui::Ui) {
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

    /// The converting screen (mockup wizard-2, §5.3): the progress
    /// HERO (the spinner and the label, the "812 of 1,248 documents"
    /// headline at 40 px with the mono numbers, the "Saving to" line,
    /// the big percent at the right, the 8 px bar), the four metric
    /// TILES (Converted with its bar, Elapsed with the remaining
    /// estimate, Avg with the worker threads - RB-2 speaks the em
    /// dash -, With fallback with the failed count), and the two
    /// cards: Just converted (live, the dots, warnSoft rows) and
    /// Fallback so far (the grouped reasons).
    pub(super) fn scheda_della_conversione(&mut self, ui: &mut egui::Ui) {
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
}

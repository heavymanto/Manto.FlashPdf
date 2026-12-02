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

//! Wizard step 3: the summary.

use super::*;

impl Finestra {
    pub(super) fn riepilogo(&mut self, ui: &mut egui::Ui) {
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
                // The HERO card (census 2.1).
                self.carta_hero(ui, &tempo, &destinazione, modo, porta_attiva);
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
                        (largo_pannello - 16.0 - LARGO_CARTA_LATERALE).max(300.0)
                    };
                    // The fallback card.
                    if !gruppi.is_empty() {
                        let rett_sinistra = egui::Rect::from_min_size(
                            origine_carte,
                            egui::vec2(largo_sinistra, 163.0),
                        );
                        let mostra_link = gruppi.iter().map(|(conta, _, _)| conta).sum::<usize>();
                        self.carta_fallback(
                            ui,
                            rett_sinistra,
                            largo_sinistra,
                            &gruppi,
                            mostra_link,
                            &mut link_cliccato,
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
                            egui::vec2(LARGO_CARTA_LATERALE, 163.0),
                        );
                        self.carta_lente(ui, rett_destra, &lente);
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

    /// The HERO card of the summary (census 2.1, R5): the text column
    /// stacks its rows with a gap of 8 and takes the width the door
    /// leaves (gap 20); the door keeps its natural width at the right,
    /// centered on the column.
    fn carta_hero(
        &mut self,
        ui: &mut egui::Ui,
        tempo: &str,
        destinazione: &str,
        modo: &str,
        porta_attiva: bool,
    ) {
        let convertiti = self.session.progress().converted;
        let mut apri = false;
        let risposta = egui::Frame::NONE
            .fill(self.token.card)
            .stroke(egui::Stroke::new(1.0_f32, self.token.border))
            .corner_radius(14.0)
            .inner_margin(egui::Margin::symmetric(26, 22))
            .show(ui, |ui| {
                let origine = ui.cursor().min;
                let largo = ui.available_width();
                // The door first: its natural width sizes the column.
                let colore_porta = if porta_attiva {
                    self.token.on_accent
                } else {
                    self.token.faint
                };
                let gallea_porta = galley_semplice(
                    ui,
                    self.tr.action_open_output().to_owned(),
                    egui::FontId::new(14.0, egui::FontFamily::Name("Inter-SemiBold".into())),
                    colore_porta,
                );
                let largo_porta = 20.0 + 18.0 + 8.0 + gallea_porta.size().x + 20.0;
                // The column leaves the door its slot (194 + gap 20):
                // a longer label grows the door into the gap, the
                // column never moves.
                let largo_colonna = (largo - 194.0 - 20.0).max(0.0);
                // The rows: check 18, headline 42, saved-to 17, bin 16.
                let mut y = origine.y;
                let mut riga = |alta: f32| {
                    let r = egui::Rect::from_min_size(
                        egui::pos2(origine.x, y),
                        egui::vec2(largo_colonna, alta),
                    );
                    y += alta + 8.0;
                    r
                };
                let r_spunta = riga(18.0);
                let r_titolo = riga(42.0);
                let r_salvo = riga(17.0);
                let r_cestino = riga(16.0);
                let alta_colonna = 18.0 + 8.0 + 42.0 + 8.0 + 17.0 + 8.0 + 16.0;
                // Check row.
                let icona_ok = egui::Rect::from_min_size(r_spunta.min, egui::vec2(18.0, 18.0));
                let gallea_ok = galley_semplice(
                    ui,
                    self.tr.summary_complete().to_owned(),
                    egui::FontId::new(13.0, egui::FontFamily::Name("Inter-SemiBold".into())),
                    self.token.ok,
                );
                // Headline: ONE run (number, word, «in», time).
                let (numero, parola) = {
                    let testo = self.tr.summary_pdfs(convertiti);
                    match testo.split_once(' ') {
                        Some((n, p)) => (n.to_owned(), format!(" {p}")),
                        None => (testo, String::new()),
                    }
                };
                let formato = |font: egui::FontId, color: Color32| egui::TextFormat {
                    font_id: font,
                    color,
                    ..Default::default()
                };
                let mut titolo = egui::text::LayoutJob::default();
                titolo.append(
                    &numero,
                    0.0,
                    formato(
                        egui::FontId::new(39.0, egui::FontFamily::Monospace),
                        self.token.text,
                    ),
                );
                titolo.append(
                    &parola,
                    0.0,
                    formato(
                        egui::FontId::new(39.0, egui::FontFamily::Name("Inter-Bold".into())),
                        self.token.text,
                    ),
                );
                titolo.append(
                    &format!(" {} ", self.tr.summary_in()),
                    0.0,
                    formato(
                        egui::FontId::new(37.0, egui::FontFamily::Proportional),
                        self.token.muted,
                    ),
                );
                titolo.append(
                    tempo,
                    0.0,
                    formato(
                        egui::FontId::new(39.0, egui::FontFamily::Monospace),
                        self.token.accent,
                    ),
                );
                let gallea_titolo = ui.fonts(|f| f.layout_job(titolo));
                // Saved-to: ONE paragraph (the path in mono).
                let mut salvo = egui::text::LayoutJob::default();
                let tondo = egui::FontId::new(14.0, egui::FontFamily::Proportional);
                salvo.append(
                    self.tr.summary_saved_to_lead(),
                    0.0,
                    formato(tondo.clone(), self.token.muted),
                );
                salvo.append(
                    destinazione,
                    0.0,
                    formato(
                        egui::FontId::new(14.0, egui::FontFamily::Monospace),
                        self.token.text,
                    ),
                );
                salvo.append(
                    &self.tr.summary_saved_to_tail(modo),
                    0.0,
                    formato(tondo, self.token.muted),
                );
                let gallea_salvo = ui.fonts(|f| f.layout_job(salvo));
                // §5.4: the bin line speaks only when the bin was used.
                let cestinati = self.cestinati.filter(|n| *n > 0);
                let gallea_cestino = cestinati.map(|n| {
                    galley_semplice(
                        ui,
                        self.tr.summary_trashed(n),
                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                        self.token.muted,
                    )
                });
                // The door: right-aligned, centered on the column.
                let r_porta = egui::Rect::from_min_size(
                    egui::pos2(
                        origine.x + largo - largo_porta,
                        origine.y + alta_colonna / 2.0 - 23.0,
                    ),
                    egui::vec2(largo_porta, 46.0),
                );
                let icona_porta = egui::Rect::from_min_size(
                    egui::pos2(r_porta.left() + 20.0, r_porta.center().y - 9.0),
                    egui::vec2(18.0, 18.0),
                );
                let pittore = ui.painter();
                tratto::spunta_cerchio(pittore, icona_ok, self.token.ok);
                pittore.testo_centrato_v(
                    icona_ok.right() + 8.0,
                    r_spunta,
                    gallea_ok,
                    self.token.ok,
                );
                pittore.testo_centrato_v(r_titolo.left(), r_titolo, gallea_titolo, self.token.text);
                pittore.testo_centrato_v(r_salvo.left(), r_salvo, gallea_salvo, self.token.text);
                let registra = crate::finestra::registro::registra;
                registra(
                    "2.1.1",
                    egui::Rect::from_min_size(origine, egui::vec2(largo_colonna, alta_colonna)),
                );
                registra("2.1.1.1", r_spunta);
                registra("2.1.1.1.1", icona_ok);
                registra("2.1.1.2", r_titolo);
                registra("2.1.1.3", r_salvo);
                if let Some(gallea) = gallea_cestino {
                    let icona = egui::Rect::from_min_size(
                        egui::pos2(r_cestino.left(), r_cestino.top() + 1.0),
                        egui::vec2(14.0, 14.0),
                    );
                    tratto::cestino(pittore, icona, self.token.muted);
                    pittore.testo_centrato_v(
                        icona.right() + 8.0,
                        r_cestino,
                        gallea,
                        self.token.muted,
                    );
                    registra("2.1.1.4", r_cestino);
                    registra("2.1.1.4.1", icona);
                }
                pittore.rect_filled(
                    r_porta,
                    10.0,
                    if porta_attiva {
                        self.token.accent
                    } else {
                        self.token.field
                    },
                );
                tratto::cartella(pittore, icona_porta, colore_porta);
                pittore.testo_centrato_v(
                    icona_porta.right() + 8.0,
                    r_porta,
                    gallea_porta,
                    colore_porta,
                );
                registra("2.1.2", r_porta);
                registra("2.1.2.1", icona_porta);
                apri = porta_attiva
                    && ui
                        .interact(r_porta, ui.id().with("porta-uscita"), egui::Sense::click())
                        .clicked();
                // The column owns the card height (the rows never moved
                // the cursor).
                ui.allocate_exact_size(egui::vec2(largo, alta_colonna), egui::Sense::hover());
            });
        crate::finestra::registro::registra("2.1", risposta.response.rect);
        if apri {
            self.apri_uscita();
        }
    }

    /// The fallback-reasons card of the summary (census 2.3.1), with the
    /// Show-documents link.
    fn carta_fallback(
        &self,
        ui: &mut egui::Ui,
        rett_sinistra: egui::Rect,
        largo_sinistra: f32,
        gruppi: &[(usize, String, String)],
        mostra_link: usize,
        link_cliccato: &mut bool,
    ) {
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
                        ui.painter()
                            .rect_filled(rett_testata, 0.0, self.token.field);
                        let gallea_titolo = galley_semplice(
                            ui,
                            self.tr.summary_fallback_reasons().to_owned(),
                            egui::FontId::new(
                                14.0,
                                egui::FontFamily::Name("Inter-SemiBold".into()),
                            ),
                            self.token.text,
                        );
                        let gallea_titolo_largo = gallea_titolo.size().x;
                        ui.painter().galley(
                            egui::pos2(rett_testata.left() + 18.0, rett_testata.top() + 12.0),
                            gallea_titolo,
                            self.token.text,
                        );
                        crate::finestra::registro::registra(
                            "2.3.1.1.1",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 18.0, rett_testata.top() + 12.0),
                                egui::vec2(gallea_titolo_largo, 17.0),
                            ),
                        );
                        // The link (census
                        // 2.3.1.1.2): «Show 14
                        // documents», accent, at the
                        // right edge.
                        // R5: the link box IS its galley,
                        // anchored 18 inside the right edge.
                        let gallea_link = galley_semplice(
                            ui,
                            self.tr.summary_show_n(mostra_link),
                            egui::FontId::new(13.0, egui::FontFamily::Proportional),
                            self.token.accent,
                        );
                        let rett_link = egui::Rect::from_min_size(
                            egui::pos2(
                                rett_testata.right() - 18.0 - gallea_link.size().x,
                                rett_testata.top() + 12.5,
                            ),
                            egui::vec2(gallea_link.size().x, 16.0),
                        );
                        ui.painter().galley(
                            egui::pos2(
                                rett_link.right() - gallea_link.size().x,
                                rett_link.center().y - gallea_link.size().y / 2.0,
                            ),
                            gallea_link,
                            self.token.accent,
                        );
                        crate::finestra::registro::registra("2.3.1.1.2", rett_link);
                        crate::finestra::registro::registra("2.3.1.1", rett_testata);
                        if ui
                            .interact(
                                rett_link,
                                ui.id().with("link-fallback"),
                                egui::Sense::click(),
                            )
                            .clicked()
                        {
                            *link_cliccato = true;
                        }
                        // The reason rows (census
                        // 2.3.1.2+): 40 tall, the
                        // mono count, the feature,
                        // the static detail at the
                        // right (RB-7).
                        let id_riga = ["2.3.1.2", "2.3.1.3", "2.3.1.4"];
                        for (i, (conta, feature, _)) in gruppi.iter().take(3).enumerate() {
                            let (rett_riga, _) = ui.allocate_exact_size(
                                egui::vec2(largo_interno, 40.0),
                                egui::Sense::hover(),
                            );
                            crate::finestra::registro::registra(id_riga[i], rett_riga);
                            let pittore = ui.painter();
                            // The count (census:
                            // mono 13 warn, the 28x15
                            // slot at +18).
                            let rett_conta = egui::Rect::from_min_size(
                                egui::pos2(rett_riga.left() + 18.0, rett_riga.top() + 12.0),
                                egui::vec2(28.0, 15.0),
                            );
                            let gallea_conta = galley_semplice(
                                ui,
                                conta.to_string(),
                                egui::FontId::new(13.0, egui::FontFamily::Monospace),
                                self.token.warn,
                            );
                            pittore.testo_centrato_v(
                                rett_conta.left(),
                                rett_conta,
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
                            // R6: the detail box IS its galley,
                            // right-aligned 18 inside the row.
                            let largo_dettaglio = galley_semplice(
                                ui,
                                self.tr.fallback_detail(feature).to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                            .size()
                            .x;
                            let rett_dettaglio = egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_riga.right() - 18.0 - largo_dettaglio,
                                    rett_riga.top() + 12.0,
                                ),
                                egui::vec2(largo_dettaglio, 15.0),
                            );
                            if !self.tr.fallback_detail(feature).is_empty() {
                                let gallea_dettaglio = galley_semplice(
                                    ui,
                                    self.tr.fallback_detail(feature).to_owned(),
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                );
                                pittore.testo_centrato_v(
                                    rett_dettaglio.right() - gallea_dettaglio.size().x,
                                    rett_dettaglio,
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
                                egui::pos2(rett_riga.left() + 58.0, rett_riga.top() + 11.0),
                                egui::vec2(
                                    (rett_dettaglio.left() - 12.0 - rett_riga.left() - 58.0)
                                        .max(60.0),
                                    17.0,
                                ),
                            );
                            let gallea_feature = galley_semplice(
                                ui,
                                feature.clone(),
                                egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                self.token.text,
                            );
                            pittore.testo_centrato_v(
                                rett_feature.left(),
                                rett_feature,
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
                crate::finestra::registro::registra("2.3.1", risposta_carta.response.rect);
            },
        );
    }

    /// The slowest-documents card of the summary (census 2.3.2).
    fn carta_lente(&self, ui: &mut egui::Ui, rett_destra: egui::Rect, lente: &[(String, u128)]) {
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
                        let largo_interno = LARGO_CARTA_LATERALE - 2.0;
                        ui.set_min_width(largo_interno);
                        ui.set_max_width(largo_interno);
                        ui.spacing_mut().item_spacing.y = 0.0;
                        // The header (census
                        // 2.3.2.1): 42 on field.
                        let (rett_testata, _) = ui.allocate_exact_size(
                            egui::vec2(largo_interno, 42.0),
                            egui::Sense::hover(),
                        );
                        ui.painter()
                            .rect_filled(rett_testata, 0.0, self.token.field);
                        let gallea_titolo = galley_semplice(
                            ui,
                            self.tr.summary_slowest().to_owned(),
                            egui::FontId::new(
                                14.0,
                                egui::FontFamily::Name("Inter-SemiBold".into()),
                            ),
                            self.token.text,
                        );
                        let gallea_titolo_largo = gallea_titolo.size().x;
                        ui.painter().galley(
                            egui::pos2(rett_testata.left() + 18.0, rett_testata.top() + 12.0),
                            gallea_titolo,
                            self.token.text,
                        );
                        crate::finestra::registro::registra(
                            "2.3.2.1.1",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 18.0, rett_testata.top() + 12.0),
                                egui::vec2(gallea_titolo_largo, 17.0),
                            ),
                        );
                        crate::finestra::registro::registra("2.3.2.1", rett_testata);
                        // The rows (census
                        // 2.3.2.2+): the name, the
                        // mono time at the right.
                        let id_riga = ["2.3.2.2", "2.3.2.3", "2.3.2.4"];
                        for (i, (nome, ms)) in lente.iter().take(3).enumerate() {
                            let (rett_riga, _) = ui.allocate_exact_size(
                                egui::vec2(largo_interno, 40.0),
                                egui::Sense::hover(),
                            );
                            crate::finestra::registro::registra(id_riga[i], rett_riga);
                            let pittore = ui.painter();
                            // The time (census .2):
                            // the fixed box at the
                            // right, mono 12 faint.
                            let gallea_tempo = galley_semplice(
                                ui,
                                format!("{:.1} ms", *ms as f64),
                                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                self.token.faint,
                            );
                            // R6: the time box IS its galley,
                            // right-aligned 18 inside the row.
                            let rett_tempo = egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_riga.right() - 18.0 - gallea_tempo.size().x,
                                    rett_riga.top() + 12.5,
                                ),
                                egui::vec2(gallea_tempo.size().x, 14.0),
                            );
                            pittore.testo_centrato_v(
                                rett_tempo.right() - gallea_tempo.size().x,
                                rett_tempo,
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
                                egui::pos2(rett_riga.left() + 18.0, rett_riga.top() + 11.0),
                                egui::vec2(
                                    (rett_tempo.left() - 12.0 - rett_riga.left() - 18.0).max(60.0),
                                    17.0,
                                ),
                            );
                            let gallea_nome = galley_semplice(
                                ui,
                                nome.clone(),
                                egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                self.token.text,
                            );
                            pittore.with_clip_rect(rett_nome).galley(
                                egui::pos2(
                                    rett_nome.left(),
                                    rett_nome.center().y - gallea_nome.size().y / 2.0,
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
                crate::finestra::registro::registra("2.3.2", risposta_carta.response.rect);
            },
        );
    }
}

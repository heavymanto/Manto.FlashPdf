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
}

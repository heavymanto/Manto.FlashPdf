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

//! The metric tiles row (wizard and Single screen).

use super::*;

impl Finestra {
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
    pub(super) fn largo_pannello(&self, single: bool, larghezza_finestra: f32) -> f32 {
        let base = if single { 300.36 } else { 340.31 };
        let tetto = if single { 340.0 } else { 380.0 };
        (base + (larghezza_finestra - 1280.0).max(0.0) * 0.001)
            .min(tetto)
            .max(base)
    }

    pub(super) fn le_tile(
        &self,
        ui: &mut egui::Ui,
        tiles: [Tile<'_>; 4],
        prefisso: &str,
        singola: bool,
    ) {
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
    pub(super) fn una_tile(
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
}

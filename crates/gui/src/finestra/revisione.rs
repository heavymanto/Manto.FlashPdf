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

//! Wizard step 1b: the review list.

use super::*;

impl Finestra {
    pub(super) fn revisione(&mut self, ui: &mut egui::Ui, stretto: bool) {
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
                    let gallea_titolo = galley_semplice(
                        ui,
                        self.tr.bottom_documents(righe.len()),
                        egui::FontId::new(18.0, egui::FontFamily::Name("Inter-Bold".into())),
                        self.token.text,
                    );
                    ui.painter().galley(
                        egui::pos2(
                            origine.x + 18.0,
                            origine.y + 16.0 + 10.5 - gallea_titolo.size().y / 2.0,
                        ),
                        gallea_titolo,
                        self.token.text,
                    );
                    let gallea_sottotitolo = galley_semplice(
                        ui,
                        self.tr.list_subtitle(
                            cartelle,
                            &crate::texts::Catalog::formato_dimensione(totale),
                        ),
                        egui::FontId::new(12.0, egui::FontFamily::Proportional),
                        self.token.muted,
                    );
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
                // The table (R5, census 2.1.2): the shared flex law
                // of the columns, uniform 40-tall rows.
                let tabella = Tabella::nuova(
                    "2.1.2",
                    egui::pos2(origine.x, origine.y + 71.0),
                    largo_interno,
                    &[
                        Larghezza::Peso(5.0),
                        Larghezza::Peso(4.0),
                        Larghezza::Fissa(116.0),
                        Larghezza::Fissa(76.0),
                    ],
                    18.0,
                    34.0,
                    40.0,
                );
                self.testata_tabella(
                    ui,
                    &tabella,
                    &[
                        self.tr.column_document(),
                        self.tr.col_folder(),
                        self.tr.col_size(),
                        "",
                    ],
                    &[false, false, true, false],
                    None,
                    true,
                );
                // The degenerate Remove text node of the census.
                crate::finestra::registro::registra(
                    &format!("{}.4", tabella.id_testata()),
                    egui::Rect::from_min_size(
                        egui::pos2(origine.x + tabella.x[3] + 18.0, origine.y + 71.0 + 16.0),
                        egui::vec2(1.0, 1.0),
                    ),
                );
                ui.allocate_exact_size(egui::vec2(largo_interno, 34.0), egui::Sense::hover());
                // The footer band (46) closes the visible list.
                crate::finestra::registro::registra(
                    "2.1.2",
                    tabella.rett_visibile(righe.len(), fondo_carta - 46.0),
                );
                self.righe_revisione(ui, &righe, &tabella, fondo_carta, &mut da_rimuovere);
                // The footer note (census 2.1.3): pinned at the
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
                    let gallea_nota = galley_semplice(
                        ui,
                        self.tr.drop_more().to_owned(),
                        egui::FontId::new(12.0, egui::FontFamily::Proportional),
                        self.token.muted,
                    );
                    pittore.testo_centrato_v(
                        rett_nota.left() + 18.0,
                        rett_nota,
                        gallea_nota,
                        self.token.muted,
                    );
                    crate::finestra::registro::registra("2.1.3", rett_nota);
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
                self.strumenti_revisione(ui, origine, largo_interno, &mut filtro_cambiato);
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

    /// The rows of the review list (census 2.1.2.2+): name, folder,
    /// size, the remove door - uniform 40-tall rows of the shared table.
    fn righe_revisione(
        &mut self,
        ui: &mut egui::Ui,
        righe: &[(usize, String, Option<String>, Option<u64>)],
        tabella: &Tabella,
        fondo_carta: f32,
        da_rimuovere: &mut Option<usize>,
    ) {
        egui::ScrollArea::vertical()
            .id_salt("revisione-documenti")
            .animated(false)
            .auto_shrink([false, false])
            .scroll_bar_visibility(
                eframe::egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden,
            )
            .max_height((fondo_carta - 46.0 - ui.cursor().top()).max(120.0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for (k, (indice, nome, cartella, dimensione)) in righe.iter().enumerate() {
                    let (riga, _) = ui.allocate_exact_size(
                        egui::vec2(tabella.largo, tabella.alta_riga),
                        egui::Sense::hover(),
                    );
                    let bordo = k > 0;
                    if bordo {
                        self.separatore_riga(ui, riga);
                    }
                    let id = tabella.id_riga(k);
                    let pad = tabella.pad;
                    // Name and folder: clipped to their cells.
                    let c_nome = tabella.cella(riga, 0, bordo);
                    let g_nome = galley_semplice(
                        ui,
                        nome.clone(),
                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                        self.token.text,
                    );
                    let r_nome = egui::Rect::from_min_size(
                        egui::pos2(c_nome.left() + pad, c_nome.center().y - 8.0),
                        egui::vec2(g_nome.size().x.min(c_nome.width() - 2.0 * pad), 16.0),
                    );
                    ui.painter()
                        .with_clip_rect(c_nome.shrink2(egui::vec2(pad, 0.0)))
                        .testo_centrato_v(c_nome.left() + pad, c_nome, g_nome, self.token.text);
                    let c_cartella = tabella.cella(riga, 1, bordo);
                    let g_cartella = galley_semplice(
                        ui,
                        cartella.clone().unwrap_or_default(),
                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                        self.token.muted,
                    );
                    let r_cartella = egui::Rect::from_min_size(
                        egui::pos2(c_cartella.left() + pad, c_cartella.center().y - 8.0),
                        egui::vec2(
                            g_cartella.size().x.min(c_cartella.width() - 2.0 * pad),
                            16.0,
                        ),
                    );
                    ui.painter()
                        .with_clip_rect(c_cartella.shrink2(egui::vec2(pad, 0.0)))
                        .testo_centrato_v(
                            c_cartella.left() + pad,
                            c_cartella,
                            g_cartella,
                            self.token.muted,
                        );
                    // Size: mono, right-aligned in its cell.
                    let c_misura = tabella.cella(riga, 2, bordo);
                    let testo_misura = dimensione
                        .map(crate::texts::Catalog::formato_dimensione)
                        .unwrap_or_else(|| "\u{2014}".to_owned());
                    let g_misura = galley_semplice(
                        ui,
                        testo_misura,
                        egui::FontId::new(12.0, egui::FontFamily::Monospace),
                        self.token.muted,
                    );
                    ui.painter().testo_centrato_v(
                        c_misura.right() - pad - g_misura.size().x,
                        c_misura,
                        g_misura,
                        self.token.muted,
                    );
                    // The remove door: 32x32 at +12 of its cell, the
                    // 14 px stroke x inside.
                    let c_via = tabella.cella(riga, 3, bordo);
                    let r_bottone = egui::Rect::from_min_size(
                        egui::pos2(c_via.left() + 12.0, c_via.center().y - 16.0),
                        egui::vec2(32.0, 32.0),
                    );
                    let r_icona =
                        egui::Rect::from_center_size(r_bottone.center(), egui::vec2(14.0, 14.0));
                    tratto::x(ui.painter(), r_icona, self.token.muted);
                    if ui
                        .interact(
                            r_bottone,
                            ui.id().with("rimuovi").with(k),
                            egui::Sense::click(),
                        )
                        .on_hover_text(self.tr.remove_tip())
                        .clicked()
                    {
                        *da_rimuovere = Some(*indice);
                    }
                    crate::finestra::registro::registra(&id, riga);
                    crate::finestra::registro::registra(&format!("{id}.1"), r_nome);
                    crate::finestra::registro::registra(&format!("{id}.2"), r_cartella);
                    crate::finestra::registro::registra(&format!("{id}.3"), c_misura);
                    crate::finestra::registro::registra(&format!("{id}.4"), r_bottone);
                    crate::finestra::registro::registra(&format!("{id}.4.1"), r_icona);
                }
            });
    }

    /// The header tools of the review card (Filter, Add more, Clear all), right-anchored (B1 law).
    fn strumenti_revisione(
        &mut self,
        ui: &mut egui::Ui,
        origine: egui::Pos2,
        largo_interno: f32,
        filtro_cambiato: &mut bool,
    ) {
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
            let gallea_clear = galley_semplice(
                ui,
                self.tr.clear_all().to_owned(),
                egui::FontId::new(13.0, egui::FontFamily::Proportional),
                self.token.text,
            );
            pittore.testo_centrato_v(
                rett_clear.left() + 34.0,
                rett_clear,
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
            let gallea_add = galley_semplice(
                ui,
                self.tr.add_more().to_owned(),
                egui::FontId::new(13.0, egui::FontFamily::Proportional),
                self.token.text,
            );
            pittore.testo_centrato_v(
                rett_piu.right() + 6.0,
                rett_add,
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
                *filtro_cambiato = true;
            }
        }
    }
}

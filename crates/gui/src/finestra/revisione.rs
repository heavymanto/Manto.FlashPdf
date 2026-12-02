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
}

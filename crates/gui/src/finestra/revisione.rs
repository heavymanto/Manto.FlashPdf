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

/// The census-default column spec of the 1b table (B6): the resize
/// law (`applica_bordo_colonna`) pins and overrides speak through
/// `colonne_1b` on top of these.
const SPEC_1B: [Larghezza; 5] = [
    Larghezza::Fissa(60.0),
    Larghezza::Peso(5.0),
    Larghezza::Peso(4.0),
    Larghezza::Fissa(116.0),
    Larghezza::Fissa(76.0),
];

impl Finestra {
    pub(super) fn revisione(&mut self, ui: &mut egui::Ui) {
        let righe: Vec<(usize, String, Option<String>, Option<u64>)> = self
            .session
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, riga)| self.riga_visibile(riga))
            .map(|(i, riga)| (i, riga.name.clone(), self.session.row_folder(i), riga.size))
            .collect();
        // The header counts speak the WHOLE plan, not the filtered
        // view (voce 16: the card title said «95 documents» while the
        // Convert door said «Convert 195 documents» - the status
        // filter was hiding a hundred queued rows and the two numbers
        // measured different things without saying so). The filtered
        // count lives where the filter lives: the status chips.
        let totale: u64 = self
            .session
            .rows()
            .iter()
            .filter_map(|riga| riga.size)
            .sum();
        let cartelle = self.session.folders_count();
        let tutti = self.session.rows().len();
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
                        self.tr.bottom_documents(tutti),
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
                // of the columns, uniform 40-tall rows. The spec
                // (B6): the census defaults with the resized columns
                // speaking their stored width.
                let spec_1b: Vec<Larghezza> = SPEC_1B
                    .iter()
                    .enumerate()
                    .map(|(c, predefinita)| {
                        self.colonne_1b[c].map_or(*predefinita, Larghezza::Fissa)
                    })
                    .collect();
                let tabella = Tabella::nuova(
                    "2.1.2",
                    egui::pos2(origine.x, origine.y + 71.0),
                    largo_interno,
                    &spec_1b,
                    18.0,
                    34.0,
                    40.0,
                );
                // The Document header answers the sorting cycle
                // (Sprint B); the chevron paints only under a
                // sorting, so the census lanes never see it. The id
                // map speaks CLAUDE's law: the position column rides
                // the head but carries the LAST id (5).
                let esito_testa = self.testata_tabella(
                    ui,
                    &tabella,
                    &[
                        "#",
                        self.tr.column_document(),
                        self.tr.col_folder(),
                        self.tr.col_size(),
                        "",
                    ],
                    &[true, false, false, true, false],
                    &[5, 1, 2, 3, 4],
                    1,
                    None,
                    true,
                    // The rest notch stays on the descriptive columns
                    // (CLAUDE's «voce 16» census); every edge drags.
                    &[1, 2],
                );
                if esito_testa.ordinamento {
                    self.clic_intestazione_documento();
                }
                // The resize edge (B6): the shared law - nothing left
                // of the edge moves, the absorber pays, the last
                // column never moves.
                if let Some((colonna, delta)) = esito_testa.bordo {
                    super::tabella::applica_bordo_colonna(
                        &mut self.colonne_1b,
                        &SPEC_1B,
                        &tabella,
                        colonna,
                        delta,
                    );
                }
                // The degenerate Remove text node of the census.
                crate::finestra::registro::registra(
                    &format!("{}.4", tabella.id_testata()),
                    egui::Rect::from_min_size(
                        egui::pos2(origine.x + tabella.x[4] + 18.0, origine.y + 71.0 + 16.0),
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
        // The ONE grid (finestra::griglia): geometry, drag,
        // separators, registration and scrollbar are its; the 1b
        // cells paint through the callback.
        self.griglia(
            ui,
            "revisione-documenti",
            tabella,
            righe,
            fondo_carta,
            46.0,
            |elemento| elemento.0,
            |_this, _ui, _elemento, _riga| {},
            |this, ui, k, riga, bordo, elemento| {
                let (indice, nome, cartella, dimensione) = elemento;
                let pad = tabella.pad;
                // The position number (CLAUDE's census of the 4 dic):
                // mono 12 in faint, right-aligned - the text's right
                // edge sits 10 inside the column.
                let c_pos = tabella.cella(riga, 0, bordo);
                let g_pos = galley_semplice(
                    ui,
                    format!("{}", indice + 1),
                    egui::FontId::new(12.0, egui::FontFamily::Monospace),
                    this.token.faint,
                );
                ui.painter().testo_in_cella(
                    c_pos.right() - 10.0 - g_pos.size().x,
                    c_pos,
                    g_pos,
                    this.token.faint,
                );
                // The census row id of the position column (CLAUDE's
                // law: the last id, .5 in the 1b).
                crate::finestra::registro::registra(&format!("{}.5", tabella.id_riga(k)), c_pos);
                // Name and folder: clipped to their cells.
                let c_nome = tabella.cella(riga, 1, bordo);
                let g_nome = galley_semplice(
                    ui,
                    nome.clone(),
                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                    this.token.text,
                );
                let r_nome = egui::Rect::from_min_size(
                    egui::pos2(c_nome.left() + pad, c_nome.center().y - 8.0),
                    egui::vec2(g_nome.size().x.min(c_nome.width() - 2.0 * pad), 16.0),
                );
                ui.painter()
                    .with_clip_rect(c_nome.shrink2(egui::vec2(pad, 0.0)))
                    .testo_centrato_v(c_nome.left() + pad, c_nome, g_nome.clone(), this.token.text);
                // The tooltip of the truncated name (B6, the user:
                // «compaia un tooltip se la descrizione e' troppo
                // corta»): the hover on the cell speaks the full text.
                if g_nome.size().x >= c_nome.width() - 2.0 * pad - 0.5 {
                    ui.interact(
                        r_nome,
                        ui.id().with("tip-nome").with(k),
                        egui::Sense::hover(),
                    )
                    .on_hover_text(nome.clone());
                }
                let c_cartella = tabella.cella(riga, 2, bordo);
                let g_cartella = galley_semplice(
                    ui,
                    cartella.clone().unwrap_or_default(),
                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                    this.token.muted,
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
                        g_cartella.clone(),
                        this.token.muted,
                    );
                // The tooltip of the truncated folder (B6): the hover
                // speaks the full path.
                if g_cartella.size().x >= c_cartella.width() - 2.0 * pad - 0.5 {
                    ui.interact(
                        r_cartella,
                        ui.id().with("tip-cartella").with(k),
                        egui::Sense::hover(),
                    )
                    .on_hover_text(cartella.clone().unwrap_or_default());
                }
                // Size: mono, right-aligned in its cell.
                let c_misura = tabella.cella(riga, 3, bordo);
                let testo_misura = dimensione
                    .map(crate::texts::Catalog::formato_dimensione)
                    .unwrap_or_else(|| "\u{2014}".to_owned());
                let g_misura = galley_semplice(
                    ui,
                    testo_misura,
                    egui::FontId::new(12.0, egui::FontFamily::Monospace),
                    this.token.muted,
                );
                ui.painter().testo_in_cella(
                    c_misura.right() - pad - g_misura.size().x,
                    c_misura,
                    g_misura,
                    this.token.muted,
                );
                // The remove door: 32x32 at +12 of its cell, the
                // 14 px stroke x inside.
                let c_via = tabella.cella(riga, 4, bordo);
                let r_bottone = egui::Rect::from_min_size(
                    egui::pos2(c_via.left() + 12.0, c_via.center().y - 16.0),
                    egui::vec2(32.0, 32.0),
                );
                let r_icona =
                    egui::Rect::from_center_size(r_bottone.center(), egui::vec2(14.0, 14.0));
                tratto::x(ui.painter(), r_icona, this.token.muted);
                if ui
                    .interact(
                        r_bottone,
                        ui.id().with("rimuovi").with(k),
                        egui::Sense::click(),
                    )
                    .on_hover_text(this.tr.remove_tip())
                    .clicked()
                {
                    *da_rimuovere = Some(*indice);
                }
                let id = tabella.id_riga(k);
                crate::finestra::registro::registra(&format!("{id}.1"), r_nome);
                crate::finestra::registro::registra(&format!("{id}.2"), r_cartella);
                crate::finestra::registro::registra(&format!("{id}.3"), c_misura);
                crate::finestra::registro::registra(&format!("{id}.4"), r_bottone);
                crate::finestra::registro::registra(&format!("{id}.4.1"), r_icona);
            },
        );
    }

    /// The header tools of the review card (Filter, Add more, Clear all), right-anchored (B1 law).
    fn strumenti_revisione(
        &mut self,
        ui: &mut egui::Ui,
        origine: egui::Pos2,
        largo_interno: f32,
        filtro_cambiato: &mut bool,
    ) {
        // The header tools ride RIGHT-ANCHORED (R6: `Porta` -
        // 36 tall, radius 8, pad 13, the 15 px icon at a gap of 6,
        // the 13 px label; 18 from the card's inner edge, 10 between).
        let porta_strumento = |id, testo, icona: super::componenti::Tratto| Porta {
            sinistra: Some(icona),
            lato_icona: 15.0,
            pad: 13.0,
            altezza: 36.0,
            raggio: 8.0,
            corpo: 13.0,
            bordo: Some(self.token.border),
            ..Porta::barra(id, testo, self.token.card, self.token.text)
        };
        let mut riga = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(egui::Rect::from_min_max(
                    egui::pos2(origine.x, origine.y + 17.0),
                    egui::pos2(origine.x + largo_interno - 18.0, origine.y + 53.0),
                ))
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
        );
        riga.spacing_mut().item_spacing.x = 10.0;
        let clear = self.porta(
            &mut riga,
            porta_strumento("2.1.1.4", self.tr.clear_all(), tratto::cestino),
        );
        let add = self.porta(
            &mut riga,
            porta_strumento("2.1.1.3", self.tr.add_more(), tratto::piu),
        );
        if clear.clicked() {
            // §8.3: the door asks while unconverted documents would
            // leave.
            self.svuota_lista();
        }
        if add.clicked() {
            self.aggiungi_file();
        }
        // The filter (census 2.1.1.2): the 220x36 field with
        // the lens inside and the TextEdit riding the rest
        // (moved left by the Clear all door, 01/12/2026).
        {
            let box_filtro = egui::Rect::from_min_size(
                egui::pos2(add.rect.left() - 10.0 - 220.0, origine.y + 17.0),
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

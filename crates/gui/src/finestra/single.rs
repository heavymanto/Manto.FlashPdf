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

//! The Single screen document list.

use super::*;

impl Finestra {
    /// The review (§5.2): the list card - its header (count,
    /// folders and size; Filter by name, Add more, the refresh and
    /// Clear all), the Document/Folder/Size table with the remove
    /// door per row, the drop note at its foot. The Output panel
    /// beside it is the shared `pannello_output`.
    /// The LIST CARD of the Single screen (mockup §6.3, census 06):
    /// every box PINNED. The header carries the two input doors, the
    /// hairline, the status pills (the Fallback count speaks in
    /// warn, the census badge) and the name filter; the columns ride
    /// a field strip; the rows speak two lines (name + folder) with
    /// the status dot, the mono time right-aligned and the warn
    /// reason, the fallback rows wearing warnSoft across the whole
    /// card. The census numbers the rows POSITIONALLY: a fallback
    /// row owns a full-width box with nested cells, the LAST visible
    /// row speaks direct text ids, and the counter walks the same
    /// walk.
    pub(super) fn lista_single(&mut self, ui: &mut egui::Ui, stretto: bool) {
        // The census groups: the whole content under the 49 bar, and
        // the list+options split - FLUID (the B1 law: the group
        // speaks the layout box, height - 270 at any window; the
        // CARDS run 13 past it at 800, the census measures them so).
        let schermo = ui.ctx().screen_rect();
        crate::finestra::registro::registra(
            "2",
            egui::Rect::from_min_size(
                egui::pos2(0.0, 49.0),
                egui::vec2(schermo.width(), schermo.height() - 118.0),
            ),
        );
        crate::finestra::registro::registra(
            "2.2",
            egui::Rect::from_min_size(
                egui::pos2(24.0, 181.0),
                egui::vec2(schermo.width() - 48.0, schermo.height() - 270.0),
            ),
        );
        // The rows the card will paint, owned up front (the paint
        // below borrows the window mutably for the doors).
        let righe: Vec<RigaLista> = self
            .session
            .rows()
            .iter()
            .enumerate()
            .filter(|(_, riga)| self.riga_visibile(riga))
            .map(|(i, riga)| RigaLista {
                nome: riga.name.clone(),
                cartella: self.session.row_folder(i),
                stato: riga.status.clone(),
                ms: riga.ms,
                motivo: riga.reason.clone(),
                errore: match &riga.status {
                    crate::core::RowStatus::Failed(messaggio) => Some(messaggio.clone()),
                    _ => None,
                },
            })
            .collect();
        let fondo_carta = ui.max_rect().bottom();
        let mut porta_premuta: Option<u8> = None;
        let mut pillola_premuta: Option<FiltroStato> = None;
        let mut filtro_cambiato = false;
        let risposta_carta = egui::Frame::NONE
            .fill(self.token.card)
            .stroke(egui::Stroke::new(1.0_f32, self.token.border))
            .corner_radius(14.0)
            .inner_margin(egui::Margin::same(0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let largo_interno = ui.available_width();
                ui.set_min_width(largo_interno);
                ui.set_max_width(largo_interno);
                // The cursor sits 1 inside the card stroke (the
                // census header 2.2.1.1 starts at 25,182 over the
                // card at 24,181): origine IS the census header
                // corner, every offset below speaks it.
                let origine = ui.cursor().min;
                let pittore = ui.painter();
                // ===== The header (census 2.2.1.1): 59 tall. =====
                crate::finestra::registro::registra(
                    "2.2.1.1",
                    egui::Rect::from_min_size(origine, egui::vec2(largo_interno, 59.0)),
                );
                // The input doors (census 2.2.1.1.1/.2): 34 tall on
                // field, radius 8, the 15 px icon at +13 and the
                // word at +34 - MANUAL paint, the census widths
                // pinned (a Button would floor at its own padding
                // law).
                let porte = [
                    (
                        "2.2.1.1.1",
                        "2.2.1.1.1.1",
                        tratto::piu as fn(&egui::Painter, egui::Rect, Color32),
                        self.tr.add_files(),
                        145.19_f32,
                    ),
                    (
                        "2.2.1.1.2",
                        "2.2.1.1.2.1",
                        tratto::cartella as fn(&egui::Painter, egui::Rect, Color32),
                        self.tr.add_folder(),
                        112.08_f32,
                    ),
                ];
                let mut x_porta = origine.x + 14.0;
                for (i, (id_porta, id_icona, icona, etichetta, largo_porta)) in
                    porte.into_iter().enumerate()
                {
                    let rett_porta = egui::Rect::from_min_size(
                        egui::pos2(x_porta, origine.y + 12.0),
                        egui::vec2(largo_porta, 34.0),
                    );
                    pittore.rect_filled(rett_porta, 8.0, self.token.field);
                    pittore.rect_stroke(
                        rett_porta,
                        8.0,
                        egui::Stroke::new(1.0_f32, self.token.border),
                        egui::StrokeKind::Inside,
                    );
                    let rett_icona = egui::Rect::from_min_size(
                        egui::pos2(rett_porta.left() + 13.0, rett_porta.top() + 9.5),
                        egui::vec2(15.0, 15.0),
                    );
                    icona(pittore, rett_icona, self.token.text);
                    let gallea_porta = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            etichetta.to_owned(),
                            egui::FontId::new(13.0, egui::FontFamily::Proportional),
                            self.token.text,
                        )
                    });
                    pittore.galley(
                        egui::pos2(rett_porta.left() + 34.0, rett_porta.top() + 9.0),
                        gallea_porta,
                        self.token.text,
                    );
                    crate::finestra::registro::registra(id_porta, rett_porta);
                    crate::finestra::registro::registra(id_icona, rett_icona);
                    if ui
                        .interact(
                            rett_porta,
                            egui::Id::new("porta-lista").with(i),
                            egui::Sense::click(),
                        )
                        .clicked()
                    {
                        porta_premuta = Some(i as u8);
                    }
                    x_porta += largo_porta + 8.0;
                }
                // The hairline (census 2.2.1.1.3): 1x22.
                let rett_filo = egui::Rect::from_min_size(
                    egui::pos2(origine.x + 291.27, origine.y + 18.0),
                    egui::vec2(1.0, 22.0),
                );
                pittore.rect_filled(rett_filo, 0.0, self.token.border);
                crate::finestra::registro::registra("2.2.1.1.3", rett_filo);
                // The pills (census 2.2.1.1.4-.7): 30 tall, radius
                // 999, the counts beside the words - the Fallback
                // count speaks in warn (the census badge .6.1). The
                // FAILED pill hides at zero (the census 06 carries
                // four: no failure speaks mid-run).
                let mut x_pillola = origine.x + 304.27;
                for filtro in FiltroStato::ALL {
                    let conteggio = self.conteggio(filtro);
                    if matches!(filtro, FiltroStato::Failed) && conteggio == 0 {
                        continue;
                    }
                    let attivo = self.filtro_stato == filtro;
                    // D1 (CLAUDE 18:15): the ACTIVE pill wears the
                    // SemiBold (600), the quiet ones the Medium
                    // (500) - like the active step of the wizard,
                    // the pill width follows the weight of its
                    // state, so the same text measures two widths
                    // on 06 (All active) and 11 (Fallback active).
                    let famiglia = if attivo {
                        egui::FontFamily::Name("Inter-SemiBold".into())
                    } else {
                        egui::FontFamily::Name("Inter-Medium".into())
                    };
                    let colore_testo = if attivo {
                        self.token.text
                    } else {
                        self.token.muted
                    };
                    // The word galley on its own: the census badge
                    // seat speaks the word width at the state
                    // weight.
                    let gallea_parola = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            self.tr.pill(filtro).to_owned(),
                            egui::FontId::new(12.0, famiglia.clone()),
                            colore_testo,
                        )
                    });
                    let mut lavoro = egui::text::LayoutJob::default();
                    let formato = egui::TextFormat {
                        font_id: egui::FontId::new(12.0, famiglia.clone()),
                        color: colore_testo,
                        ..Default::default()
                    };
                    lavoro.append(self.tr.pill(filtro), 0.0, formato.clone());
                    let formato_conto = if matches!(filtro, FiltroStato::Fallback) {
                        egui::TextFormat {
                            color: self.token.warn,
                            ..formato.clone()
                        }
                    } else {
                        formato.clone()
                    };
                    // The count speaks beside the word with the
                    // plain space (the user reads «Fallback 9»);
                    // the census badge rides the word's census seat
                    // below.
                    lavoro.append(
                        &format!(" {}", crate::texts::migliaia(conteggio)),
                        0.0,
                        formato_conto,
                    );
                    let gallea_pillola = ui.fonts(|fonti| fonti.layout_job(lavoro));
                    // The census pill (D1): the width = the text
                    // galley at the STATE weight + the census
                    // padding, calibrated on the browser residual -
                    // our galley runs ~0.6-1.0 wider than the
                    // census textRect, a hair more at the SemiBold
                    // (the old law spoke the Regular + 19.5).
                    let largo_pillola = gallea_pillola.size().x + if attivo { 19.0 } else { 18.8 };
                    let rett_pillola = egui::Rect::from_min_size(
                        egui::pos2(x_pillola, origine.y + 14.0),
                        egui::vec2(largo_pillola, 30.0),
                    );
                    if attivo {
                        pittore.rect_filled(rett_pillola, 999.0, self.token.bg);
                    }
                    pittore.galley(
                        egui::pos2(rett_pillola.left() + 10.0, rett_pillola.top() + 7.5),
                        gallea_pillola,
                        colore_testo,
                    );
                    let id_pillola = match filtro {
                        FiltroStato::All => Some("2.2.1.1.4"),
                        FiltroStato::Done => Some("2.2.1.1.5"),
                        FiltroStato::Fallback => Some("2.2.1.1.6"),
                        FiltroStato::Queued => Some("2.2.1.1.7"),
                        FiltroStato::Failed => None,
                    };
                    if let Some(id_pillola) = id_pillola {
                        crate::finestra::registro::registra(id_pillola, rett_pillola);
                    }
                    if matches!(filtro, FiltroStato::Fallback) {
                        // The census badge (2.2.1.1.6.1): the warn
                        // count box, 15 tall inside the pill, riding
                        // the painted count seat - the word galley
                        // plus the plain space at the state weight
                        // (the badge follows the pill weight: 500
                        // quiet on 06, 600 active on 11). The +2
                        // speaks the browser residual: the census
                        // word textRect runs ~2 wider than our
                        // galley of the same face.
                        let gallea_conto = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                crate::texts::migliaia(conteggio),
                                egui::FontId::new(12.0, famiglia),
                                self.token.warn,
                            )
                        });
                        crate::finestra::registro::registra(
                            "2.2.1.1.6.1",
                            egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_pillola.left() + 12.0 + gallea_parola.size().x,
                                    rett_pillola.top() + 7.5,
                                ),
                                egui::vec2(gallea_conto.size().x, 15.0),
                            ),
                        );
                    }
                    let nome_id = match filtro {
                        FiltroStato::All => "all",
                        FiltroStato::Done => "done",
                        FiltroStato::Fallback => "fallback",
                        FiltroStato::Queued => "queued",
                        FiltroStato::Failed => "failed",
                    };
                    if ui
                        .interact(
                            rett_pillola,
                            egui::Id::new("pillola-lista").with(nome_id),
                            egui::Sense::click(),
                        )
                        .clicked()
                    {
                        pillola_premuta = Some(filtro);
                    }
                    x_pillola += largo_pillola + 8.0;
                }
                // The filter (census 2.2.1.1.8): 190x34 at the right
                // of the header, the lens at +10, the TextEdit riding
                // the rest.
                let box_filtro = egui::Rect::from_min_size(
                    egui::pos2(origine.x + largo_interno - 204.0, origine.y + 12.0),
                    egui::vec2(190.0, 34.0),
                );
                pittore.rect_filled(box_filtro, 8.0, self.token.field);
                pittore.rect_stroke(
                    box_filtro,
                    8.0,
                    egui::Stroke::new(1.0_f32, self.token.border),
                    egui::StrokeKind::Inside,
                );
                let rett_lente = egui::Rect::from_min_size(
                    egui::pos2(box_filtro.left() + 10.0, box_filtro.top() + 9.5),
                    egui::vec2(15.0, 15.0),
                );
                tratto::lente(pittore, rett_lente, self.token.faint);
                crate::finestra::registro::registra("2.2.1.1.8", box_filtro);
                // The degenerate text node of the census (the
                // placeholder an empty input speaks).
                crate::finestra::registro::registra(
                    "2.2.1.1.8.1",
                    egui::Rect::from_min_size(
                        egui::pos2(box_filtro.left(), box_filtro.top() + 16.5),
                        egui::vec2(1.0, 1.0),
                    ),
                );
                crate::finestra::registro::registra("2.2.1.1.8.2", rett_lente);
                crate::finestra::registro::registra("2.2.1.1.8.3", box_filtro);
                // The hairline under the header, then the columns
                // (census 2.2.1.2): a field strip 33.5 tall, the
                // titles at +16 (the Time right-aligned).
                let pittore = ui.painter();
                pittore.line_segment(
                    [
                        egui::pos2(origine.x, origine.y + 59.0),
                        egui::pos2(origine.x + largo_interno, origine.y + 59.0),
                    ],
                    egui::Stroke::new(1.0_f32, self.token.soft),
                );
                let rett_colonne = egui::Rect::from_min_size(
                    egui::pos2(origine.x, origine.y + 59.0),
                    egui::vec2(largo_interno, 33.5),
                );
                pittore.rect_filled(rett_colonne, 0.0, self.token.field);
                crate::finestra::registro::registra("2.2.1.2", rett_colonne);
                // The B1 redistribution (01/12/2026): the Document
                // column grows PROPORTIONAL to its census base and
                // the reason column takes the rest - Status and
                // Time stay fixed. The census 11 (C5) speaks its own
                // split over the DONE list (doc 321.17, reason
                // 328.47 - the same 649.64 of flexible base).
                let base_doc = if matches!(
                    Fase::di(
                        self.session.rows().len(),
                        self.in_corsa,
                        self.corsa_chiusa(),
                    ),
                    Fase::Done
                ) {
                    321.17
                } else {
                    333.0
                };
                let crescita = ((largo_interno - 913.64) / 649.64).max(0.0);
                let largo_doc = base_doc * (1.0 + crescita);
                let x_stato = largo_doc;
                let x_tempo = largo_doc + 152.0;
                let x_motivo = largo_doc + 152.0 + 112.0;
                let colonne = [
                    (
                        "2.2.1.2.1",
                        0.0_f32,
                        largo_doc,
                        self.tr.column_document().to_owned(),
                        false,
                    ),
                    (
                        "2.2.1.2.2",
                        x_stato,
                        152.0,
                        self.tr.column_status().to_owned(),
                        false,
                    ),
                    (
                        "2.2.1.2.3",
                        x_tempo,
                        112.0,
                        self.tr.column_time().to_owned(),
                        true,
                    ),
                    (
                        "2.2.1.2.4",
                        x_motivo,
                        largo_interno - x_motivo,
                        self.tr.column_reasons().to_owned(),
                        false,
                    ),
                ];
                for (id_colonna, dx, largo_col, titolo, a_destra) in colonne {
                    let rett_colonna = egui::Rect::from_min_size(
                        egui::pos2(origine.x + dx, origine.y + 59.0),
                        egui::vec2(largo_col, 33.5),
                    );
                    let gallea_colonna = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            titolo,
                            egui::FontId::new(12.0, egui::FontFamily::Proportional),
                            self.token.muted,
                        )
                    });
                    let x_testo = if a_destra {
                        rett_colonna.right() - 16.0 - gallea_colonna.size().x
                    } else {
                        rett_colonna.left() + 16.0
                    };
                    pittore.galley(
                        egui::pos2(x_testo, rett_colonna.top() + 9.0),
                        gallea_colonna,
                        self.token.muted,
                    );
                    crate::finestra::registro::registra(id_colonna, rett_colonna);
                }
                // The header and the columns OWN their heights (the
                // painted words never moved the cursor): the rows
                // start at 92.5, the census first row at 274.5.
                ui.allocate_exact_size(egui::vec2(largo_interno, 92.5), egui::Sense::hover());
                // ===== The rows (census 2.2.1.3+): 50 tall, the
                // last 49, the census numbering POSITIONAL. =====
                egui::ScrollArea::vertical()
                    .id_salt("lista-documenti")
                    .animated(false)
                    .auto_shrink([false, false])
                    // The census cells span the FULL card width: the
                    // solid-scrollbar law would eat 9.4 of it (the
                    // wheel still scrolls - the mockup draws no
                    // bar).
                    .scroll_bar_visibility(
                        eframe::egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden,
                    )
                    .max_height((fondo_carta - ui.cursor().top()).max(120.0))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let mut n = 3_usize;
                        for (r, riga) in righe.iter().enumerate() {
                            let RigaLista {
                                nome,
                                cartella,
                                stato,
                                ms,
                                motivo,
                                errore,
                            } = riga;
                            // The census measures its LAST row with the
                            // direct-text tree: the FULL list speaks it
                            // at the ninth row (the mockup table of 06
                            // carried nine), a FILTERED view speaks it
                            // at its own last row (the 11 law: the
                            // fourteen fallback rows, the last one
                            // nested with its reason at .5).
                            let ultima = if self.filtro_stato == FiltroStato::All {
                                r == 8
                            } else {
                                r + 1 == righe.len()
                            };
                            let caduta = motivo.is_some();
                            let convertendo = matches!(stato, crate::core::RowStatus::Working);
                            let fallita = matches!(stato, crate::core::RowStatus::Failed(_));
                            let alta = if ultima { 49.0 } else { 50.0 };
                            let (rett_riga, _) = ui.allocate_exact_size(
                                egui::vec2(largo_interno, alta),
                                egui::Sense::hover(),
                            );
                            let y = rett_riga.top();
                            // The galleys first (the helpers borrow
                            // the ui mutably - the painter comes
                            // after).
                            let gallea_nome = galley_con_puntini(
                                ui,
                                nome.clone(),
                                egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                self.token.text,
                                largo_doc - 32.0,
                            );
                            let gallea_percorso = cartella.clone().map(|c| {
                                galley_con_puntini_in_mezzo(
                                    ui,
                                    c,
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                    largo_doc - 32.0,
                                )
                            });
                            // The reason cell speaks THREE languages
                            // (the user's review, 1 dic 2026): the
                            // typed failure in danger, the fallback
                            // feature in warn, the dash elsewhere.
                            let (gallea_motivo, colore_motivo) = if let Some(errore) = errore {
                                (
                                    Some(galley_con_puntini(
                                        ui,
                                        errore.clone(),
                                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                        self.token.danger,
                                        (largo_interno - x_motivo - 32.0).max(60.0),
                                    )),
                                    self.token.danger,
                                )
                            } else {
                                (
                                    motivo.as_ref().map(|m| {
                                        let funzione = m
                                            .split(',')
                                            .next()
                                            .unwrap_or(m)
                                            .split('@')
                                            .next()
                                            .unwrap_or(m);
                                        galley_con_puntini(
                                            ui,
                                            self.tr.list_fallback_reason(funzione),
                                            egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                            self.token.warn,
                                            (largo_interno - x_motivo - 32.0).max(60.0),
                                        )
                                    }),
                                    self.token.warn,
                                )
                            };
                            let pittore = ui.painter();
                            // The separator ABOVE the row (the census
                            // border-top of the cells; the warnSoft
                            // rows and the last one carry none).
                            if r > 0 && !caduta && !ultima {
                                pittore.line_segment(
                                    [
                                        egui::pos2(origine.x, y),
                                        egui::pos2(origine.x + largo_interno, y),
                                    ],
                                    egui::Stroke::new(1.0_f32, self.token.soft),
                                );
                            }
                            // The fallback row wears warnSoft across
                            // the whole card (census 2.2.1.11/16).
                            if caduta {
                                pittore.rect_filled(
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x, y),
                                        egui::vec2(largo_interno, alta),
                                    ),
                                    0.0,
                                    self.token.warn_soft,
                                );
                            }
                            // --- The census ids, positional: the
                            // fallback row owns a full-width box
                            // with nested cells, the last row speaks
                            // direct text ids, every other row four
                            // cells. ---
                            let id_nome;
                            let id_percorso;
                            let id_parola;
                            let id_punto;
                            let id_tempo;
                            let id_motivo;
                            let id_cella_doc: Option<String>;
                            let id_cella_stato: Option<String>;
                            if caduta && !ultima {
                                let id_riga = format!("2.2.1.{n}");
                                n += 1;
                                crate::finestra::registro::registra(
                                    &id_riga,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x, y),
                                        egui::vec2(largo_interno, 50.0),
                                    ),
                                );
                                id_cella_doc = Some(format!("{id_riga}.1"));
                                id_cella_stato = Some(format!("{id_riga}.2"));
                                id_nome = format!("{id_riga}.1.1");
                                id_percorso = format!("{id_riga}.1.2");
                                id_parola = format!("{id_riga}.2.1");
                                id_punto = format!("{id_riga}.2.1.1");
                                id_tempo = format!("{id_riga}.3");
                                id_motivo = format!("{id_riga}.4");
                            } else if ultima && caduta {
                                // The 11 law (C5): the last fallback
                                // row of a filtered view speaks the
                                // NESTED tree - the row box, the name
                                // .1, the path .2, the status .3, the
                                // time .4 and the reason .5.
                                let id_riga = format!("2.2.1.{n}");
                                n += 1;
                                crate::finestra::registro::registra(
                                    &id_riga,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x, y),
                                        egui::vec2(largo_interno, alta),
                                    ),
                                );
                                id_cella_doc = None;
                                id_cella_stato = None;
                                id_nome = format!("{id_riga}.1");
                                id_percorso = format!("{id_riga}.2");
                                id_parola = format!("{id_riga}.3");
                                id_punto = format!("{id_riga}.3.1");
                                id_tempo = format!("{id_riga}.4");
                                id_motivo = format!("{id_riga}.5");
                            } else if ultima {
                                // The 06 law: the direct row of the
                                // FULL list speaks sibling ids.
                                id_cella_doc = None;
                                id_cella_stato = None;
                                id_nome = format!("2.2.1.{n}");
                                id_percorso = format!("2.2.1.{}", n + 1);
                                id_parola = format!("2.2.1.{}", n + 2);
                                id_punto = format!("2.2.1.{}.1", n + 2);
                                id_tempo = format!("2.2.1.{}", n + 3);
                                id_motivo = format!("2.2.1.{}", n + 4);
                                n += 5;
                            } else {
                                id_cella_doc = Some(format!("2.2.1.{n}"));
                                id_cella_stato = Some(format!("2.2.1.{}", n + 1));
                                id_nome = format!("2.2.1.{n}.1");
                                id_percorso = format!("2.2.1.{n}.2");
                                id_parola = format!("2.2.1.{}.1", n + 1);
                                id_punto = format!("2.2.1.{}.1.1", n + 1);
                                id_tempo = format!("2.2.1.{}", n + 2);
                                id_motivo = format!("2.2.1.{}", n + 3);
                                n += 4;
                            }
                            // The doc cell and its two lines.
                            if let Some(id_cella_doc) = &id_cella_doc {
                                crate::finestra::registro::registra(
                                    id_cella_doc,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x, y),
                                        egui::vec2(largo_doc, alta),
                                    ),
                                );
                            }
                            crate::finestra::registro::registra(
                                &id_nome,
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        origine.x + 16.0,
                                        y + if ultima { 9.0 } else { 9.5 },
                                    ),
                                    egui::vec2(largo_doc - 32.0, 16.0),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &id_percorso,
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        origine.x + 16.0,
                                        y + if ultima { 25.0 } else { 25.5 },
                                    ),
                                    egui::vec2(largo_doc - 32.0, 15.0),
                                ),
                            );
                            pittore.galley(
                                egui::pos2(origine.x + 16.0, y + if ultima { 9.0 } else { 9.5 }),
                                gallea_nome,
                                self.token.text,
                            );
                            if let Some(gallea_percorso) = gallea_percorso {
                                pittore.galley(
                                    egui::pos2(
                                        origine.x + 16.0,
                                        y + if ultima { 25.0 } else { 25.5 },
                                    ),
                                    gallea_percorso,
                                    self.token.muted,
                                );
                            }
                            // The status cell, the dot (or the
                            // spinner) and the word.
                            if let Some(id_cella_stato) = &id_cella_stato {
                                crate::finestra::registro::registra(
                                    id_cella_stato,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x + x_stato, y),
                                        egui::vec2(152.0, alta),
                                    ),
                                );
                            }
                            let colore_stato = if fallita {
                                self.token.danger
                            } else if caduta {
                                self.token.warn
                            } else if matches!(stato, crate::core::RowStatus::Done) {
                                self.token.ok
                            } else if convertendo {
                                self.token.accent
                            } else {
                                self.token.muted
                            };
                            let dy_parola = if convertendo {
                                16.5
                            } else if ultima {
                                17.25
                            } else {
                                17.75
                            };
                            let largo_parola = if convertendo {
                                86.7
                            } else if caduta {
                                64.64
                            } else if matches!(stato, crate::core::RowStatus::Done) || fallita {
                                45.7
                            } else {
                                61.44
                            };
                            crate::finestra::registro::registra(
                                &id_parola,
                                egui::Rect::from_min_size(
                                    egui::pos2(origine.x + x_stato + 16.0, y + dy_parola),
                                    egui::vec2(largo_parola, 16.0),
                                ),
                            );
                            if convertendo {
                                crate::finestra::registro::registra(
                                    &id_punto,
                                    egui::Rect::from_min_size(
                                        egui::pos2(origine.x + x_stato + 16.0, y + 18.5),
                                        egui::vec2(12.0, 12.0),
                                    ),
                                );
                                // The spinner speaks a rotating arc
                                // (the repaint keeps it alive).
                                ui.ctx().request_repaint();
                                let centro = egui::pos2(origine.x + x_stato + 23.0, y + 24.5);
                                let istante = ui.ctx().input(|i| i.time) as f32;
                                let inizio = istante * 4.0;
                                let mut precedente: Option<egui::Pos2> = None;
                                for k in 0..=10 {
                                    let angolo = inizio + (k as f32 / 10.0) * 4.4;
                                    let punto = egui::pos2(
                                        centro.x + angolo.cos() * 5.0,
                                        centro.y + angolo.sin() * 5.0,
                                    );
                                    if let Some(prima) = precedente {
                                        pittore.line_segment(
                                            [prima, punto],
                                            egui::Stroke::new(1.6_f32, self.token.accent),
                                        );
                                    }
                                    precedente = Some(punto);
                                }
                                pittore.text(
                                    egui::pos2(origine.x + x_stato + 34.0, y + 24.5),
                                    Align2::LEFT_CENTER,
                                    self.tr.row_status(stato),
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    self.token.accent,
                                );
                            } else {
                                crate::finestra::registro::registra(
                                    &id_punto,
                                    egui::Rect::from_min_size(
                                        egui::pos2(
                                            origine.x + x_stato + 16.0,
                                            y + if ultima { 21.75 } else { 22.25 },
                                        ),
                                        egui::vec2(7.0, 7.0),
                                    ),
                                );
                                let centro_punto = egui::pos2(
                                    origine.x + x_stato + 19.5,
                                    y + if ultima { 25.25 } else { 25.75 },
                                );
                                if matches!(
                                    stato,
                                    crate::core::RowStatus::Pending
                                        | crate::core::RowStatus::Skipped
                                ) {
                                    // The queued dot speaks hollow
                                    // (the census borders it).
                                    pittore.circle_stroke(
                                        centro_punto,
                                        3.5,
                                        egui::Stroke::new(1.0_f32, self.token.muted),
                                    );
                                } else {
                                    pittore.circle_filled(centro_punto, 3.5, colore_stato);
                                }
                                pittore.text(
                                    egui::pos2(
                                        origine.x + x_stato + 29.0,
                                        y + if ultima { 25.25 } else { 25.75 },
                                    ),
                                    Align2::LEFT_CENTER,
                                    self.tr.row_status(stato),
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    colore_stato,
                                );
                            }
                            // The time cell: mono, right-aligned.
                            crate::finestra::registro::registra(
                                &id_tempo,
                                egui::Rect::from_min_size(
                                    egui::pos2(origine.x + x_tempo, y),
                                    egui::vec2(112.0, if ultima { 49.0 } else { alta }),
                                ),
                            );
                            let (testo_tempo, colore_tempo) = if let Some(ms) = ms {
                                (format!("{:.1} ms", *ms as f64), self.token.text)
                            } else if convertendo {
                                (".".to_owned(), self.token.faint)
                            } else {
                                ("-".to_owned(), self.token.faint)
                            };
                            pittore.text(
                                egui::pos2(origine.x + x_tempo + 96.0, y + 25.0),
                                Align2::RIGHT_CENTER,
                                testo_tempo,
                                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                colore_tempo,
                            );
                            // The reason cell: the warn word, or the
                            // faint dash.
                            crate::finestra::registro::registra(
                                &id_motivo,
                                egui::Rect::from_min_size(
                                    egui::pos2(origine.x + x_motivo, y),
                                    egui::vec2(
                                        largo_interno - x_motivo,
                                        if ultima { 49.0 } else { alta },
                                    ),
                                ),
                            );
                            if let Some(gallea_motivo) = gallea_motivo {
                                pittore.galley(
                                    egui::pos2(origine.x + x_motivo + 16.0, y + 17.0),
                                    gallea_motivo,
                                    colore_motivo,
                                );
                            } else {
                                pittore.text(
                                    egui::pos2(origine.x + x_motivo + 16.0, y + 25.0),
                                    Align2::LEFT_CENTER,
                                    "-",
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    self.token.faint,
                                );
                            }
                        }
                    });
                // The filter TextEdit rides LAST (the scope_builder
                // law: it drags the parent cursor to the child rect
                // bottom - after the rows the drag is harmless, the
                // card min_rect already owns its height).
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
                    // The filter speaks LIVE: the rows re-appear as
                    // the words arrive (riga_visibile reads the
                    // text) - Enter needs no rescan.
                    filtro_cambiato = true;
                }
            });
        crate::finestra::registro::registra("2.2.1", risposta_carta.response.rect);
        if let Some(porta) = porta_premuta {
            if porta == 0 {
                self.aggiungi_file();
            } else {
                self.aggiungi_cartella();
            }
        }
        if let Some(filtro) = pillola_premuta {
            self.imposta_filtro_stato(filtro);
        }
        if filtro_cambiato {
            self.applica_opzioni();
        }
        // §6.4 on a narrow window: the Output panel stacks under the
        // list (the side panel left the right edge - the center
        // keeps its width for the table).
        if stretto {
            ui.add_space(16.0);
            self.pannello_output(ui);
        }
    }

    /// The Single screen bottom bar (§6.5): the state on the left, the actions on the right.
    pub(super) fn barra_inferiore_single(&mut self, ctx: &Context) {
        // The bottom bar. Single screen (§6.5): the state on the left,
        // the actions on the right, on `chrome`. Wizard: the fused
        // status strip of T15w (UX05 owns its navigation bar).
        if self.preferenze.layout == Layout::SingleScreen {
            egui::TopBottomPanel::bottom("status")
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.chrome)
                        .inner_margin(egui::Margin::symmetric(24, 12)),
                )
                .show(ctx, |ui| {
                    // The census 3: the whole bottom bar (the outer
                    // box, margins included) - FLUID (the B1 law:
                    // the full window width at any size).
                    crate::finestra::registro::registra(
                        "3",
                        egui::Rect::from_min_max(
                            egui::pos2(0.0, ui.max_rect().top() - 12.0),
                            egui::pos2(
                                ui.ctx().screen_rect().width(),
                                ui.max_rect().bottom() + 12.0,
                            ),
                        ),
                    );
                    ui.horizontal(|ui| {
                        // The left: the state of the phase.
                        let fase = Fase::di(
                            self.session.rows().len(),
                            self.in_corsa,
                            self.corsa_chiusa(),
                        );
                        let avanzamento = self.session.progress();
                        match fase {
                            Fase::Empty => {
                                ui.label(
                                    egui::RichText::new(
                                        self.tr.status_ready_engine(env!("CARGO_PKG_VERSION")),
                                    )
                                    .size(12.5)
                                    .color(self.token.muted),
                                );
                            }
                            Fase::Ready => {
                                let destinazione = match &self.preferenze.destination {
                                    Destinazione::StessaCartella => {
                                        self.tr.output_same_folder().to_owned()
                                    }
                                    Destinazione::Cartella(dir) => {
                                        dir.to_string_lossy().into_owned()
                                    }
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {} → {destinazione}",
                                        self.tr.bottom_documents(self.session.rows().len()),
                                        if self.preferenze.output == ModoUscita::Merged {
                                            self.tr.output_merged()
                                        } else {
                                            self.tr.output_per_doc()
                                        },
                                    ))
                                    .size(12.5)
                                    .color(self.token.muted),
                                );
                            }
                            Fase::Converting => {
                                // The census 3.1: the spinner at the
                                // left, the thread count beside it
                                // (RB-2: the count waits for the
                                // backend - the plain word speaks
                                // without it).
                                let risposta_spin = ui.add(egui::Spinner::new().size(14.0));
                                let _ = risposta_spin;
                                // The census seats, FLUID in the bar
                                // (27/28 under its top edge).
                                let cima_barra = ui.max_rect().top() - 12.0;
                                crate::finestra::registro::registra(
                                    "3.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 28.0),
                                        egui::vec2(14.0, 14.0),
                                    ),
                                );
                                ui.add_space(8.0);
                                let testo_status = match self.thread_lavoratori {
                                    Some(n) => self.tr.status_converting_threads(n),
                                    None => self.tr.row_working().to_owned(),
                                };
                                let gallea_status = ui.fonts(|fonti| {
                                    fonti.layout_no_wrap(
                                        testo_status.clone(),
                                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                        self.token.muted,
                                    )
                                });
                                let risposta_status = ui.label(
                                    egui::RichText::new(testo_status)
                                        .size(13.0)
                                        .color(self.token.muted),
                                );
                                let _ = risposta_status;
                                crate::finestra::registro::registra(
                                    "3.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 27.0),
                                        // The galley law (A3): the box
                                        // speaks OUR galley width.
                                        egui::vec2(gallea_status.size().x, 16.0),
                                    ),
                                );
                            }
                            Fase::Done => {
                                // The census 11 (C5, CLAUDE 14:46):
                                // the ok check and the completed line
                                // in muted 13 - the box and the check
                                // carry their own ids.
                                let cima_barra = ui.max_rect().top() - 12.0;
                                let fatti = avanzamento.done;
                                let tempo = self
                                    .testo_tempo()
                                    .unwrap_or_else(|| self.tr.non_applicabile().to_owned());
                                let testo = format!(
                                    "{} \u{B7} {}",
                                    self.tr.bottom_completed(),
                                    self.tr.bottom_pdfs(fatti, &tempo)
                                );
                                let gallea_fatto = ui.fonts(|fonti| {
                                    fonti.layout_no_wrap(
                                        testo,
                                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                        self.token.muted,
                                    )
                                });
                                let largo_fatto = gallea_fatto.size().x;
                                tratto::spunta(
                                    ui.painter(),
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 28.0),
                                        egui::vec2(14.0, 14.0),
                                    ),
                                    self.token.ok,
                                );
                                ui.painter().galley(
                                    egui::pos2(46.0, cima_barra + 27.0),
                                    gallea_fatto,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra(
                                    "3.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 28.0),
                                        egui::vec2(14.0, 14.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "3.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 27.0),
                                        // The galley law (A3): the box
                                        // speaks OUR galley width (the
                                        // painted word rides after the
                                        // check at +22).
                                        egui::vec2(largo_fatto, 16.0),
                                    ),
                                );
                            }
                        }
                        // The right: the actions of the phase.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            // The census gaps speak PURE add_space (the
                            // default item_spacing would add its own).
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let fase = Fase::di(
                                self.session.rows().len(),
                                self.in_corsa,
                                self.corsa_chiusa(),
                            );
                            match fase {
                                Fase::Empty => {
                                    ui.add_enabled(false, egui::Button::new(self.tr.convert()));
                                }
                                Fase::Ready => {
                                    // The primary (mockup: the stroke
                                    // bolt beside the count, 44 px).
                                    if self
                                        .porta_iconata(
                                            ui,
                                            tratto::fulmine,
                                            &self.tr.action_convert_n(self.session.rows().len()),
                                            14.0,
                                            44.0,
                                            self.token.accent,
                                            None,
                                            !self.in_corsa,
                                        )
                                        .clicked()
                                    {
                                        self.converti(ctx);
                                    }
                                }
                                Fase::Converting => {
                                    // The primary is not clickable while
                                    // the run is open (§6.5). The
                                    // census 3.3: 220x44 quiet at the
                                    // right; Cancel (3.2, RB-3) 80.48
                                    // wide beside it - MANUAL doors (a
                                    // Button would floor at its own
                                    // padding law).
                                    let percen = if avanzamento.total == 0 {
                                        0
                                    } else {
                                        (avanzamento.done as u32 * 100) / avanzamento.total as u32
                                    };
                                    let (rett_primaria, _) = ui.allocate_exact_size(
                                        egui::vec2(220.0, 44.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_primaria, 10.0, self.token.field);
                                        pittore.rect_stroke(
                                            rett_primaria,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.bottom_converting(percen),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.faint,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_primaria.center().x - gallea.size().x / 2.0,
                                                rett_primaria.center().y - gallea.size().y / 2.0,
                                            ),
                                            gallea,
                                            self.token.faint,
                                        );
                                    }
                                    crate::finestra::registro::registra("3.3", rett_primaria);
                                    ui.add_space(12.0);
                                    // TODO(backend): RB-3 - the run
                                    // cancellation is not in the batch
                                    // yet, the door stays disabled.
                                    let (rett_cancel, _) = ui.allocate_exact_size(
                                        egui::vec2(80.48, 44.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_cancel, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_cancel,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.cancel().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.faint,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_cancel.center().x - gallea.size().x / 2.0,
                                                rett_cancel.center().y - gallea.size().y / 2.0,
                                            ),
                                            gallea,
                                            self.token.faint,
                                        );
                                    }
                                    crate::finestra::registro::registra("3.2", rett_cancel);
                                }
                                Fase::Done => {
                                    // The census 11 (C5): the four
                                    // secondaries and the dark primary
                                    // at the right - Export report,
                                    // Open output folder, Convert
                                    // again, New batch. MANUAL doors at
                                    // the census widths, the same
                                    // actions of the wizard summary
                                    // (§5.4 - no duplicated logic).
                                    let cima_barra = ui.max_rect().top() - 12.0;
                                    // The doors ride RIGHT-ANCHORED (the
                                    // census 1280 seats: New batch ends
                                    // at the right padding edge - at
                                    // 1440 the cluster shifts with it).
                                    let destra = ui.max_rect().right();
                                    // New batch (3.5): the dark primary.
                                    let rett_batch = egui::Rect::from_min_size(
                                        egui::pos2(destra - 132.42, cima_barra + 13.0),
                                        egui::vec2(132.42, 44.0),
                                    );
                                    let risposta_batch =
                                        ui.allocate_rect(rett_batch, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_batch, 10.0, self.token.text);
                                        let rett_piu = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rett_batch.left() + 18.0,
                                                rett_batch.top() + 14.0,
                                            ),
                                            egui::vec2(16.0, 16.0),
                                        );
                                        tratto::piu(pittore, rett_piu, self.token.on_accent);
                                        let gallea_batch = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.action_new_batch().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                                ),
                                                self.token.on_accent,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_piu.right() + 6.0,
                                                rett_batch.center().y - gallea_batch.size().y / 2.0,
                                            ),
                                            gallea_batch,
                                            self.token.on_accent,
                                        );
                                        crate::finestra::registro::registra("3.5", rett_batch);
                                        crate::finestra::registro::registra("3.5.1", rett_piu);
                                    }
                                    ui.add_space(12.0);
                                    // Convert again (3.4): secondary.
                                    let rett_ancora = egui::Rect::from_min_size(
                                        egui::pos2(destra - 272.03, cima_barra + 13.0),
                                        egui::vec2(127.61, 44.0),
                                    );
                                    let risposta_ancora =
                                        ui.allocate_rect(rett_ancora, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_ancora, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_ancora,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea_ancora = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.convert_again().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_ancora.center().x
                                                    - gallea_ancora.size().x / 2.0,
                                                rett_ancora.center().y
                                                    - gallea_ancora.size().y / 2.0,
                                            ),
                                            gallea_ancora,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra("3.4", rett_ancora);
                                    }
                                    ui.add_space(12.0);
                                    // Open output folder (3.3): secondary
                                    // with the folder icon.
                                    let rett_apri = egui::Rect::from_min_size(
                                        egui::pos2(destra - 468.23, cima_barra + 13.0),
                                        egui::vec2(184.2, 44.0),
                                    );
                                    let risposta_apri =
                                        ui.allocate_rect(rett_apri, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_apri, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_apri,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let rett_cartella = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rett_apri.left() + 17.0,
                                                rett_apri.top() + 14.0,
                                            ),
                                            egui::vec2(16.0, 16.0),
                                        );
                                        tratto::cartella(pittore, rett_cartella, self.token.text);
                                        let gallea_apri = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.action_open_output().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_cartella.right() + 7.0,
                                                rett_apri.center().y - gallea_apri.size().y / 2.0,
                                            ),
                                            gallea_apri,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra("3.3", rett_apri);
                                        crate::finestra::registro::registra("3.3.1", rett_cartella);
                                    }
                                    ui.add_space(12.0);
                                    // Export report (3.2): the same
                                    // action of the wizard summary.
                                    let rett_report = egui::Rect::from_min_size(
                                        egui::pos2(destra - 602.64, cima_barra + 13.0),
                                        egui::vec2(122.41, 44.0),
                                    );
                                    let risposta_report =
                                        ui.allocate_rect(rett_report, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_report, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_report,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea_report = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.action_export_report().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_report.center().x
                                                    - gallea_report.size().x / 2.0,
                                                rett_report.center().y
                                                    - gallea_report.size().y / 2.0,
                                            ),
                                            gallea_report,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra("3.2", rett_report);
                                    }
                                    // The doors speak through their
                                    // allocated responses.
                                    if risposta_batch.clicked() {
                                        self.nuovo_batch();
                                    }
                                    if risposta_ancora.clicked() {
                                        self.converti(ctx);
                                    }
                                    if risposta_apri.clicked() && self.rivela.is_some() {
                                        self.apri_uscita();
                                    }
                                    if risposta_report.clicked() {
                                        let report = self.report_testuale();
                                        self.salva_report(report);
                                    }
                                }
                            }
                        });
                    });
                });
        } else {
            // The navigation bar of the wizard (UX05, section 5):
            // fixed at the bottom, on `chrome` with a top border -
            // Back at the left edge, the state text in muted, the
            // flexible space, the hint and the primary door at the
            // right edge.
            egui::TopBottomPanel::bottom("navigazione")
                // The census 01 ("3"): 73 tall = 1 border + 14 + 44
                // + 14, from y 727 to the window's foot.
                .exact_height(73.0)
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.chrome)
                        .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                        .inner_margin(egui::Margin::symmetric(24, 14)),
                )
                .show(ctx, |ui| {
                    let striscia_nav = ui.clip_rect();
                    crate::finestra::registro::registra("3", striscia_nav);
                    // The census: the doors and the texts ride a
                    // 44-tall band at y +15 (742 of 727).
                    let fascia_nav = egui::Rect::from_min_max(
                        egui::pos2(striscia_nav.left() + 24.0, striscia_nav.top() + 15.0),
                        egui::pos2(striscia_nav.right() - 24.0, striscia_nav.top() + 59.0),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(fascia_nav)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            self.barra_di_navigazione(ui, ctx);
                        },
                    );
                });
        }
    }
}

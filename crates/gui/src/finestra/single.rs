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

/// The census-default column spec of the Single table (B6): the
/// resize law (`applica_bordo_colonna`) pins and overrides speak
/// through `colonne_single` on top of these.
const SPEC_SINGLE: [Larghezza; 6] = [
    Larghezza::Fissa(60.0),
    Larghezza::Peso(1.0),
    Larghezza::Fissa(152.0),
    Larghezza::Fissa(112.0),
    Larghezza::Peso(1.0),
    Larghezza::Fissa(76.0),
];

/// The sorting key of every data column of the Single (Sprint B,
/// the user's voice of the 4 dic: «mettere l'ordinamento su tutte
/// le colonne»): #, Document, Status, Time, Reasons.
const CHIAVI_SINGLE: [Chiave; 5] = [
    Chiave::Posizione,
    Chiave::Nome,
    Chiave::Stato,
    Chiave::Tempo,
    Chiave::Motivo,
];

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
    pub(super) fn lista_single(&mut self, ui: &mut egui::Ui) {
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
                indice: i,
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
                // ===== The toolbar (census 2.2.1.1, CLAUDE's voice
                // 21): 59 closed, 99 open - the FILTERS DRAWER rides
                // under the actions, hidden by default (the user's
                // «cosi' e' pulito»), animated on the height. =====
                let bersaglio_apertura = if self.cassetto_filtri { 40.0 } else { 0.0 };
                if (self.cassetto_apertura - bersaglio_apertura).abs() > 0.5 {
                    // The chase (the same law of the auto-scroll):
                    // the table slides, no fade.
                    self.cassetto_apertura += (bersaglio_apertura - self.cassetto_apertura) * 0.4;
                    if (self.cassetto_apertura - bersaglio_apertura).abs() < 0.5 {
                        self.cassetto_apertura = bersaglio_apertura;
                    }
                    ui.ctx().request_repaint();
                }
                let apertura = self.cassetto_apertura;
                let alto_toolbar = 59.0 + apertura;
                crate::finestra::registro::registra(
                    "2.2.1.1",
                    egui::Rect::from_min_size(origine, egui::vec2(largo_interno, alto_toolbar)),
                );
                crate::finestra::registro::registra(
                    "2.2.1.1.1",
                    egui::Rect::from_min_size(
                        egui::pos2(origine.x + 14.0, origine.y + 12.0),
                        egui::vec2(largo_interno - 28.0, 34.0),
                    ),
                );
                // The input doors (R5: `Porta` - 34 tall on field,
                // radius 8, pad 13 (12 + the border), the 15 px icon
                // at a gap of 6, the 13 px label, 8 between).
                let porta_lista = |id, testo, icona: super::componenti::Tratto| Porta {
                    sinistra: Some(icona),
                    lato_icona: 15.0,
                    pad: 13.0,
                    altezza: 34.0,
                    raggio: 8.0,
                    corpo: 13.0,
                    bordo: Some(self.token.border),
                    ..Porta::barra(id, testo, self.token.field, self.token.text)
                };
                // A child ui that does NOT move the parent cursor (the
                // toolbar owns its height below).
                let mut riga_porte = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(egui::Rect::from_min_size(
                            egui::pos2(origine.x + 14.0, origine.y + 12.0),
                            egui::vec2(largo_interno, 34.0),
                        ))
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                );
                riga_porte.spacing_mut().item_spacing.x = 8.0;
                let risposta_file = self.porta(
                    &mut riga_porte,
                    porta_lista("2.2.1.1.1.1", self.tr.add_files(), tratto::piu),
                );
                let risposta_cartella = self.porta(
                    &mut riga_porte,
                    porta_lista("2.2.1.1.1.2", self.tr.add_folder(), tratto::cartella),
                );
                if risposta_file.clicked() {
                    porta_premuta = Some(0);
                }
                if risposta_cartella.clicked() {
                    porta_premuta = Some(1);
                }
                let pittore = ui.painter().clone();
                let pittore = &pittore;
                // The subfolders flag (CLAUDE's voice 20/21): ONE
                // home, beside the door it governs. The seat rides
                // the door law (legge_porte, R5): the census gap is
                // 14 after Add folder, measured on its own doors -
                // our Inter cut runs ~2 wider, and the door-relative
                // law tracks it. The 16 px box rides vertically
                // centered in the row; the label Inter 400 13 muted 8
                // after it (CLAUDE's closure of the TOLLERATO, 7
                // dic: a labelled checkbox is a labelled control -
                // box 16 + gap 8 + our galley, the census text at
                // +24); the tooltip speaks the dropped folders too.
                let acceso = self.preferenze.subfolders;
                let x_casella = risposta_cartella.rect.right() + 14.0;
                let rett_casella = egui::Rect::from_min_size(
                    egui::pos2(x_casella, origine.y + 12.0 + 9.0),
                    egui::vec2(16.0, 16.0),
                );
                pittore.rect_filled(
                    rett_casella,
                    4.0,
                    if acceso {
                        self.token.accent
                    } else {
                        self.token.field
                    },
                );
                pittore.rect_stroke(
                    rett_casella,
                    4.0,
                    egui::Stroke::new(
                        1.0_f32,
                        if acceso {
                            self.token.accent
                        } else {
                            self.token.strong
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                if acceso {
                    tratto::spunta(
                        pittore,
                        egui::Rect::from_center_size(rett_casella.center(), egui::vec2(10.0, 10.0)),
                        self.token.on_accent,
                    );
                }
                let gallea_flag = galley_semplice(
                    ui,
                    self.tr.sources_subfolders().to_owned(),
                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                    self.token.muted,
                );
                pittore.galley(
                    egui::pos2(
                        rett_casella.right() + 8.0,
                        rett_casella.center().y - gallea_flag.size().y / 2.0,
                    ),
                    gallea_flag.clone(),
                    self.token.muted,
                );
                let rett_flag = egui::Rect::from_min_size(
                    rett_casella.left_top(),
                    egui::vec2(16.0 + 8.0 + gallea_flag.size().x, 16.0),
                );
                if ui
                    .interact(
                        rett_flag,
                        ui.id().with("flag-sottocartelle"),
                        egui::Sense::click(),
                    )
                    .on_hover_text(self.tr.subfolders_tip())
                    .clicked()
                {
                    self.imposta_ricorsivo(!acceso);
                }
                crate::finestra::registro::registra("2.2.1.1.1.3", rett_flag);
                crate::finestra::registro::registra("2.2.1.1.1.3.1", rett_casella);
                // The Filters toggle (census 2.2.1.1.1.5, CLAUDE's
                // voice 21): funnel + label + chevron, far right of
                // the row. Open it wears the pressed-pill fill;
                // CLOSED with an active filter it SPEAKS the filter
                // (accentSoft, the pill name and its count) - a short
                // list never reads as a bug.
                let destra_ricerca = origine.x + largo_interno - 14.0;
                let parla_filtro = !self.cassetto_filtri && self.filtro_stato != FiltroStato::All;
                let etichetta_bottone = if parla_filtro {
                    format!(
                        "{} {}",
                        self.tr.pill(self.filtro_stato),
                        crate::texts::migliaia(self.conteggio(self.filtro_stato))
                    )
                } else {
                    self.tr.filters_toggle().to_owned()
                };
                let colore_bottone = if parla_filtro {
                    self.token.accent
                } else {
                    self.token.text
                };
                let gallea_bottone = galley_semplice(
                    ui,
                    etichetta_bottone,
                    egui::FontId::new(13.0, egui::FontFamily::Name("Inter-Medium".into())),
                    colore_bottone,
                );
                let largo_bottone = 12.0 + 15.0 + 6.0 + gallea_bottone.size().x + 6.0 + 14.0 + 10.0;
                let rett_bottone = egui::Rect::from_min_size(
                    egui::pos2(destra_ricerca - largo_bottone, origine.y + 12.0),
                    egui::vec2(largo_bottone, 34.0),
                );
                pittore.rect_filled(
                    rett_bottone,
                    8.0,
                    if self.cassetto_filtri {
                        self.token.bg
                    } else if parla_filtro {
                        self.token.accent_soft
                    } else {
                        self.token.field
                    },
                );
                pittore.rect_stroke(
                    rett_bottone,
                    8.0,
                    egui::Stroke::new(
                        1.0_f32,
                        if parla_filtro {
                            self.token.accent
                        } else {
                            self.token.border
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                tratto::imbuto(
                    pittore,
                    egui::Rect::from_min_size(
                        egui::pos2(rett_bottone.left() + 13.0, rett_bottone.top() + 9.5),
                        egui::vec2(15.0, 15.0),
                    ),
                    colore_bottone,
                );
                pittore.galley(
                    egui::pos2(
                        rett_bottone.left() + 13.0 + 15.0 + 6.0,
                        rett_bottone.center().y - gallea_bottone.size().y / 2.0,
                    ),
                    gallea_bottone,
                    colore_bottone,
                );
                let rett_chevron = egui::Rect::from_min_size(
                    egui::pos2(
                        rett_bottone.right() - 10.0 - 14.0,
                        rett_bottone.top() + 10.0,
                    ),
                    egui::vec2(14.0, 14.0),
                );
                if self.cassetto_filtri {
                    tratto::chevron_su(pittore, rett_chevron, colore_bottone);
                } else {
                    tratto::chevron_giu(pittore, rett_chevron, colore_bottone);
                }
                if ui
                    .interact(
                        rett_bottone,
                        ui.id().with("cassetto-filtri"),
                        egui::Sense::click(),
                    )
                    .on_hover_text(self.tr.filters_toggle_tip())
                    .clicked()
                {
                    self.cassetto_filtri = !self.cassetto_filtri;
                    self.cassetto_toccato = true;
                    ui.ctx().request_repaint();
                }
                crate::finestra::registro::registra("2.2.1.1.1.5", rett_bottone);
                crate::finestra::registro::registra(
                    "2.2.1.1.1.5.1",
                    egui::Rect::from_min_size(
                        egui::pos2(rett_bottone.left() + 13.0, rett_bottone.top() + 9.5),
                        egui::vec2(15.0, 15.0),
                    ),
                );
                crate::finestra::registro::registra("2.2.1.1.1.5.2", rett_chevron);
                // The FILTERS DRAWER (census 2.2.1.1.2, CLAUDE's
                // voice 21): the pills under the actions, hidden by
                // default, revealed by the animated opening (the
                // census reads it open on 11, absent on 06).
                let y_cassetto = origine.y + 12.0 + 34.0 + 10.0;
                if self.cassetto_filtri || apertura > 0.0 {
                    let pittore_cassetto = pittore.with_clip_rect(egui::Rect::from_min_size(
                        origine,
                        egui::vec2(largo_interno, alto_toolbar),
                    ));
                    if self.cassetto_filtri {
                        crate::finestra::registro::registra(
                            "2.2.1.1.2",
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x + 14.0, y_cassetto),
                                egui::vec2(largo_interno - 28.0, 30.0),
                            ),
                        );
                    }
                    let mut x_pillola = origine.x + 14.0;
                    for filtro in FiltroStato::ALL {
                        let conteggio = self.conteggio(filtro);
                        if matches!(filtro, FiltroStato::Failed) && conteggio == 0 {
                            continue;
                        }
                        let attivo = self.filtro_stato == filtro;
                        // D1: the ACTIVE pill wears the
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
                        let gallea_parola = galley_semplice(
                            ui,
                            format!("{} ", self.tr.pill(filtro)),
                            egui::FontId::new(12.0, famiglia.clone()),
                            colore_testo,
                        );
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
                        // The pill (R5): pad 10 + the text run + pad 10.
                        let largo_pillola = gallea_pillola.size().x + 20.0;
                        let rett_pillola = egui::Rect::from_min_size(
                            egui::pos2(x_pillola, y_cassetto),
                            egui::vec2(largo_pillola, 30.0),
                        );
                        if attivo {
                            pittore_cassetto.rect_filled(rett_pillola, 999.0, self.token.bg);
                        }
                        pittore_cassetto.galley(
                            egui::pos2(rett_pillola.left() + 10.0, rett_pillola.top() + 7.5),
                            gallea_pillola,
                            colore_testo,
                        );
                        let id_pillola = match filtro {
                            FiltroStato::All => Some("2.2.1.1.2.1"),
                            FiltroStato::Done => Some("2.2.1.1.2.2"),
                            FiltroStato::Fallback => Some("2.2.1.1.2.3"),
                            FiltroStato::Queued => Some("2.2.1.1.2.4"),
                            FiltroStato::Failed => None,
                        };
                        if let Some(id_pillola) = id_pillola
                            && self.cassetto_filtri
                        {
                            crate::finestra::registro::registra(id_pillola, rett_pillola);
                        }
                        if matches!(filtro, FiltroStato::Fallback) && self.cassetto_filtri {
                            // The census badge (2.2.1.1.2.3.1): the warn
                            // count box, 15 tall inside the pill, riding
                            // the painted count seat - the word galley
                            // plus the plain space at the state weight
                            // (the badge follows the pill weight: 500
                            // quiet, 600 active). The +2
                            // speaks the browser residual: the census
                            // word textRect runs ~2 wider than our
                            // galley of the same face.
                            let gallea_conto = galley_semplice(
                                ui,
                                crate::texts::migliaia(conteggio),
                                egui::FontId::new(12.0, famiglia),
                                self.token.warn,
                            );
                            crate::finestra::registro::registra(
                                "2.2.1.1.2.3.1",
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        rett_pillola.left() + 10.0 + gallea_parola.size().x,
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
                }
                // The filter (census 2.2.1.1.1.4): 190x34 in the
                // FIRST row, 8 before the Filters button (CLAUDE's
                // voice 21: the two view commands sit together, far
                // from the actions).
                let box_filtro = egui::Rect::from_min_size(
                    egui::pos2(rett_bottone.left() - 8.0 - 190.0, origine.y + 12.0),
                    egui::vec2(190.0, 34.0),
                );
                let alto_intestazione = 59.0 + apertura;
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
                crate::finestra::registro::registra("2.2.1.1.1.4", box_filtro);
                // The degenerate text node of the census (the
                // placeholder an empty input speaks).
                crate::finestra::registro::registra(
                    "2.2.1.1.1.4.1",
                    egui::Rect::from_min_size(
                        egui::pos2(box_filtro.left(), box_filtro.top() + 16.5),
                        egui::vec2(1.0, 1.0),
                    ),
                );
                crate::finestra::registro::registra("2.2.1.1.1.4.2", rett_lente);
                crate::finestra::registro::registra("2.2.1.1.1.4.3", box_filtro);
                // The table (R5, census 2.2.1.2): the shared flex law
                // of the columns, uniform 50-tall rows. It starts
                // under the header - 59 on one row, 107 when the
                // search dropped to its own (voce 15).
                // The column spec (B6): the census defaults with the
                // resized columns speaking their stored width.
                let spec_single: Vec<Larghezza> = SPEC_SINGLE
                    .iter()
                    .enumerate()
                    .map(|(c, predefinita)| {
                        self.colonne_single[c].map_or(*predefinita, Larghezza::Fissa)
                    })
                    .collect();
                let tabella = Tabella::nuova(
                    "2.2.1.2",
                    egui::pos2(origine.x, origine.y + alto_intestazione),
                    largo_interno,
                    &spec_single,
                    16.0,
                    34.0,
                    50.0,
                );
                // Every data column answers the sorting cycle (Sprint
                // B, the user's voice of the 4 dic: «mettere
                // l'ordinamento su tutte le colonne»). The id map
                // speaks CLAUDE's law: the position column rides the
                // head but carries the LAST id (6).
                let esito_testa = self.testata_tabella(
                    ui,
                    &tabella,
                    &[
                        "#",
                        self.tr.column_document(),
                        self.tr.column_status(),
                        self.tr.column_time(),
                        self.tr.column_reasons(),
                        // The Remove header: an empty label (the
                        // census draws none - the id 2.2.1.2.1.5
                        // speaks the accessibility only).
                        "",
                    ],
                    &[true, false, false, true, false, false],
                    &[6, 1, 2, 3, 4, 5],
                    // #, Document, Status, Time and Reasons sort; the
                    // Remove door does not.
                    &[0, 1, 2, 3, 4],
                    super::tabella::colonna_ordinata(&CHIAVI_SINGLE, self.ordinamento),
                    Some(self.token.field),
                    false,
                    // The rest notch stays on the descriptive columns
                    // (CLAUDE's «voce 16» census); every edge drags.
                    &[1, 4],
                );
                if let Some(c) = esito_testa.ordinamento
                    && let Some(chiave) = CHIAVI_SINGLE.get(c).copied()
                {
                    self.clic_intestazione(chiave);
                }
                // The resize edge (B6): the shared law - nothing left
                // of the edge moves, the absorber pays, the last
                // column never moves.
                if let Some((colonna, delta)) = esito_testa.bordo {
                    super::tabella::applica_bordo_colonna(
                        &mut self.colonne_single,
                        &SPEC_SINGLE,
                        &tabella,
                        colonna,
                        delta,
                    );
                }
                // The degenerate Remove text node of the census (the
                // label speaks the accessibility only, 1x1, never
                // drawn): +16 in the column, +16.5 in the header.
                crate::finestra::registro::registra(
                    &format!("{}.5", tabella.id_testata()),
                    egui::Rect::from_min_size(
                        egui::pos2(
                            tabella.rett_testata().left() + tabella.x[5] + 16.0,
                            tabella.rett_testata().top() + 16.5,
                        ),
                        egui::vec2(1.0, 1.0),
                    ),
                );
                crate::finestra::registro::registra(
                    "2.2.1.2",
                    tabella.rett_visibile(righe.len(), fondo_carta),
                );
                // The toolbar and the header OWN their heights (the
                // painted words never moved the cursor).
                ui.allocate_exact_size(
                    egui::vec2(largo_interno, alto_intestazione + 34.0),
                    egui::Sense::hover(),
                );
                let mut da_rimuovere: Option<usize> = None;
                self.righe_single(ui, &righe, &tabella, fondo_carta, &mut da_rimuovere);
                if let Some(indice) = da_rimuovere {
                    self.rimuovi_documento(indice);
                }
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
            // CLAUDE's refinement (5 dic 16:25, the §6.3 verdict): a
            // touched pill is a touched drawer - the user's choice
            // wins over BOTH end-of-run automations, the §6.3
            // Fallback pass and the drawer's auto-open.
            self.cassetto_toccato = true;
            self.imposta_filtro_stato(filtro);
        }
        if filtro_cambiato {
            self.applica_opzioni();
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
                                let gallea_status = galley_semplice(
                                    ui,
                                    testo_status.clone(),
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                );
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
                                // The census 11 (C5):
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
                                let gallea_fatto = galley_semplice(
                                    ui,
                                    testo,
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                );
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
                        self.azioni_barra_single(ui, ctx, avanzamento);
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

    /// The right side of the Single bottom bar: the doors of the phase (§6.5).
    fn azioni_barra_single(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &Context,
        avanzamento: crate::core::Progress,
    ) {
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
                    // The primary is not clickable while the run is
                    // open (§6.5): a quiet door of FIXED width (220),
                    // the progress centered. Cancel beside it stays
                    // disabled (RB-3: the cancellation is not in the
                    // batch yet).
                    let percen = if avanzamento.total == 0 {
                        0
                    } else {
                        (avanzamento.done as u32 * 100) / avanzamento.total as u32
                    };
                    let testo = self.tr.bottom_converting(percen);
                    self.porta(
                        ui,
                        Porta {
                            larga: Some(220.0),
                            bordo: Some(self.token.border),
                            attiva: false,
                            ..Porta::barra("3.3", &testo, self.token.field, self.token.faint)
                        },
                    );
                    ui.add_space(12.0);
                    self.porta(
                        ui,
                        Porta {
                            bordo: Some(self.token.border),
                            attiva: false,
                            ..Porta::barra(
                                "3.2",
                                self.tr.cancel(),
                                self.token.card,
                                self.token.faint,
                            )
                        },
                    );
                }
                Fase::Done => {
                    // The census 11 (C5), by rules (R5): right to left
                    // New batch (the dark primary), Convert again,
                    // Open output folder, Export report - the same
                    // actions of the wizard summary (§5.4).
                    let batch = self
                        .porta(
                            ui,
                            Porta {
                                forte: true,
                                sinistra: Some(tratto::piu),
                                gap_sinistra: 8.0,
                                pad: 18.0,
                                ..Porta::barra(
                                    "3.5",
                                    self.tr.action_new_batch(),
                                    self.token.text,
                                    self.token.on_accent,
                                )
                            },
                        )
                        .on_hover_text(self.tr.tip_new_batch());
                    ui.add_space(12.0);
                    let ancora = self
                        .porta(
                            ui,
                            Porta {
                                bordo: Some(self.token.border),
                                ..Porta::barra(
                                    "3.4",
                                    self.tr.convert_again(),
                                    self.token.card,
                                    self.token.text,
                                )
                            },
                        )
                        .on_hover_text(self.tr.tip_convert_again());
                    ui.add_space(12.0);
                    let apri = self
                        .porta(
                            ui,
                            Porta {
                                sinistra: Some(tratto::cartella),
                                gap_sinistra: 8.0,
                                bordo: Some(self.token.border),
                                ..Porta::barra(
                                    "3.3",
                                    self.tr.action_open_output(),
                                    self.token.card,
                                    self.token.text,
                                )
                            },
                        )
                        .on_hover_text(self.tr.tip_open_output());
                    ui.add_space(12.0);
                    let report = self
                        .porta(
                            ui,
                            Porta {
                                bordo: Some(self.token.border),
                                ..Porta::barra(
                                    "3.2",
                                    self.tr.action_export_report(),
                                    self.token.card,
                                    self.token.text,
                                )
                            },
                        )
                        .on_hover_text(self.tr.tip_export_report());
                    if batch.clicked() {
                        self.nuovo_batch();
                    }
                    if ancora.clicked() {
                        self.converti(ctx);
                    }
                    if apri.clicked() && self.rivela.is_some() {
                        self.apri_uscita();
                    }
                    if report.clicked() {
                        let report = self.report_testuale();
                        self.salva_report(report);
                    }
                }
            }
        });
    }

    /// The rows of the Single screen list (R5: the shared table,
    /// uniform 50-tall rows, census 2.2.1.2.(k+2)).
    fn righe_single(
        &mut self,
        ui: &mut egui::Ui,
        righe: &[RigaLista],
        tabella: &Tabella,
        fondo_carta: f32,
        da_rimuovere: &mut Option<usize>,
    ) {
        // The ONE grid (finestra::griglia): geometry, drag,
        // separators, registration and scrollbar are its; the Single
        // cells paint through the callback.
        // The auto-scroll front (CLAUDE's voice 19): during a run,
        // with no filter and the list in plan order, the first row
        // not yet finished. Any other state (a filter, a sorting, a
        // drag, a modal) speaks no front - the follow stays off.
        let fronte = if self.in_corsa
            && self.filtro_stato == FiltroStato::All
            && self.filtro.trim().is_empty()
            && matches!(
                self.ordinamento,
                Ordinamento::Aggiunta | Ordinamento::Crescente(Chiave::Posizione)
            )
            && self.trascina.is_none()
            && self.conferma.is_none()
        {
            righe
                .iter()
                .find(|r| {
                    matches!(
                        self.session.rows()[r.indice].status,
                        crate::core::RowStatus::Pending | crate::core::RowStatus::Working
                    )
                })
                .map(|r| r.indice)
        } else {
            None
        };
        self.griglia(
            ui,
            "lista-documenti",
            tabella,
            righe,
            fondo_carta,
            0.0,
            |elemento| elemento.indice,
            |this, ui, elemento, riga| {
                // The fallback row wears warnSoft (UNDER the
                // separator, as it always did).
                if elemento.motivo.is_some() {
                    ui.painter().rect_filled(riga, 0.0, this.token.warn_soft);
                }
            },
            |this, ui, k, riga, bordo, elemento| {
                let RigaLista {
                    nome,
                    cartella,
                    stato,
                    ms,
                    motivo,
                    errore,
                    ..
                } = elemento;
                let caduta = motivo.is_some();
                let convertendo = matches!(stato, crate::core::RowStatus::Working);
                let fallita = matches!(stato, crate::core::RowStatus::Failed(_));
                let pad = tabella.pad;
                let id = tabella.id_riga(k);
                // The position number (CLAUDE's census of the 4 dic):
                // mono 12 in faint, right-aligned - the right edge 10
                // inside the column.
                let c_pos = tabella.cella(riga, 0, bordo);
                let g_pos = galley_semplice(
                    ui,
                    format!("{}", elemento.indice + 1),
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
                // law: the last id, .6 in the Single).
                crate::finestra::registro::registra(&format!("{id}.6"), c_pos);
                let c_doc = tabella.cella(riga, 1, bordo);
                let c_stato = tabella.cella(riga, 2, bordo);
                let c_tempo = tabella.cella(riga, 3, bordo);
                let c_motivo = tabella.cella(riga, 4, bordo);
                let largo_doc = c_doc.width() - 2.0 * pad;
                let largo_motivo = c_motivo.width() - 2.0 * pad;
                // The galleys first (the helpers borrow the ui - the
                // painter comes after).
                let gallea_nome = galley_con_puntini(
                    ui,
                    nome.clone(),
                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                    this.token.text,
                    largo_doc,
                );
                let gallea_percorso = cartella.clone().map(|c| {
                    galley_con_puntini_in_mezzo(
                        ui,
                        c,
                        egui::FontId::new(12.0, egui::FontFamily::Proportional),
                        this.token.muted,
                        largo_doc,
                    )
                });
                let colore_stato = if fallita {
                    this.token.danger
                } else if caduta {
                    this.token.warn
                } else if matches!(stato, crate::core::RowStatus::Done) {
                    this.token.ok
                } else if convertendo {
                    this.token.accent
                } else {
                    this.token.muted
                };
                let gallea_stato = galley_semplice(
                    ui,
                    this.tr.row_status(stato).to_owned(),
                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                    colore_stato,
                );
                // The reason cell speaks THREE languages (the user's
                // review, 1 dic 2026): the typed failure in danger, the
                // fallback feature in warn, the dash elsewhere.
                let (testo_motivo, colore_motivo) = if let Some(errore) = errore {
                    (errore.clone(), this.token.danger)
                } else if let Some(m) = motivo {
                    let funzione = m
                        .split(',')
                        .next()
                        .unwrap_or(m)
                        .split('@')
                        .next()
                        .unwrap_or(m);
                    (this.tr.list_fallback_reason(funzione), this.token.warn)
                } else {
                    ("-".to_owned(), this.token.faint)
                };
                let gallea_motivo = galley_con_puntini(
                    ui,
                    testo_motivo,
                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                    colore_motivo,
                    largo_motivo.max(60.0),
                );
                let (testo_tempo, colore_tempo) = if let Some(ms) = ms {
                    (format!("{:.1} ms", *ms as f64), this.token.text)
                } else if convertendo {
                    (".".to_owned(), this.token.faint)
                } else {
                    ("-".to_owned(), this.token.faint)
                };
                let gallea_tempo = galley_semplice(
                    ui,
                    testo_tempo,
                    egui::FontId::new(12.0, egui::FontFamily::Monospace),
                    colore_tempo,
                );
                let pittore = ui.painter();
                let registra = crate::finestra::registro::registra;
                // Document: name and folder, 16 + 15 centered.
                registra(&format!("{id}.1"), c_doc);
                let y_nome = c_doc.center().y - 15.5;
                let r_nome = egui::Rect::from_min_size(
                    egui::pos2(c_doc.left() + pad, y_nome),
                    egui::vec2(largo_doc, 16.0),
                );
                let r_percorso = egui::Rect::from_min_size(
                    egui::pos2(c_doc.left() + pad, y_nome + 16.0),
                    egui::vec2(largo_doc, 15.0),
                );
                registra(&format!("{id}.1.1"), r_nome);
                registra(&format!("{id}.1.2"), r_percorso);
                pittore.galley(r_nome.min, gallea_nome.clone(), this.token.text);
                // The tooltips of the truncated cells (B6, the user:
                // «compaia un tooltip se la descrizione e' troppo
                // corta»): the hover speaks the full text. The
                // galley_con_puntini ellipsis marks the truncation.
                if gallea_nome.text().contains('\u{2026}') {
                    ui.interact(
                        r_nome,
                        ui.id().with("tip-nome").with(k),
                        egui::Sense::hover(),
                    )
                    .on_hover_text(nome.clone());
                }
                if let Some(gallea_percorso) = gallea_percorso.clone() {
                    pittore.galley(r_percorso.min, gallea_percorso.clone(), this.token.muted);
                    if gallea_percorso.text().contains('\u{2026}') {
                        ui.interact(
                            r_percorso,
                            ui.id().with("tip-percorso").with(k),
                            egui::Sense::hover(),
                        )
                        .on_hover_text(cartella.clone().unwrap_or_default());
                    }
                }
                // Status: the dot (or the spinner) and the word.
                let y_stato = c_stato.center().y - 8.0;
                let x_stato = c_stato.left() + pad;
                let (largo_segno, r_segno) = if convertendo {
                    (
                        18.0,
                        egui::Rect::from_min_size(
                            egui::pos2(x_stato, y_stato + 2.0),
                            egui::vec2(12.0, 12.0),
                        ),
                    )
                } else {
                    (
                        13.0,
                        egui::Rect::from_min_size(
                            egui::pos2(x_stato, y_stato + 4.5),
                            egui::vec2(7.0, 7.0),
                        ),
                    )
                };
                registra(
                    &format!("{id}.2"),
                    egui::Rect::from_min_size(
                        egui::pos2(x_stato, y_stato),
                        egui::vec2(largo_segno + gallea_stato.size().x, 16.0),
                    ),
                );
                registra(&format!("{id}.2.1"), r_segno);
                if convertendo {
                    // The spinner speaks a rotating arc (the repaint
                    // keeps it alive).
                    ui.ctx().request_repaint();
                    let centro = r_segno.center();
                    let inizio = ui.ctx().input(|i| i.time) as f32 * 4.0;
                    let mut precedente: Option<egui::Pos2> = None;
                    for passo in 0..=10 {
                        let angolo = inizio + (passo as f32 / 10.0) * 4.4;
                        let punto = egui::pos2(
                            centro.x + angolo.cos() * 5.0,
                            centro.y + angolo.sin() * 5.0,
                        );
                        if let Some(prima) = precedente {
                            pittore.line_segment(
                                [prima, punto],
                                egui::Stroke::new(1.6_f32, colore_stato),
                            );
                        }
                        precedente = Some(punto);
                    }
                } else if matches!(
                    stato,
                    crate::core::RowStatus::Pending | crate::core::RowStatus::Skipped
                ) {
                    // The queued dot speaks hollow (the census borders
                    // it).
                    pittore.circle_stroke(
                        r_segno.center(),
                        3.5,
                        egui::Stroke::new(1.0_f32, this.token.muted),
                    );
                } else {
                    pittore.circle_filled(r_segno.center(), 3.5, colore_stato);
                }
                pittore.testo_in_cella(x_stato + largo_segno, c_stato, gallea_stato, colore_stato);
                // Time: the full cell, mono, right-aligned.
                registra(&format!("{id}.3"), c_tempo);
                pittore.testo_in_cella(
                    c_tempo.right() - pad - gallea_tempo.size().x,
                    c_tempo,
                    gallea_tempo,
                    colore_tempo,
                );
                // Reason: the warn word, the danger error or the faint dash.
                let r_motivo = egui::Rect::from_min_size(
                    egui::pos2(c_motivo.left() + pad, c_motivo.center().y - 8.0),
                    egui::vec2(largo_motivo, 16.0),
                );
                registra(&format!("{id}.4"), r_motivo);
                pittore.testo_centrato_v(
                    r_motivo.left(),
                    c_motivo,
                    gallea_motivo.clone(),
                    colore_motivo,
                );
                // The tooltip of the truncated reason (B6): the hover
                // speaks the full feature@location (or the error).
                if gallea_motivo.text().contains('\u{2026}') {
                    ui.interact(
                        r_motivo,
                        ui.id().with("tip-motivo").with(k),
                        egui::Sense::hover(),
                    )
                    .on_hover_text(motivo.clone().unwrap_or_default());
                }
                // The remove door (the user's voice of the 4 dic:
                // «la X c'e' solo su 1» - the Single speaks the same
                // law as the 1b; CLAUDE's census of the 4 dic): 32x32
                // at +12 of its column, centered in the 50-tall row
                // (+9); the 14 px stroke x in faint. Active at rest
                // and, while a run is open, only on the QUEUED rows
                // (they leave the batch); inert elsewhere - same
                // pixels, no hover.
                let c_via = tabella.cella(riga, 5, bordo);
                let r_bottone = egui::Rect::from_min_size(
                    egui::pos2(c_via.left() + 12.0, riga.top() + 9.0),
                    egui::vec2(32.0, 32.0),
                );
                let r_icona =
                    egui::Rect::from_center_size(r_bottone.center(), egui::vec2(14.0, 14.0));
                tratto::x(pittore, r_icona, this.token.faint);
                let rimovibile =
                    !this.in_corsa() || matches!(stato, crate::core::RowStatus::Pending);
                if rimovibile
                    && ui
                        .interact(
                            r_bottone,
                            ui.id().with("rimuovi").with(k),
                            egui::Sense::click(),
                        )
                        .on_hover_text(this.tr.remove_tip())
                        .clicked()
                {
                    *da_rimuovere = Some(elemento.indice);
                }
                registra(&format!("{id}.5"), r_bottone);
                registra(&format!("{id}.5.1"), r_icona);
            },
            fronte,
        );
    }
}

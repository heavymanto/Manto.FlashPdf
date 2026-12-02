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

//! The Output panel (wizard 1b and Single screen).

use super::*;

impl Finestra {
    /// The Output panel (UX05 sections 5.2/6.4): the mode cards, the
    /// destination row and the existing-files flags. One paint for
    /// both views - the Single screen keeps it at the right of the
    /// list, the wizard shows it beside the review.
    pub(super) fn pannello_output(&mut self, ui: &mut egui::Ui) {
        // The census panel: the card fills the panel box. The rows
        // ride PINNED offsets from the card content origin (the
        // screen-04 law). TWO profiles: the wizard variant (340.31
        // card, census 02) and the SINGLE variant (300.36 card,
        // census 06 - margin 18, radio rows 60, flag rows 48 with
        // the descriptions wrapped to two lines).
        let single = self.preferenze.layout == Layout::SingleScreen;
        // The census id base: 2.2 on the wizard (light-02), 2.2.2
        // on the single screen (light-06 - the panel rides one
        // level deeper under the list+aside group).
        let base = if single { "2.2.2" } else { "2.2" };
        let rett_pannello = ui.max_rect();
        egui::ScrollArea::vertical()
            .id_salt("pannello-output")
            .animated(false)
            .auto_shrink([false, false])
            // The census panel spans its FULL width (the
            // solid-scrollbar law would eat 9.4 of it; the content
            // fits on the census window - the wheel still scrolls
            // the stacked variant).
            .scroll_bar_visibility(
                eframe::egui::containers::scroll_area::ScrollBarVisibility::AlwaysHidden,
            )
            .show(ui, |ui| {
                let risposta_carta = egui::Frame::NONE
                    .fill(self.token.card)
                    .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                    .corner_radius(16.0)
                    .inner_margin(egui::Margin::same(if single { 18 } else { 22 }))
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let origine = ui.cursor().min;
                        let largo = ui.available_width();
                        ui.set_min_width(largo);
                        ui.set_max_width(largo);
                        // The title (census 2.2.1): 20 tall (19 on
                        // the single screen).
                        let gallea_titolo = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.output_title().to_owned(),
                                egui::FontId::new(
                                    16.0,
                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                ),
                                self.token.text,
                            )
                        });
                        ui.painter().galley(
                            egui::pos2(origine.x, origine.y + 10.0 - gallea_titolo.size().y / 2.0),
                            gallea_titolo,
                            self.token.text,
                        );
                        crate::finestra::registro::registra(
                            &format!("{base}.1"),
                            egui::Rect::from_min_size(
                                origine,
                                egui::vec2(largo, if single { 19.0 } else { 20.0 }),
                            ),
                        );
                        // The Mode group (census 2.2.2): the caption
                        // at +40, two 64-tall radio rows.
                        let y_modalita = origine.y + if single { 35.0 } else { 40.0 };
                        let gallea_modalita = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.output_mode().to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        ui.painter().galley(
                            egui::pos2(
                                origine.x,
                                y_modalita + 7.5 - gallea_modalita.size().y / 2.0,
                            ),
                            gallea_modalita,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{base}.2.1"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_modalita),
                                egui::vec2(32.67, 15.0),
                            ),
                        );
                        let carte = [
                            (
                                false,
                                self.tr.output_per_doc(),
                                self.tr.output_per_doc_desc(),
                                &format!("{base}.2.2"),
                            ),
                            (
                                true,
                                self.tr.output_merged(),
                                self.tr.output_merged_desc(),
                                &format!("{base}.2.3"),
                            ),
                        ];
                        for (i, (unito, titolo, descrizione, id_riga)) in carte.iter().enumerate() {
                            let y_riga =
                                y_modalita + 23.0 + i as f32 * if single { 68.0 } else { 72.0 };
                            let rett_riga = egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_riga),
                                egui::vec2(largo, if single { 60.0 } else { 64.0 }),
                            );
                            let risposta_riga = ui.interact(
                                rett_riga,
                                ui.id().with("modalita").with(i),
                                egui::Sense::click(),
                            );
                            let pittore = ui.painter();
                            pittore.rect_filled(
                                rett_riga,
                                12.0,
                                if self.unione == *unito {
                                    self.token.accent_soft
                                } else {
                                    self.token.field
                                },
                            );
                            pittore.rect_stroke(
                                rett_riga,
                                12.0,
                                egui::Stroke::new(
                                    if self.unione == *unito { 1.5_f32 } else { 1.0 },
                                    if self.unione == *unito {
                                        self.token.accent
                                    } else {
                                        self.token.border
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            let rett_radio = egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_riga.left() + if single { 13.0 } else { 15.0 },
                                    rett_riga.top() + if single { 15.0 } else { 17.0 },
                                ),
                                egui::vec2(16.0, 16.0),
                            );
                            tratto::radio(
                                pittore,
                                rett_radio,
                                if self.unione == *unito {
                                    self.token.accent
                                } else {
                                    self.token.muted
                                },
                                self.unione == *unito,
                            );
                            let gallea_titolo = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    titolo.to_string(),
                                    egui::FontId::new(
                                        13.0,
                                        egui::FontFamily::Name("Inter-SemiBold".into()),
                                    ),
                                    self.token.text,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_riga.left() + if single { 39.0 } else { 43.0 },
                                    rett_riga.top() + if single { 13.0 } else { 15.0 } + 8.5
                                        - gallea_titolo.size().y / 2.0,
                                ),
                                gallea_titolo,
                                self.token.text,
                            );
                            let gallea_desc = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    descrizione.to_string(),
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_riga.left() + if single { 39.0 } else { 43.0 },
                                    rett_riga.top() + if single { 32.0 } else { 34.0 } + 7.5
                                        - gallea_desc.size().y / 2.0,
                                ),
                                gallea_desc,
                                self.token.muted,
                            );
                            crate::finestra::registro::registra(id_riga, rett_riga);
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.1"),
                                rett_radio,
                            );
                            // The text group boxes are the law
                            // (census: content-sized, 156.52 and
                            // 150.73 - the galleys ride left inside).
                            let largo_testi = if id_riga.ends_with("2.2") {
                                156.52
                            } else {
                                150.73
                            };
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2"),
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        rett_riga.left() + if single { 39.0 } else { 43.0 },
                                        rett_riga.top() + if single { 13.0 } else { 15.0 },
                                    ),
                                    egui::vec2(largo_testi, 34.0),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2.1"),
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        rett_riga.left() + if single { 39.0 } else { 43.0 },
                                        rett_riga.top() + if single { 13.0 } else { 15.0 },
                                    ),
                                    egui::vec2(largo_testi, 17.0),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2.2"),
                                egui::Rect::from_min_size(
                                    egui::pos2(
                                        rett_riga.left() + if single { 39.0 } else { 43.0 },
                                        rett_riga.top() + if single { 32.0 } else { 34.0 },
                                    ),
                                    egui::vec2(largo_testi, 15.0),
                                ),
                            );
                            if risposta_riga.clicked() {
                                self.imposta_unione(*unito);
                            }
                        }
                        crate::finestra::registro::registra(
                            &format!("{base}.2"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_modalita),
                                egui::vec2(largo, if single { 151.0 } else { 159.0 }),
                            ),
                        );
                        // The Destination group (census 2.2.3): the
                        // caption at +219, the field at +242.
                        let y_destinazione = origine.y + if single { 202.0 } else { 219.0 };
                        let gallea_dest = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.output_destination().to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        ui.painter().galley(
                            egui::pos2(
                                origine.x,
                                y_destinazione + 7.5 - gallea_dest.size().y / 2.0,
                            ),
                            gallea_dest,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{base}.3.1"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_destinazione),
                                egui::vec2(largo, 15.0),
                            ),
                        );
                        let rett_campo = egui::Rect::from_min_size(
                            egui::pos2(origine.x, origine.y + if single { 225.0 } else { 242.0 }),
                            egui::vec2(largo, 42.0),
                        );
                        let percorso = match &self.preferenze.destination {
                            Destinazione::StessaCartella => self.tr.output_same_folder().to_owned(),
                            Destinazione::Cartella(dir) => dir.to_string_lossy().into_owned(),
                        };
                        {
                            let pittore = ui.painter();
                            pittore.rect_filled(rett_campo, 10.0, self.token.field);
                            pittore.rect_stroke(
                                rett_campo,
                                10.0,
                                egui::Stroke::new(1.0_f32, self.token.border),
                                egui::StrokeKind::Inside,
                            );
                            // The census trees differ: the wizard
                            // numbers the ICON 2.2.3.2.1; the single
                            // screen carries NO icon at all (its
                            // census 2.2.2.3.2 speaks only the path
                            // and the Choose door) - painting it
                            // anyway sat the path ON the icon (the
                            // user's review, 01/12/2026: «il path
                            // sembra sovrapposto»).
                            if !single {
                                let rett_icona = egui::Rect::from_min_size(
                                    egui::pos2(rett_campo.left() + 13.0, rett_campo.top() + 13.0),
                                    egui::vec2(16.0, 16.0),
                                );
                                tratto::cartella(pittore, rett_icona, self.token.muted);
                                crate::finestra::registro::registra(
                                    &format!("{base}.3.2.1"),
                                    rett_icona,
                                );
                            }
                            // The mono path: the box is the law, the
                            // galley rides clipped inside. The CLIP
                            // speaks the galley's own height - the
                            // census 14-tall textRect is the DOM line
                            // box, and clipping the ink at 14 cropped
                            // the JetBrains ascenders and descenders
                            // ~2 top and bottom (the same review: «si
                            // legge male»).
                            let rett_percorso = egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_campo.left() + if single { 13.0 } else { 37.0 },
                                    rett_campo.top() + 14.0,
                                ),
                                egui::vec2(if single { 159.41 } else { 167.36 }, 14.0),
                            );
                            let gallea_percorso = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    percorso.clone(),
                                    egui::FontId::new(14.0, egui::FontFamily::Monospace),
                                    self.token.text,
                                )
                            });
                            let x = if gallea_percorso.size().x > rett_percorso.width() {
                                rett_percorso.right() - gallea_percorso.size().x
                            } else {
                                rett_percorso.left()
                            };
                            let clip_percorso = egui::Rect::from_min_size(
                                egui::pos2(
                                    rett_percorso.left(),
                                    rett_percorso.center().y - gallea_percorso.size().y / 2.0,
                                ),
                                egui::vec2(
                                    rett_percorso.width(),
                                    gallea_percorso.size().y.max(14.0),
                                ),
                            );
                            pittore.with_clip_rect(clip_percorso).galley(
                                egui::pos2(
                                    x,
                                    rett_percorso.center().y - gallea_percorso.size().y / 2.0,
                                ),
                                gallea_percorso,
                                self.token.text,
                            );
                            crate::finestra::registro::registra(
                                &format!("{base}.3.2.{}", if single { 1 } else { 2 }),
                                rett_percorso,
                            );
                            crate::finestra::registro::registra(&format!("{base}.3.2"), rett_campo);
                        }
                        // The Choose door (census 2.2.3.2.3): inside
                        // the field at the right.
                        let rett_scegli = egui::Rect::from_min_size(
                            egui::pos2(
                                rett_campo.left() + if single { 180.41 } else { 212.36 },
                                rett_campo.top() + 5.0,
                            ),
                            egui::vec2(76.95, 32.0),
                        );
                        {
                            let pittore = ui.painter();
                            pittore.rect_filled(rett_scegli, 7.0, self.token.card);
                            pittore.rect_stroke(
                                rett_scegli,
                                7.0,
                                egui::Stroke::new(1.0_f32, self.token.border),
                                egui::StrokeKind::Inside,
                            );
                            let gallea_scegli = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    self.tr.action_choose().to_owned(),
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.text,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_scegli.center().x - gallea_scegli.size().x / 2.0,
                                    rett_scegli.center().y - gallea_scegli.size().y / 2.0,
                                ),
                                gallea_scegli,
                                self.token.text,
                            );
                            crate::finestra::registro::registra(
                                &format!("{base}.3.2.{}", if single { 2 } else { 3 }),
                                rett_scegli,
                            );
                        }
                        if ui
                            .interact(
                                rett_scegli,
                                ui.id().with("scegli-uscita"),
                                egui::Sense::click(),
                            )
                            .clicked()
                        {
                            self.scegli_uscita();
                        }
                        crate::finestra::registro::registra(
                            &format!("{base}.3"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_destinazione),
                                egui::vec2(largo, 65.0),
                            ),
                        );
                        // The Existing files group (census 2.2.4):
                        // the caption at +304, two 33-tall rows.
                        let y_esistenti = origine.y + if single { 283.0 } else { 304.0 };
                        let gallea_esistenti = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.existing_title().to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        ui.painter().galley(
                            egui::pos2(
                                origine.x,
                                y_esistenti + 7.5 - gallea_esistenti.size().y / 2.0,
                            ),
                            gallea_esistenti,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{base}.4.1"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_esistenti),
                                egui::vec2(72.52, 15.0),
                            ),
                        );
                        // §8.1: the clear flag refuses next to the
                        // documents AND when the destination holds
                        // one of the sources (the bin would eat them).
                        let accanto = match &self.preferenze.destination {
                            Destinazione::StessaCartella => true,
                            Destinazione::Cartella(cartella) => {
                                self.session.contiene_un_input(cartella)
                            }
                        };
                        let righe_flag = [
                            (
                                &format!("{base}.4.2"),
                                self.tr.existing_overwrite(),
                                self.tr.existing_overwrite_desc(),
                                !self.salta_esistenti,
                                true,
                            ),
                            (
                                &format!("{base}.4.3"),
                                self.tr.existing_clear(),
                                self.tr.existing_clear_desc(),
                                self.pulisce_destinazione,
                                !accanto,
                            ),
                        ];
                        for (i, (id_riga, titolo, descrizione, acceso, abilitata)) in
                            righe_flag.iter().enumerate()
                        {
                            let y_riga =
                                y_esistenti + 25.0 + i as f32 * if single { 60.0 } else { 45.0 };
                            let rett_riga = egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_riga),
                                egui::vec2(largo, if single { 48.0 } else { 33.0 }),
                            );
                            let mut acceso = *acceso;
                            let risposta_riga = ui.interact(
                                rett_riga,
                                ui.id().with("flag").with(i),
                                if *abilitata {
                                    egui::Sense::click()
                                } else {
                                    egui::Sense::hover()
                                },
                            );
                            if risposta_riga.clicked() {
                                acceso = !acceso;
                                if i == 0 {
                                    self.imposta_salta_esistenti(!acceso);
                                } else {
                                    self.imposta_svuota_destinazione(acceso);
                                }
                            }
                            let pittore = ui.painter();
                            let rett_casella = egui::Rect::from_min_size(
                                egui::pos2(rett_riga.left(), rett_riga.top() + 1.0),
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
                                    } else if *abilitata {
                                        self.token.strong
                                    } else {
                                        self.token.border
                                    },
                                ),
                                egui::StrokeKind::Inside,
                            );
                            if acceso {
                                tratto::spunta(
                                    pittore,
                                    egui::Rect::from_center_size(
                                        rett_casella.center(),
                                        egui::vec2(10.0, 10.0),
                                    ),
                                    self.token.on_accent,
                                );
                            }
                            let colore_titolo = if *abilitata {
                                self.token.text
                            } else {
                                self.token.faint
                            };
                            let gallea_titolo = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    titolo.to_string(),
                                    egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                    colore_titolo,
                                )
                            });
                            pittore.galley(
                                egui::pos2(
                                    rett_riga.left() + 28.0,
                                    rett_riga.top() + 8.0 - gallea_titolo.size().y / 2.0,
                                ),
                                gallea_titolo,
                                colore_titolo,
                            );
                            // When the clear flag refuses, the note
                            // REPLACES the description (light-07):
                            // the info circle beside the muted word.
                            let nota = if i == 1 && accanto {
                                self.tr.existing_clear_disabled()
                            } else {
                                descrizione
                            };
                            let gallea_desc = ui.fonts(|fonti| {
                                fonti.layout(
                                    nota.to_string(),
                                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                    self.token.muted,
                                    (largo - 28.0).max(40.0),
                                )
                            });
                            pittore.galley(
                                egui::pos2(rett_riga.left() + 28.0, rett_riga.top() + 18.0),
                                gallea_desc,
                                self.token.muted,
                            );
                            crate::finestra::registro::registra(id_riga, rett_riga);
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.1"),
                                rett_casella,
                            );
                            // The text group boxes are the law
                            // (census: 243.23 and 245.34).
                            let largo_testi = if single {
                                234.36
                            } else if id_riga.ends_with("4.2") {
                                243.23
                            } else {
                                245.34
                            };
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2"),
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_riga.left() + 28.0, rett_riga.top()),
                                    egui::vec2(largo_testi, if single { 48.0 } else { 33.0 }),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2.1"),
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_riga.left() + 28.0, rett_riga.top()),
                                    egui::vec2(largo_testi, 16.0),
                                ),
                            );
                            crate::finestra::registro::registra(
                                &format!("{id_riga}.2.2"),
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_riga.left() + 28.0, rett_riga.top() + 18.0),
                                    egui::vec2(largo_testi, if single { 30.0 } else { 15.0 }),
                                ),
                            );
                        }
                        crate::finestra::registro::registra(
                            &format!("{base}.4"),
                            egui::Rect::from_min_size(
                                egui::pos2(origine.x, y_esistenti),
                                egui::vec2(largo, if single { 133.0 } else { 103.0 }),
                            ),
                        );
                        // The card stretches to the bottom of its
                        // box (the census 2.2 reads the full panel
                        // height): the fill leaves the inner margin
                        // and the stroke, or the content would
                        // overflow and wake the scrollbar.
                        let fondo = rett_pannello.bottom() - if single { 20.0 } else { 23.0 };
                        let gia = ui.cursor().top();
                        if fondo.is_finite() && fondo > gia && fondo - gia < 5000.0 {
                            ui.allocate_exact_size(
                                egui::vec2(0.0, fondo - gia),
                                egui::Sense::hover(),
                            );
                        }
                    });
                crate::finestra::registro::registra(base, risposta_carta.response.rect);
            });
    }
}

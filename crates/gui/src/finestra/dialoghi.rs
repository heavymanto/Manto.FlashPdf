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

//! The modal dialogs: the clear-destination confirm and the Recycle Bin move (§8.2/§8.3).

use super::*;

impl Finestra {
    /// The pending confirmation modal (§8.2/§8.3).
    pub(super) fn dialogo_conferma(&mut self, ctx: &Context) {
        // The pending confirmation (§8.2/§8.3): a centered card over
        // a dimmed screen. Esc speaks as Cancel; there is no "do not
        // ask again" - the modal comes back every time (§8.2).
        if self.conferma.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.conferma = None;
            } else {
                // The veil over the whole screen (census 4).
                let schermo = ctx.screen_rect();
                egui::Area::new(egui::Id::new("velario"))
                    .order(egui::Order::Middle)
                    .fixed_pos(schermo.min)
                    .interactable(true)
                    .show(ctx, |ui| {
                        let (rett, _) =
                            ui.allocate_exact_size(schermo.size(), egui::Sense::click());
                        ui.painter().rect_filled(
                            rett,
                            0.0,
                            Color32::from_rgba_unmultiplied(21, 23, 28, 115),
                        );
                        crate::finestra::registro::registra("4", rett);
                    });
                // The classic window (C4, CLAUDE 14:17): 480 wide,
                // radius 12, NO padding - the header, the body and
                // the footer own their chrome. The SAME egui id the
                // moving modal speaks (the user's review, 01/12/2026:
                // the confirm closed and the moving one was BORN a
                // second later, bigger - one window must MORPH); the
                // anchor carries the header drag.
                let risposta_dialogo = egui::Window::new("conferma")
                    .title_bar(false)
                    .collapsible(false)
                    .resizable(false)
                    .min_width(480.0)
                    .anchor(
                        egui::Align2::CENTER_CENTER,
                        [self.trascina_modale.x, self.trascina_modale.y],
                    )
                    .frame(
                        egui::Frame::NONE
                            .fill(self.token.card)
                            .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                            .corner_radius(12.0)
                            .shadow(egui::Shadow {
                                offset: [0, 10],
                                blur: 40,
                                spread: 0,
                                color: Color32::from_rgba_unmultiplied(16, 24, 40, 71),
                            })
                            .inner_margin(egui::Margin::same(0)),
                    )
                    .show(ctx, |ui| match self.conferma.clone() {
                        Some(Conferma::ChiarisciDestinazione { cartella }) => {
                            // The classic window (C4, CLAUDE 14:17):
                            // 480x287 - the SAME height the moving
                            // phase speaks (the user's note, 01/12
                            // 2026: the confirm at 246 grew to 287
                            // when the progress line arrived - «si
                            // allarga, brutto»). The body reserves
                            // the progress strip empty: the morph
                            // swaps the content, the window never
                            // moves. (Census 03 measured 246/134 -
                            // five ids ride TOLLERATI until the
                            // regeneration.)
                            ui.set_min_width(478.0);
                            ui.set_max_width(478.0);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let rett_testata = self.testata_finestra_classica(
                                ui,
                                tratto::cestino,
                                self.token.warn,
                                self.tr.confirm_clear_title(),
                                true,
                            );
                            self.trascina_da_testata(ui, rett_testata);
                            // The body (census 4.1.2 at 175 - the
                            // loader height): the text and the path
                            // box keep their 03 seats, the strip at
                            // +128 waits empty for the progress.
                            let contati = pdf_primo_livello(&cartella).len();
                            let corpo_top = rett_testata.bottom();
                            let (_ritt, _) = ui.allocate_exact_size(
                                egui::vec2(478.0, 175.0),
                                egui::Sense::hover(),
                            );
                            {
                                // The galleys first (the helpers borrow
                                // the ui mutably - the painter comes
                                // after).
                                let mut corpo = egui::text::LayoutJob {
                                    wrap: egui::text::TextWrapping::wrap_at_width(438.0),
                                    ..Default::default()
                                };
                                corpo.append(
                                    &self.tr.confirm_clear_lead(contati),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Name("Inter-Bold".into()),
                                        ),
                                        color: self.token.text,
                                        ..Default::default()
                                    },
                                );
                                corpo.append(
                                    self.tr.confirm_clear_tail(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Proportional,
                                        ),
                                        color: self.token.muted,
                                        ..Default::default()
                                    },
                                );
                                let gallea_corpo = ui.fonts(|fonti| fonti.layout_job(corpo));
                                let gallea_percorso = galley_con_puntini_in_mezzo(
                                    ui,
                                    cartella.to_string_lossy().into_owned(),
                                    egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                    self.token.text,
                                    144.5,
                                );
                                let pittore = ui.painter();
                                pittore.galley(
                                    egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                    gallea_corpo,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left(), corpo_top),
                                        egui::vec2(478.0, 175.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                        egui::vec2(438.0, 42.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 22.0),
                                        egui::vec2(87.39, 17.0),
                                    ),
                                );
                                // The path box (census 4.1.2.2): field,
                                // radius 8, the folder icon and the
                                // mono path.
                                let rett_box = egui::Rect::from_min_size(
                                    egui::pos2(rett_testata.left() + 20.0, corpo_top + 76.0),
                                    egui::vec2(438.0, 38.0),
                                );
                                pittore.rect_filled(rett_box, 8.0, self.token.field);
                                pittore.rect_stroke(
                                    rett_box,
                                    8.0,
                                    egui::Stroke::new(1.0_f32, self.token.border),
                                    egui::StrokeKind::Inside,
                                );
                                let rett_cartella = egui::Rect::from_min_size(
                                    egui::pos2(rett_box.left() + 13.0, rett_box.top() + 11.0),
                                    egui::vec2(16.0, 16.0),
                                );
                                tratto::cartella(pittore, rett_cartella, self.token.muted);
                                pittore.galley(
                                    egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                                    gallea_percorso,
                                    self.token.text,
                                );
                                crate::finestra::registro::registra("4.1.2.2", rett_box);
                                crate::finestra::registro::registra("4.1.2.2.1", rett_cartella);
                                crate::finestra::registro::registra(
                                    "4.1.2.2.2",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                                        egui::vec2(144.5, 14.0),
                                    ),
                                );
                            }
                            // The footer: Cancel and Clear and convert
                            // (at the loader seat - corpo 175).
                            let rett_piede = self.piede_finestra_classica(ui, corpo_top + 175.0);
                            let risposta_resta = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 216.58, rett_piede.top() + 13.0),
                                    egui::vec2(83.03, 40.0),
                                ),
                                self.tr.cancel(),
                                self.token.card,
                                self.token.text,
                                Some(egui::Stroke::new(1.0_f32, self.token.border)),
                                true,
                                "4.1.3.1",
                            );
                            if risposta_resta.clicked() {
                                self.annulla_conferma();
                            }
                            let risposta_via = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 309.61, rett_piede.top() + 13.0),
                                    egui::vec2(152.39, 40.0),
                                ),
                                self.tr.confirm_clear_ok(),
                                self.token.danger,
                                self.token.on_accent,
                                None,
                                true,
                                "4.1.3.2",
                            );
                            if risposta_via.clicked() {
                                self.conferma_svuotamento(ctx);
                            }
                        }
                        Some(Conferma::SvuotaLista { documenti }) => {
                            // The classic window (C4): 480x194 - the
                            // header with the list-x icon in accent,
                            // the text-only body with the bold
                            // reassurance, the footer.
                            ui.set_min_width(478.0);
                            ui.set_max_width(478.0);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let rett_testata = self.testata_finestra_classica(
                                ui,
                                tratto::elenco_x,
                                self.token.accent,
                                &self.tr.confirm_remove_title(documenti),
                                true,
                            );
                            self.trascina_da_testata(ui, rett_testata);
                            // The body (census 4.1.2): the text alone.
                            let corpo_top = rett_testata.bottom();
                            let (_ritt, _) = ui
                                .allocate_exact_size(egui::vec2(478.0, 82.0), egui::Sense::hover());
                            {
                                let mut corpo = egui::text::LayoutJob {
                                    wrap: egui::text::TextWrapping::wrap_at_width(438.0),
                                    ..Default::default()
                                };
                                corpo.append(
                                    self.tr.confirm_remove_lead(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Proportional,
                                        ),
                                        color: self.token.muted,
                                        ..Default::default()
                                    },
                                );
                                corpo.append(
                                    self.tr.confirm_remove_bold(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Name("Inter-Bold".into()),
                                        ),
                                        color: self.token.text,
                                        ..Default::default()
                                    },
                                );
                                corpo.append(
                                    self.tr.confirm_remove_tail(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Proportional,
                                        ),
                                        color: self.token.muted,
                                        ..Default::default()
                                    },
                                );
                                let gallea_corpo = ui.fonts(|fonti| fonti.layout_job(corpo));
                                ui.painter().galley(
                                    egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                    gallea_corpo,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                        egui::vec2(438.0, 42.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 22.0),
                                        egui::vec2(436.77, 38.0),
                                    ),
                                );
                            }
                            // The footer: Cancel and Remove from list.
                            let rett_piede = self.piede_finestra_classica(ui, corpo_top + 82.0);
                            let risposta_resta = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 223.78, rett_piede.top() + 13.0),
                                    egui::vec2(83.03, 40.0),
                                ),
                                self.tr.cancel(),
                                self.token.card,
                                self.token.text,
                                Some(egui::Stroke::new(1.0_f32, self.token.border)),
                                true,
                                "4.1.3.1",
                            );
                            if risposta_resta.clicked() {
                                self.annulla_conferma();
                            }
                            let risposta_via = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 316.81, rett_piede.top() + 13.0),
                                    egui::vec2(145.19, 40.0),
                                ),
                                self.tr.confirm_remove_go(),
                                self.token.accent,
                                self.token.on_accent,
                                None,
                                true,
                                "4.1.3.2",
                            );
                            if risposta_via.clicked() {
                                self.conferma_rimozione_lista();
                            }
                        }
                        None => {}
                    });
                // The census dialog box (4.1): the window response.
                if let Some(risposta) = risposta_dialogo {
                    crate::finestra::registro::registra("4.1", risposta.response.rect);
                }
            }
        }
    }

    /// The Recycle Bin move in progress (§8.2, mockup 10).
    pub(super) fn dialogo_spostamento(&mut self, ctx: &Context) {
        // The moving modal (census 10, the C4 classic window): the
        // §8.2 word was spoken - the PDFs leave on their OWN thread
        // and the dialog shows the progress. Cancel is DISABLED, Esc
        // does nothing, the dialog closes by itself at the end and
        // the run starts. The window speaks the SAME egui id and the
        // SAME veil as the confirm that spoke the word: one classic
        // window that MORPHS from the ask to the progress (the
        // user's review, 01/12/2026: two windows - the first closed,
        // a dark second, then a BIGGER one reborn - «molto brutto»).
        let spostamento_attivo = self
            .spostamento
            .as_ref()
            .map(|spostamento| (spostamento.fatti, spostamento.totale));
        if let Some((fatti, totale)) = spostamento_attivo {
            // The veil over the whole screen (the same law - and the
            // same AREA - of the confirmations).
            let schermo = ctx.screen_rect();
            egui::Area::new(egui::Id::new("velario"))
                .order(egui::Order::Middle)
                .fixed_pos(schermo.min)
                .interactable(true)
                .show(ctx, |ui| {
                    let (rett, _) = ui.allocate_exact_size(schermo.size(), egui::Sense::click());
                    ui.painter().rect_filled(
                        rett,
                        0.0,
                        Color32::from_rgba_unmultiplied(21, 23, 28, 115),
                    );
                    crate::finestra::registro::registra("4", rett);
                });
            let risposta_dialogo = egui::Window::new("conferma")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .min_width(480.0)
                .anchor(
                    egui::Align2::CENTER_CENTER,
                    [self.trascina_modale.x, self.trascina_modale.y],
                )
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.card)
                        .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                        .corner_radius(12.0)
                        .shadow(egui::Shadow {
                            offset: [0, 10],
                            blur: 40,
                            spread: 0,
                            color: Color32::from_rgba_unmultiplied(16, 24, 40, 71),
                        })
                        .inner_margin(egui::Margin::same(0)),
                )
                .show(ctx, |ui| {
                    // The classic window (C4): 480x287 - the header
                    // with the bin, the body with the count, the path
                    // and the progress, the footer with the busy
                    // doors.
                    ui.set_min_width(478.0);
                    ui.set_max_width(478.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let rett_testata = self.testata_finestra_classica(
                        ui,
                        tratto::cestino,
                        self.token.warn,
                        self.tr.confirm_clear_title(),
                        false,
                    );
                    self.trascina_da_testata(ui, rett_testata);
                    // The body (census 4.1.2): 175 tall.
                    let corpo_top = rett_testata.bottom();
                    let (_ritt, _) =
                        ui.allocate_exact_size(egui::vec2(478.0, 175.0), egui::Sense::hover());
                    let destinazione = match &self.preferenze.destination {
                        Destinazione::StessaCartella => String::new(),
                        Destinazione::Cartella(dir) => dir.to_string_lossy().into_owned(),
                    };
                    {
                        // The galleys first (the helpers borrow the ui
                        // mutably - the painter comes after).
                        // The count text (4.1.2.1) with the bold lead.
                        let mut corpo = egui::text::LayoutJob {
                            wrap: egui::text::TextWrapping::wrap_at_width(438.0),
                            ..Default::default()
                        };
                        corpo.append(
                            &self.tr.confirm_clear_lead(totale),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(
                                    14.0,
                                    egui::FontFamily::Name("Inter-Bold".into()),
                                ),
                                color: self.token.text,
                                ..Default::default()
                            },
                        );
                        corpo.append(
                            self.tr.confirm_clear_tail(),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                color: self.token.muted,
                                ..Default::default()
                            },
                        );
                        let gallea_corpo = ui.fonts(|fonti| fonti.layout_job(corpo));
                        let gallea_percorso = galley_con_puntini_in_mezzo(
                            ui,
                            destinazione.clone(),
                            egui::FontId::new(12.0, egui::FontFamily::Monospace),
                            self.token.text,
                            144.5,
                        );
                        let pittore = ui.painter();
                        pittore.galley(
                            egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                            gallea_corpo,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            "4.1.2",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left(), corpo_top),
                                egui::vec2(478.0, 175.0),
                            ),
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.1",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                egui::vec2(438.0, 42.0),
                            ),
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.1.1",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 20.0, corpo_top + 22.0),
                                egui::vec2(87.39, 17.0),
                            ),
                        );
                        // The path box (4.1.2.2).
                        let rett_box = egui::Rect::from_min_size(
                            egui::pos2(rett_testata.left() + 20.0, corpo_top + 76.0),
                            egui::vec2(438.0, 38.0),
                        );
                        pittore.rect_filled(rett_box, 8.0, self.token.field);
                        pittore.rect_stroke(
                            rett_box,
                            8.0,
                            egui::Stroke::new(1.0_f32, self.token.border),
                            egui::StrokeKind::Inside,
                        );
                        let rett_cartella = egui::Rect::from_min_size(
                            egui::pos2(rett_box.left() + 13.0, rett_box.top() + 11.0),
                            egui::vec2(16.0, 16.0),
                        );
                        tratto::cartella(pittore, rett_cartella, self.token.muted);
                        pittore.galley(
                            egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                            gallea_percorso,
                            self.token.text,
                        );
                        crate::finestra::registro::registra("4.1.2.2", rett_box);
                        crate::finestra::registro::registra("4.1.2.2.1", rett_cartella);
                        crate::finestra::registro::registra(
                            "4.1.2.2.2",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                                egui::vec2(144.5, 14.0),
                            ),
                        );
                        // The progress (4.1.2.3): the danger bar and
                        // the line with the mono counts.
                        let rett_binario = egui::Rect::from_min_size(
                            egui::pos2(rett_testata.left() + 20.0, corpo_top + 128.0),
                            egui::vec2(438.0, 6.0),
                        );
                        pittore.rect_filled(rett_binario, 6.0, self.token.track);
                        let frazione = if totale == 0 {
                            0.0
                        } else {
                            fatti as f32 / totale as f32
                        };
                        let rett_riempimento = egui::Rect::from_min_size(
                            rett_binario.min,
                            egui::vec2((rett_binario.width() * frazione).max(2.0), 6.0),
                        );
                        pittore.rect_filled(rett_riempimento, 6.0, self.token.danger);
                        crate::finestra::registro::registra(
                            "4.1.2.3",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 20.0, corpo_top + 128.0),
                                egui::vec2(438.0, 27.0),
                            ),
                        );
                        crate::finestra::registro::registra("4.1.2.3.1", rett_binario);
                        crate::finestra::registro::registra("4.1.2.3.1.1", rett_riempimento);
                        // The progress line: mono counts and muted
                        // words, laid by hand so the count boxes land
                        // their census seats.
                        let riga = egui::pos2(rett_testata.left() + 20.0, corpo_top + 140.0);
                        let testo_fatti = crate::texts::migliaia(fatti);
                        let testo_totale = crate::texts::migliaia(totale);
                        let gallea_fatti = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                testo_fatti.clone(),
                                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                self.token.text,
                            )
                        });
                        let gallea_di = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                " of ".to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        let gallea_totale = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                testo_totale.clone(),
                                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                self.token.text,
                            )
                        });
                        let gallea_coda = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                format!(" moved \u{B7} {}", self.tr.moving_esc_note()),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        let largo_fatti = gallea_fatti.size().x;
                        let largo_di = gallea_di.size().x;
                        let largo_totale = gallea_totale.size().x;
                        pittore.galley(
                            egui::pos2(riga.x, riga.y + 1.0),
                            gallea_fatti,
                            self.token.text,
                        );
                        pittore.galley(
                            egui::pos2(riga.x + largo_fatti, riga.y + 1.0),
                            gallea_di,
                            self.token.muted,
                        );
                        pittore.galley(
                            egui::pos2(riga.x + largo_fatti + largo_di, riga.y + 1.0),
                            gallea_totale,
                            self.token.text,
                        );
                        pittore.galley(
                            egui::pos2(
                                riga.x + largo_fatti + largo_di + largo_totale,
                                riga.y + 1.0,
                            ),
                            gallea_coda,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.3.2",
                            egui::Rect::from_min_size(riga, egui::vec2(438.0, 15.0)),
                        );
                        let passo = 7.23_f32;
                        crate::finestra::registro::registra(
                            "4.1.2.3.2.1",
                            egui::Rect::from_min_size(
                                egui::pos2(riga.x, riga.y + 1.0),
                                egui::vec2(testo_fatti.chars().count() as f32 * passo, 14.0),
                            ),
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.3.2.2",
                            egui::Rect::from_min_size(
                                egui::pos2(riga.x + largo_fatti + largo_di, riga.y + 1.0),
                                egui::vec2(testo_totale.chars().count() as f32 * passo, 14.0),
                            ),
                        );
                    }
                    // The footer: Cancel DISABLED, the busy danger
                    // primary with the spinner.
                    let rett_piede = self.piede_finestra_classica(ui, corpo_top + 175.0);
                    let _risposta_cancel = self.porta_finestra_classica(
                        ui,
                        egui::Rect::from_min_size(
                            egui::pos2(rett_piede.left() + 152.63, rett_piede.top() + 13.0),
                            egui::vec2(81.03, 40.0),
                        ),
                        self.tr.cancel(),
                        self.token.field,
                        self.token.faint,
                        Some(egui::Stroke::new(1.0_f32, self.token.border)),
                        false,
                        "4.1.3.1",
                    );
                    let rett_primaria = egui::Rect::from_min_size(
                        egui::pos2(rett_piede.left() + 243.66, rett_piede.top() + 13.0),
                        egui::vec2(218.34, 40.0),
                    );
                    {
                        let pittore = ui.painter();
                        pittore.rect_filled(rett_primaria, 8.0, self.token.danger);
                        let gallea_primaria = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.moving_title().to_owned(),
                                egui::FontId::new(
                                    14.0,
                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                ),
                                self.token.on_accent,
                            )
                        });
                        // The spinner rides BEFORE the word (census
                        // 4.1.3.2.1 at +16 of the door).
                        ui.ctx().request_repaint();
                        let centro_spin =
                            egui::pos2(rett_primaria.left() + 16.0 + 8.0, rett_primaria.center().y);
                        let istante = ui.ctx().input(|i| i.time) as f32;
                        let inizio = istante * 4.0;
                        let mut precedente: Option<egui::Pos2> = None;
                        for k in 0..=10 {
                            let angolo = inizio + (k as f32 / 10.0) * 4.4;
                            let punto = egui::pos2(
                                centro_spin.x + angolo.cos() * 7.0,
                                centro_spin.y + angolo.sin() * 7.0,
                            );
                            if let Some(prima) = precedente {
                                pittore.line_segment(
                                    [prima, punto],
                                    egui::Stroke::new(2.6_f32, self.token.on_accent),
                                );
                            }
                            precedente = Some(punto);
                        }
                        pittore.galley(
                            egui::pos2(
                                rett_primaria.left() + 16.0 + 16.0 + 6.0,
                                rett_primaria.center().y - gallea_primaria.size().y / 2.0,
                            ),
                            gallea_primaria,
                            self.token.on_accent,
                        );
                        crate::finestra::registro::registra("4.1.3.2", rett_primaria);
                        crate::finestra::registro::registra(
                            "4.1.3.2.1",
                            egui::Rect::from_center_size(
                                egui::pos2(
                                    rett_primaria.left() + 16.0 + 8.0,
                                    rett_primaria.center().y,
                                ),
                                egui::vec2(16.0, 16.0),
                            ),
                        );
                    }
                });
            if let Some(risposta) = risposta_dialogo {
                crate::finestra::registro::registra("4.1", risposta.response.rect);
            }
        } // The About popover (§9.3): anchored under the logo, closed
    }
}

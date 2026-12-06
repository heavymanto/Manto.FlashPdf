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

//! Wizard step 1: the drop zone.

use super::*;

impl Finestra {
    /// The drop zone (§5.1): one dashed card between the bars - the
    /// document icon in its accent square, the title, the
    /// invitation, the two doors and the subfolders checkbox.
    /// Dropping anywhere in the window adds (the channel of `giro`).
    pub(super) fn zona_del_drop(&mut self, ui: &mut egui::Ui) {
        let disponibile = ui.available_size();
        let risposta = egui::Frame::NONE
            .fill(self.token.card)
            .corner_radius(20.0)
            .inner_margin(egui::Margin::same(24))
            .show(ui, |ui| {
                // The pure vertical rhythm: add_space SUMS with
                // item_spacing (12) - every census gap (22/10/22/22)
                // would ride 12 lower without this zero.
                ui.spacing_mut().item_spacing.y = 0.0;
                // The census 01 ("2"): the card IS the whole available
                // rect (x 24, w 1232, y 77, h 626) - the 24 px inner
                // margin subtracts from the min size so the FRAME
                // lands exactly on the edges.
                ui.set_min_size(egui::vec2(
                    (disponibile.x - 48.0).max(200.0),
                    (disponibile.y - 48.0).max(200.0),
                ));
                ui.vertical_centered(|ui| {
                    // The census: the content block (square 96 + 22 +
                    // title 39 + 10 + paragraph 48 + 22 + doors 46 +
                    // 22 + checkbox 16 = 321) rides VERTICALLY
                    // CENTERED in the card (the square reads y 229.5
                    // of 77..703).
                    let scorta = ((disponibile.y - 48.0 - 321.0) / 2.0).max(16.0);
                    ui.add_space(scorta);
                    // The document icon in its 96 px accent-soft
                    // square (mockup: radius 26): painted by hand -
                    // `centered_and_justified` would claim the whole
                    // panel and push the rest under the fold.
                    let (quadrato, _) =
                        ui.allocate_exact_size(egui::vec2(96.0, 96.0), egui::Sense::hover());
                    crate::finestra::registro::registra("2.1", quadrato);
                    let pittore = ui.painter();
                    pittore.rect_filled(quadrato, 26.0, self.token.accent_soft);
                    tratto::documento(
                        pittore,
                        egui::Rect::from_center_size(quadrato.center(), egui::vec2(44.0, 44.0)),
                        self.token.accent,
                    );
                    crate::finestra::registro::registra(
                        "2.1.1",
                        egui::Rect::from_center_size(quadrato.center(), egui::vec2(44.0, 44.0)),
                    );
                    ui.add_space(22.0);
                    // The title (census 2.2.1: the BOX is 520 wide,
                    // the word centers in it, 39 tall).
                    let gallea_titolo = galley_semplice(
                        ui,
                        self.tr.drop_title().to_owned(),
                        egui::FontId::new(32.0, egui::FontFamily::Name("Inter-Bold".into())),
                        self.token.text,
                    );
                    let (rett_titolo, _) = ui.allocate_exact_size(
                        egui::vec2(520.0, gallea_titolo.size().y),
                        egui::Sense::hover(),
                    );
                    ui.painter().galley(
                        egui::pos2(
                            rett_titolo.left() + (520.0 - gallea_titolo.size().x) / 2.0,
                            rett_titolo.top(),
                        ),
                        gallea_titolo,
                        self.token.text,
                    );
                    crate::finestra::registro::registra("2.2.1", rett_titolo);
                    ui.add_space(10.0);
                    // The paragraph (census 2.2.2: wrapped at 520, the
                    // box 48 tall - two lines of 16).
                    let gallea_paragrafo = ui.fonts(|fonti| {
                        fonti.layout(
                            self.tr.drop_subtitle().to_owned(),
                            egui::FontId::new(16.0, egui::FontFamily::Proportional),
                            self.token.muted,
                            520.0,
                        )
                    });
                    let (rett_paragrafo, _) =
                        ui.allocate_exact_size(egui::vec2(520.0, 48.0), egui::Sense::hover());
                    ui.painter().galley(
                        egui::pos2(
                            rett_paragrafo.left() + (520.0 - gallea_paragrafo.size().x) / 2.0,
                            rett_paragrafo.center().y - gallea_paragrafo.size().y / 2.0,
                        ),
                        gallea_paragrafo,
                        self.token.muted,
                    );
                    crate::finestra::registro::registra("2.2.2", rett_paragrafo);
                    crate::finestra::registro::registra(
                        "2.2",
                        egui::Rect::from_min_max(
                            rett_titolo.left_top(),
                            rett_paragrafo.right_bottom(),
                        ),
                    );
                    ui.add_space(22.0);
                    // The doors (R5: `Porta` by rules - 46 tall,
                    // pad 20 (+1 on the bordered one), the 16 px icon
                    // at a gap of 8, the 14/600 label, 10 between),
                    // centered as a group.
                    let porta_doc = Porta {
                        forte: true,
                        sinistra: Some(tratto::documento_piu),
                        lato_icona: 16.0,
                        gap_sinistra: 8.0,
                        pad: 20.0,
                        altezza: 46.0,
                        ..Porta::barra(
                            "2.3.1",
                            self.tr.add_files(),
                            self.token.accent,
                            self.token.on_accent,
                        )
                    };
                    let porta_cart = Porta {
                        id: "2.3.2",
                        testo: self.tr.add_folder(),
                        sinistra: Some(tratto::cartella_piu),
                        pad: 21.0,
                        fondo: self.token.card,
                        bordo: Some(self.token.strong),
                        colore: self.token.text,
                        ..porta_doc
                    };
                    let largo = self.misura_porta(ui, &porta_doc)
                        + 10.0
                        + self.misura_porta(ui, &porta_cart);
                    let (rett_porte, _) =
                        ui.allocate_exact_size(egui::vec2(largo, 46.0), egui::Sense::hover());
                    let (doc, cart) = ui
                        .scope_builder(
                            egui::UiBuilder::new()
                                .max_rect(rett_porte)
                                .layout(egui::Layout::left_to_right(egui::Align::Center)),
                            |ui| {
                                ui.spacing_mut().item_spacing.x = 10.0;
                                (self.porta(ui, porta_doc), self.porta(ui, porta_cart))
                            },
                        )
                        .inner;
                    if doc.clicked() {
                        self.aggiungi_file();
                    }
                    if cart.clicked() {
                        self.aggiungi_cartella();
                    }
                    crate::finestra::registro::registra("2.3", rett_porte);
                    ui.add_space(22.0);
                    // The subfolders checkbox (census 2.4): the
                    // labelled-checkbox law, the same as the toolbar
                    // flag (CLAUDE's TOLLERATO closure, 7 dic) - box
                    // 16, gap 8, the label Inter 400 13 muted (the
                    // census text attaches at +24). The old local
                    // compensation (12.5 px at a gap of 20 landing
                    // the census width) is dead: the door law
                    // re-measures the label with our galley.
                    let gallea = galley_semplice(
                        ui,
                        self.tr.include_subfolders().to_owned(),
                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                        self.token.muted,
                    );
                    let largo_riga = 16.0 + 8.0 + gallea.size().x;
                    let (rett_riga, risposta_riga) =
                        ui.allocate_exact_size(egui::vec2(largo_riga, 16.0), egui::Sense::click());
                    let r_box =
                        egui::Rect::from_min_size(rett_riga.left_top(), egui::vec2(16.0, 16.0));
                    let pittore = ui.painter();
                    pittore.rect_filled(
                        r_box,
                        4.0,
                        if self.preferenze.subfolders {
                            self.token.accent
                        } else {
                            self.token.field
                        },
                    );
                    pittore.rect_stroke(
                        r_box,
                        4.0,
                        egui::Stroke::new(1.0_f32, self.token.border),
                        egui::StrokeKind::Inside,
                    );
                    if self.preferenze.subfolders {
                        tratto::spunta(
                            pittore,
                            egui::Rect::from_center_size(r_box.center(), egui::vec2(10.0, 10.0)),
                            self.token.on_accent,
                        );
                    }
                    pittore.testo_centrato_v(
                        rett_riga.left() + 24.0,
                        rett_riga,
                        gallea,
                        self.token.muted,
                    );
                    if risposta_riga.clicked() {
                        self.imposta_ricorsivo(!self.preferenze.subfolders);
                        self.applica_opzioni();
                    }
                    crate::finestra::registro::registra("2.4", rett_riga);
                    crate::finestra::registro::registra("2.4.1", r_box);
                });
            });
        // The dashed border (§5.1: "bordo tratteggiato 2px strong"):
        // egui strokes no dash of its own, the painter walks the
        // perimeter of the card.
        bordo_tratteggiato(
            ui.painter(),
            risposta.response.rect,
            self.token.strong,
            2.0_f32,
        );
        crate::finestra::registro::registra("2", risposta.response.rect);
    }
}

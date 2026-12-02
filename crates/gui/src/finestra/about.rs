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

//! The About popover (§9.3).

use super::*;

impl Finestra {
    /// The About popover anchored under the logo (§9.3).
    pub(super) fn popover_about(&mut self, ctx: &Context, rett_logo: egui::Rect) {
        // by a click outside or Esc - it replaces the info door of
        // the retired Settings popup. THE BUG the user caught (28 nov
        // 2026, "non c'è modo di chiuderlo"): an interactive Area's
        // layer spans the WHOLE screen, so wants_pointer_input() was
        // always true and the click-outside never fired. The close
        // now reads the REAL rect of the popover (and the logo, whose
        // click toggles).
        if self.about_aperto {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.about_aperto = false;
            } else {
                let risposta_area = egui::Area::new(egui::Id::new("about"))
                    .order(egui::Order::Middle)
                    .fixed_pos(egui::pos2(10.0, 58.0))
                    .constrain(true)
                    .show(ctx, |ui| {
                        // The census popover (light-08, 4): 360x270 at
                        // (10,58), radius 14, 22 of padding - content
                        // 314 wide, every row PINNED.
                        let risposta_popover = egui::Frame::NONE
                            .fill(self.token.card)
                            .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                            .corner_radius(14.0)
                            .inner_margin(egui::Margin::same(22))
                            .shadow(egui::Shadow {
                                offset: [0, 12],
                                blur: 32,
                                spread: 0,
                                color: Color32::from_rgba_unmultiplied(16, 24, 40, 36),
                            })
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                ui.set_width(314.0);
                                let origine = ui.cursor().min;
                                // The header (census 4.1): the 40 px
                                // logo square, the name and the
                                // version 12 px below it.
                                {
                                    let _ = ui.allocate_exact_size(
                                        egui::vec2(314.0, 40.0),
                                        egui::Sense::hover(),
                                    );
                                    let rett_quadrato = egui::Rect::from_min_size(
                                        origine,
                                        egui::vec2(40.0, 40.0),
                                    );
                                    let pittore = ui.painter();
                                    pittore.rect_filled(
                                        rett_quadrato,
                                        11.0,
                                        self.token.accent,
                                    );
                                    tratto::fulmine(
                                        pittore,
                                        egui::Rect::from_center_size(
                                            rett_quadrato.center(),
                                            egui::vec2(20.0, 20.0),
                                        ),
                                        self.token.on_accent,
                                    );
                                    let gallea_nome = ui.fonts(|fonti| {
                                        fonti.layout_no_wrap(
                                            crate::texts::app_name().to_owned(),
                                            egui::FontId::new(
                                                16.0,
                                                egui::FontFamily::Name("Inter-Bold".into()),
                                            ),
                                            self.token.text,
                                        )
                                    });
                                    pittore.galley(
                                        egui::pos2(
                                            origine.x + 52.0,
                                            origine.y + 2.0 + 10.0 - gallea_nome.size().y / 2.0,
                                        ),
                                        gallea_nome,
                                        self.token.text,
                                    );
                                    let gallea_versione = ui.fonts(|fonti| {
                                        fonti.layout_no_wrap(
                                            self.tr
                                                .about_version(env!("CARGO_PKG_VERSION")),
                                            egui::FontId::new(
                                                12.0,
                                                egui::FontFamily::Monospace,
                                            ),
                                            self.token.muted,
                                        )
                                    });
                                    pittore.galley(
                                        egui::pos2(
                                            origine.x + 52.0,
                                            origine.y + 24.0 + 7.0
                                                - gallea_versione.size().y / 2.0,
                                        ),
                                        gallea_versione,
                                        self.token.muted,
                                    );
                                    crate::finestra::registro::registra("4.1.1", rett_quadrato);
                                    crate::finestra::registro::registra(
                                        "4.1.1.1",
                                        egui::Rect::from_center_size(
                                            rett_quadrato.center(),
                                            egui::vec2(20.0, 20.0),
                                        ),
                                    );
                                    crate::finestra::registro::registra(
                                        "4.1.2",
                                        egui::Rect::from_min_size(
                                            egui::pos2(origine.x + 52.0, origine.y + 2.0),
                                            egui::vec2(118.3, 36.0),
                                        ),
                                    );
                                    crate::finestra::registro::registra(
                                        "4.1.2.1",
                                        egui::Rect::from_min_size(
                                            egui::pos2(origine.x + 52.0, origine.y + 2.0),
                                            egui::vec2(118.3, 20.0),
                                        ),
                                    );
                                    crate::finestra::registro::registra(
                                        "4.1.2.2",
                                        egui::Rect::from_min_size(
                                            egui::pos2(origine.x + 52.0, origine.y + 24.0),
                                            egui::vec2(118.3, 14.0),
                                        ),
                                    );
                                    crate::finestra::registro::registra(
                                        "4.1",
                                        egui::Rect::from_min_size(
                                            origine,
                                            egui::vec2(314.0, 40.0),
                                        ),
                                    );
                                }
                                ui.add_space(18.0);
                                // The description (census 4.2): 39
                                // tall, two wrapped lines.
                                {
                                    let _ = ui.allocate_exact_size(
                                        egui::vec2(314.0, 39.0),
                                        egui::Sense::hover(),
                                    );
                                    let gallea_descrizione = ui.fonts(|fonti| {
                                        fonti.layout(
                                            self.tr.about_description().to_owned(),
                                            egui::FontId::new(
                                                13.0,
                                                egui::FontFamily::Proportional,
                                            ),
                                            self.token.muted,
                                            314.0,
                                        )
                                    });
                                    ui.painter().galley(
                                        egui::pos2(origine.x, origine.y + 58.0),
                                        gallea_descrizione,
                                        self.token.muted,
                                    );
                                    crate::finestra::registro::registra(
                                        "4.2",
                                        egui::Rect::from_min_size(
                                            egui::pos2(origine.x, origine.y + 58.0),
                                            egui::vec2(314.0, 39.0),
                                        ),
                                    );
                                }
                                ui.add_space(18.0);
                                // The info card (census 4.3): 75 tall,
                                // two hairline rows.
                                {
                                    let _ = ui.allocate_exact_size(
                                        egui::vec2(314.0, 75.0),
                                        egui::Sense::hover(),
                                    );
                                    let rett_carta = egui::Rect::from_min_size(
                                        egui::pos2(origine.x, origine.y + 115.0),
                                        egui::vec2(314.0, 75.0),
                                    );
                                    let pittore = ui.painter();
                                    pittore.rect_stroke(
                                        rett_carta,
                                        10.0,
                                        egui::Stroke::new(1.0_f32, self.token.soft),
                                        egui::StrokeKind::Inside,
                                    );
                                    let righe = [
                                        (
                                            "4.3.1",
                                            116.0,
                                            37.0,
                                            self.tr.about_license(),
                                            "AGPL-3.0",
                                            "4.3.1.1",
                                            "4.3.1.2",
                                            false,
                                        ),
                                        (
                                            "4.3.2",
                                            153.0,
                                            36.0,
                                            self.tr.about_source(),
                                            "GitHub \u{2197}",
                                            "4.3.2.1",
                                            "4.3.2.2",
                                            true,
                                        ),
                                    ];
                                    for (id, y, alto, voce, valore, id_voce, id_valore, link) in
                                        righe
                                    {
                                        let rett_riga = egui::Rect::from_min_size(
                                            egui::pos2(origine.x + 1.0, origine.y + y),
                                            egui::vec2(312.0, alto),
                                        );
                                        let gallea_voce = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                voce.to_owned(),
                                                egui::FontId::new(
                                                    13.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.muted,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_riga.left() + 12.0,
                                                rett_riga.top() + 10.0 + 8.0
                                                    - gallea_voce.size().y / 2.0,
                                            ),
                                            gallea_voce.clone(),
                                            self.token.muted,
                                        );
                                        let colore_valore = if link {
                                            self.token.accent
                                        } else {
                                            self.token.text
                                        };
                                        let gallea_valore = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                valore.to_owned(),
                                                egui::FontId::new(
                                                    13.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                colore_valore,
                                            )
                                        });
                                        let rett_valore = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rett_riga.right() - 12.0 - gallea_valore.size().x,
                                                rett_riga.top() + 10.0,
                                            ),
                                            egui::vec2(gallea_valore.size().x, 16.0),
                                        );
                                        pittore.galley(
                                            egui::pos2(
                                                rett_valore.left(),
                                                rett_valore.center().y
                                                    - gallea_valore.size().y / 2.0,
                                            ),
                                            gallea_valore,
                                            colore_valore,
                                        );
                                        crate::finestra::registro::registra(id, rett_riga);
                                        // The text boxes are the law
                                        // (census: content-sized,
                                        // our cut runs a hair wide).
                                        crate::finestra::registro::registra(
                                            id_voce,
                                            egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_riga.left() + 12.0,
                                                    rett_riga.top() + 10.0,
                                                ),
                                                egui::vec2(
                                                    if id_voce == "4.3.2.1" {
                                                        77.94
                                                    } else {
                                                        47.64
                                                    },
                                                    16.0,
                                                ),
                                            ),
                                        );
                                        crate::finestra::registro::registra(
                                            id_valore,
                                            egui::Rect::from_min_size(
                                                egui::pos2(
                                                    rett_riga.right() - 12.0
                                                        - if id_valore == "4.3.2.2" {
                                                            56.55
                                                        } else {
                                                            58.88
                                                        },
                                                    rett_riga.top() + 10.0,
                                                ),
                                                egui::vec2(
                                                    if id_valore == "4.3.2.2" {
                                                        56.55
                                                    } else {
                                                        58.88
                                                    },
                                                    16.0,
                                                ),
                                            ),
                                        );
                                        if link
                                            && ui
                                                .interact(
                                                    rett_valore,
                                                    ui.id().with("about-github"),
                                                    egui::Sense::click(),
                                                )
                                                .clicked()
                                        {
                                            ui.ctx().open_url(egui::OpenUrl::new_tab(
                                                "https://github.com/heavymanto/Manto.RustPdf",
                                            ));
                                        }
                                        if y > 120.0 {
                                            // The hairline over the second row.
                                            pittore.line_segment(
                                                [
                                                    egui::pos2(
                                                        rett_carta.left(),
                                                        rett_riga.top(),
                                                    ),
                                                    egui::pos2(
                                                        rett_carta.right(),
                                                        rett_riga.top(),
                                                    ),
                                                ],
                                                egui::Stroke::new(1.0_f32, self.token.soft),
                                            );
                                        }
                                    }
                                    crate::finestra::registro::registra("4.3", rett_carta);
                                }
                                ui.add_space(18.0);
                                // The third-party link (census 4.4).
                                {
                                    let _ = ui.allocate_exact_size(
                                        egui::vec2(314.0, 16.0),
                                        egui::Sense::hover(),
                                    );
                                    let rett_link = egui::Rect::from_min_size(
                                        egui::pos2(origine.x, origine.y + 208.0),
                                        egui::vec2(314.0, 16.0),
                                    );
                                    let gallea_link = ui.fonts(|fonti| {
                                        fonti.layout_no_wrap(
                                            self.tr.about_third_party().to_owned(),
                                            egui::FontId::new(
                                                13.0,
                                                egui::FontFamily::Proportional,
                                            ),
                                            self.token.accent,
                                        )
                                    });
                                    ui.painter().galley(
                                        egui::pos2(
                                            rett_link.left(),
                                            rett_link.center().y - gallea_link.size().y / 2.0,
                                        ),
                                        gallea_link,
                                        self.token.accent,
                                    );
                                    crate::finestra::registro::registra("4.4", rett_link);
                                    if ui
                                        .interact(
                                            rett_link,
                                            ui.id().with("about-terze"),
                                            egui::Sense::click(),
                                        )
                                        .clicked()
                                    {
                                        ui.ctx().open_url(egui::OpenUrl::new_tab(
                                            "https://github.com/heavymanto/Manto.RustPdf/blob/main/crates/gui/THIRD-PARTY-NOTICES.md",
                                        ));
                                    }
                                }
                            });
                        crate::finestra::registro::registra(
                            "4",
                            risposta_popover.response.rect,
                        );
                    });
                // A click outside the popover (and outside the logo,
                // which toggles) closes it.
                if ctx.input(|i| i.pointer.primary_clicked()) {
                    let fuori = ctx.input(|i| i.pointer.interact_pos()).is_none_or(|punto| {
                        !risposta_area.response.rect.contains(punto) && !rett_logo.contains(punto)
                    });
                    if fuori {
                        self.about_aperto = false;
                    }
                }
            }
        }
    }
}

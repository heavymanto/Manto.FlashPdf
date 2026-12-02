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

//! The first view-switch toast (§7).

use super::*;

impl Finestra {
    /// The first view-switch toast (§7).
    pub(super) fn toast_cambio_vista(&mut self, ctx: &Context) {
        // The view-switch toast (§7): bottom center, dark card, it
        // dismisses itself after five seconds or at its Dismiss.
        if let Some(iniziato) = self.toast_da {
            if !self.toast_fisso && iniziato.elapsed().as_secs() >= 5 {
                self.toast_da = None;
            } else {
                egui::Area::new(egui::Id::new("toast"))
                    .order(egui::Order::Foreground)
                    .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -14.0))
                    .interactable(true)
                    .show(ctx, |ui| {
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(0x1F, 0x24, 0x2C))
                            .corner_radius(12.0)
                            .inner_margin(egui::Margin {
                                left: 16,
                                right: 8,
                                top: 12,
                                bottom: 12,
                            })
                            .shadow(egui::Shadow {
                                offset: [0, 8],
                                blur: 24,
                                spread: 0,
                                color: Color32::from_rgba_unmultiplied(16, 24, 40, 56),
                            })
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    // The mockup pill: the layout
                                    // icon at 18, the word at 13,
                                    // the 32 px dismiss with the
                                    // stroke x.
                                    let (icona, _) = ui.allocate_exact_size(
                                        egui::vec2(18.0, 18.0),
                                        egui::Sense::hover(),
                                    );
                                    tratto::colonne(
                                        ui.painter(),
                                        icona,
                                        Color32::from_rgb(0x8E, 0xA6, 0xFF),
                                    );
                                    ui.add_space(12.0);
                                    ui.label(
                                        egui::RichText::new(self.tr.toast_view_switch())
                                            .size(13.0)
                                            .color(Color32::from_rgb(0xF1, 0xF3, 0xF7)),
                                    );
                                    let chiudi = ui.allocate_exact_size(
                                        egui::vec2(32.0, 32.0),
                                        egui::Sense::click(),
                                    );
                                    tratto::x(
                                        ui.painter(),
                                        egui::Rect::from_center_size(
                                            chiudi.1.rect.center(),
                                            egui::vec2(14.0, 14.0),
                                        ),
                                        Color32::from_rgb(0xC3, 0xCA, 0xD6),
                                    );
                                    if chiudi.1.clicked() {
                                        self.toast_da = None;
                                    }
                                });
                            });
                    });
            }
        }
    }
}

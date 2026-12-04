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

//! THE grid (the user's law, 4 dic 2026: «l'oggetto griglia dovrebbe
//! essere 1 solo»): one object owns the list - the rows and their
//! geometry, the drag with its insertion line, the separators, the
//! census registration, the scrollbar law. The CELLS stay the view's
//! business: each view (the 1b review, the Single screen) configures
//! the columns on the shared [`Tabella`] and paints its cells through
//! the `celle` callback - one call per row, with the row rect.
//!
//! Everything here was two copies before (righe_revisione and
//! righe_single carried identical drag blocks, allocation, separator
//! and registration laws); the laws moved, none rewritten - the
//! census lanes and the golden baselines stay the judge.

use super::*;

impl Finestra {
    /// The one grid: the rows of a list view, painted under the
    /// shared geometry of `tabella`.
    ///
    /// - `righe`: the visible rows, in paint order;
    /// - `indice_di`: the SESSION index of a row (the drag target
    ///   speaks session positions, so a filtered list drops to the
    ///   right place);
    /// - `margine_sotto`: the height the view keeps under the grid
    ///   (the 1b footer band, 46; the Single speaks 0);
    /// - `sfondo`: the view's row background (the Single's warnSoft
    ///   fill) - painted UNDER the separator, as it always was;
    ///   `celle`: the view's cell painter - one call per row, with
    ///   `(the window, the ui, the visible index, the row rect,
    ///   whether a separator rides above, the row itself)`. The
    ///   separator and the census row registration are the grid's.
    ///
    /// The drag (Sprint B) lives here ONCE: while a row travels the
    /// accent insertion line rides under the pointer - between two
    /// visible rows, or past the last one - and the release commits
    /// the SESSION position of the boundary, with the manual order
    /// taking over any name sorting.
    #[allow(clippy::too_many_arguments)] // one grid call is the whole
    // view: the scroll id, the geometry, the rows, the card floor,
    // the footer margin and the two painters. A config struct would
    // only move the same ten names one line up.
    pub(super) fn griglia<R>(
        &mut self,
        ui: &mut egui::Ui,
        id_scroll: &str,
        tabella: &Tabella,
        righe: &[R],
        fondo_carta: f32,
        margine_sotto: f32,
        indice_di: impl Fn(&R) -> usize,
        mut sfondo: impl FnMut(&mut Self, &mut egui::Ui, &R, egui::Rect),
        mut celle: impl FnMut(&mut Self, &mut egui::Ui, usize, egui::Rect, bool, &R),
    ) {
        // The list scrollbar law (componenti::legge_barra_elenco):
        // VISIBLE when the rows exceed the height, floating so the
        // census width of the cells never moves. Restored after.
        let stile_barra = super::componenti::legge_barra_elenco(ui, self.token.faint);
        egui::ScrollArea::vertical()
            .id_salt(id_scroll)
            .animated(false)
            .auto_shrink([false, false])
            .scroll_bar_visibility(
                eframe::egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
            )
            .max_height((fondo_carta - margine_sotto - ui.cursor().top()).max(120.0))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // The drag map: every painted row with its rect and
                // its SESSION index.
                let mut mappa_righe: Vec<(usize, egui::Rect)> = Vec::new();
                let mut rilascio = false;
                for (k, elemento) in righe.iter().enumerate() {
                    let indice = indice_di(elemento);
                    let (riga, risposta) = ui.allocate_exact_size(
                        egui::vec2(tabella.largo, tabella.alta_riga),
                        egui::Sense::click_and_drag(),
                    );
                    mappa_righe.push((indice, riga));
                    // The drag of the row (Sprint B): while it moves
                    // the window remembers the session index it
                    // carries; the release speaks below.
                    if risposta.dragged() {
                        self.trascina = Some(indice);
                    }
                    if risposta.drag_stopped() {
                        rilascio = true;
                    }
                    // The view's row BACKGROUND first (the Single's
                    // warnSoft fill must sit UNDER the separator),
                    // then the separator, then the cells - the
                    // original paint order of both views, kept
                    // verbatim (the golden hash reads the vertex
                    // order, not just the pixels).
                    let bordo = k > 0;
                    sfondo(self, ui, elemento, riga);
                    if bordo {
                        self.separatore_riga(ui, riga);
                    }
                    celle(self, ui, k, riga, bordo, elemento);
                    crate::finestra::registro::registra(&tabella.id_riga(k), riga);
                }
                // The drag speaks (Sprint B): while a row travels the
                // insertion line rides under the pointer - between
                // two visible rows, or past the last one - and the
                // drop speaks the SESSION position of the boundary
                // (a filtered list drags to the right place anyway).
                if let Some(da) = self.trascina {
                    let puntatore = ui.input(|i| i.pointer.latest_pos());
                    let premuto = ui.input(|i| i.pointer.primary_down());
                    let mut bersaglio = None;
                    if let Some(p) = puntatore {
                        let mut linea = None;
                        for (indice, riga) in &mappa_righe {
                            if p.y < riga.center().y {
                                bersaglio = Some(*indice);
                                linea = Some(riga.top());
                                break;
                            }
                        }
                        if bersaglio.is_none()
                            && let Some((ultimo, riga)) = mappa_righe.last()
                        {
                            bersaglio = Some(ultimo + 1);
                            linea = Some(riga.bottom());
                        }
                        if let Some(y) = linea {
                            let da_x = mappa_righe
                                .first()
                                .map(|(_, r)| r.left() + 18.0)
                                .unwrap_or(0.0);
                            let a_x = mappa_righe.last().map(|(_, r)| r.right()).unwrap_or(0.0);
                            ui.painter().line_segment(
                                [egui::pos2(da_x, y), egui::pos2(a_x, y)],
                                egui::Stroke::new(2.0_f32, self.token.accent),
                            );
                        }
                    }
                    // The release: a drag_stopped on a row, or the
                    // button let go anywhere - the order commits and
                    // the manual order takes over.
                    if rilascio || !premuto {
                        if let Some(a) = bersaglio {
                            self.trascina_riga(da, a);
                        }
                        self.trascina = None;
                    }
                }
            });
        super::componenti::ripristina_barra_elenco(ui, stile_barra);
    }
}

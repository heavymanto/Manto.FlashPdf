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

//! The shared table of the document lists (R5): the wizard review
//! (1b) and the Single screen. One rule for the columns (fixed or
//! weighted, the CSS flex law of the mockups), uniform rows (the
//! separator INSIDE the row, every row but the first), regular census
//! ids: the table `T`, the header `T.1` with its cells `T.1.c`, the
//! k-th row `T.(k+2)` with its cells `T.(k+2).c`.

use super::*;

/// The width rule of one column.
#[derive(Clone, Copy, Debug)]
pub(super) enum Larghezza {
    /// A fixed width (padding included).
    Fissa(f32),
    /// A share of the room left by the fixed columns.
    Peso(f32),
}

/// The geometry of one table on this pass.
#[derive(Clone, Debug)]
pub(super) struct Tabella {
    /// The census id of the table group.
    pub(super) id: &'static str,
    /// Top-left of the table (the header's top-left corner).
    pub(super) origine: egui::Pos2,
    /// The full width of the table.
    pub(super) largo: f32,
    /// The left offset of every column.
    pub(super) x: Vec<f32>,
    /// The width of every column.
    pub(super) w: Vec<f32>,
    /// The horizontal padding of the cells.
    pub(super) pad: f32,
    /// The header height.
    pub(super) alta_testata: f32,
    /// The row height (separator included).
    pub(super) alta_riga: f32,
}

impl Tabella {
    /// Lay the columns out over `largo` - the flex law of the mockup:
    /// every weighted column starts at its two paddings, the room left
    /// by the fixed columns and those paddings is shared by weight.
    pub(super) fn nuova(
        id: &'static str,
        origine: egui::Pos2,
        largo: f32,
        colonne: &[Larghezza],
        pad: f32,
        alta_testata: f32,
        alta_riga: f32,
    ) -> Tabella {
        let fisse: f32 = colonne
            .iter()
            .map(|c| match c {
                Larghezza::Fissa(w) => *w,
                Larghezza::Peso(_) => 2.0 * pad,
            })
            .sum();
        let pesi: f32 = colonne
            .iter()
            .map(|c| match c {
                Larghezza::Peso(p) => *p,
                Larghezza::Fissa(_) => 0.0,
            })
            .sum();
        let libero = (largo - fisse).max(0.0);
        let mut x = Vec::with_capacity(colonne.len());
        let mut w = Vec::with_capacity(colonne.len());
        let mut cursore = 0.0_f32;
        for c in colonne {
            let larga = match c {
                Larghezza::Fissa(f) => *f,
                Larghezza::Peso(p) => 2.0 * pad + libero * p / pesi.max(f32::EPSILON),
            };
            x.push(cursore);
            w.push(larga);
            cursore += larga;
        }
        Tabella {
            id,
            origine,
            largo,
            x,
            w,
            pad,
            alta_testata,
            alta_riga,
        }
    }

    /// The header row rect.
    pub(super) fn rett_testata(&self) -> egui::Rect {
        egui::Rect::from_min_size(self.origine, egui::vec2(self.largo, self.alta_testata))
    }

    /// The rect of column `c` inside the row `riga` (the row's top
    /// separator, when it has one, is outside the cell).
    pub(super) fn cella(&self, riga: egui::Rect, c: usize, con_bordo: bool) -> egui::Rect {
        let alto = if con_bordo { 1.0 } else { 0.0 };
        egui::Rect::from_min_size(
            egui::pos2(riga.left() + self.x[c], riga.top() + alto),
            egui::vec2(self.w[c], riga.height() - alto),
        )
    }

    /// The census id of the header (`T.1`) or of the k-th row
    /// (`T.(k+2)`), and of their cells.
    /// The box of the whole table as the census sees it: the header
    /// and the rows that START above `fondo` (the scrolled list shows
    /// whole rows; the rest waits below the fold).
    pub(super) fn rett_visibile(&self, righe: usize, fondo: f32) -> egui::Rect {
        let spazio = (fondo - self.origine.y - self.alta_testata).max(0.0);
        let entrano = (spazio / self.alta_riga).ceil() as usize;
        egui::Rect::from_min_size(
            self.origine,
            egui::vec2(
                self.largo,
                self.alta_testata + self.alta_riga * righe.min(entrano) as f32,
            ),
        )
    }

    pub(super) fn id_testata(&self) -> String {
        format!("{}.1", self.id)
    }
    pub(super) fn id_riga(&self, k: usize) -> String {
        format!("{}.{}", self.id, k + 2)
    }
}

impl Finestra {
    /// Paint the header of `tabella`: the titles (12/500 muted) at the
    /// left padding, or right-aligned where `a_destra`; an optional
    /// fill and an optional bottom border, both inside the header.
    pub(super) fn testata_tabella(
        &self,
        ui: &egui::Ui,
        tabella: &Tabella,
        titoli: &[&str],
        a_destra: &[bool],
        fondo: Option<Color32>,
        bordo_sotto: bool,
    ) {
        let rett = tabella.rett_testata();
        let pittore = ui.painter();
        if let Some(fondo) = fondo {
            pittore.rect_filled(rett, 0.0, fondo);
        }
        let alta_celle = if bordo_sotto {
            pittore.line_segment(
                [
                    egui::pos2(rett.left(), rett.bottom() - 0.5),
                    egui::pos2(rett.right(), rett.bottom() - 0.5),
                ],
                egui::Stroke::new(1.0_f32, self.token.soft),
            );
            rett.height() - 1.0
        } else {
            rett.height()
        };
        let id = tabella.id_testata();
        crate::finestra::registro::registra(&id, rett);
        for (c, titolo) in titoli.iter().enumerate() {
            let cella = egui::Rect::from_min_size(
                egui::pos2(rett.left() + tabella.x[c], rett.top()),
                egui::vec2(tabella.w[c], alta_celle),
            );
            if !titolo.is_empty() {
                let gallea = galley_semplice(
                    ui,
                    (*titolo).to_owned(),
                    egui::FontId::new(12.0, egui::FontFamily::Proportional),
                    self.token.muted,
                );
                let x = if a_destra.get(c).copied().unwrap_or(false) {
                    cella.right() - tabella.pad - gallea.size().x
                } else {
                    cella.left() + tabella.pad
                };
                pittore.testo_centrato_v(x, cella, gallea, self.token.muted);
            }
            crate::finestra::registro::registra(&format!("{id}.{}", c + 1), cella);
        }
    }

    /// The top separator of a row (every row but the first), inside
    /// the row, across the full table width.
    pub(super) fn separatore_riga(&self, ui: &egui::Ui, riga: egui::Rect) {
        ui.painter().line_segment(
            [
                egui::pos2(riga.left(), riga.top() + 0.5),
                egui::pos2(riga.right(), riga.top() + 0.5),
            ],
            egui::Stroke::new(1.0_f32, self.token.soft),
        );
    }
}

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

/// The (column, ascending) pair the header chevron speaks for a
/// sorting, in a view's own key map: `None` when nothing is sorted
/// (or the sorted column is not of this view).
pub(super) fn colonna_ordinata(
    chiavi: &[Chiave],
    ordinamento: Ordinamento,
) -> Option<(usize, bool)> {
    let (chiave, crescente) = match ordinamento {
        Ordinamento::Aggiunta => return None,
        Ordinamento::Crescente(k) => (k, true),
        Ordinamento::Decrescente(k) => (k, false),
    };
    chiavi
        .iter()
        .position(|&k| k == chiave)
        .map(|c| (c, crescente))
}

/// Applies the drag of a resize edge (B6, the user's defects of the
/// 4 dic: «posso trascinare status sopra la colonna precedente... non
/// mi piace che la X si sposti» and «folder schiaccia a sx e passa
/// sopra al path»): the column to the LEFT of the edge changes width
/// while NOTHING to the left of the edge moves and the LAST column
/// never moves.
///
/// The law: every flex column before the edge pins at its current
/// width; the free flex columns AFTER the edge absorb the delta
/// (they share it, the Tabella::nuova law). When no free flex lives
/// past the edge, the column IMMEDIATELY right of it pays alone -
/// fixed or pinned, it narrows - so the dragged edge always follows
/// the pointer and the last column stays put. The delta clamps to
/// the payers' room above their floor (120 for a flex text column,
/// 48 for a narrow fixed one) and to the resized column's own
/// floor: the table never overflows and no column ever vanishes
/// under its neighbour.
pub(super) fn applica_bordo_colonna(
    stato: &mut [Option<f32>],
    predefinite: &[Larghezza],
    tabella: &Tabella,
    colonna: usize,
    delta: f32,
) {
    // Is j a free flex column (census default, never pinned, never
    // resized)? A plain fn, not a closure: it borrows `stato` and
    // the pinning below writes it.
    fn libera(stato: &[Option<f32>], predefinite: &[Larghezza], j: usize) -> bool {
        matches!(predefinite[j], Larghezza::Peso(_)) && stato[j].is_none()
    }
    // The floor of a column (the user's defect of the 4 dic: «il
    // divisore lo posso spostare fino a coprire tutto document»): a
    // flex text column never narrows under 120 - it can shrink, but
    // never vanish under its neighbour; a narrow fixed column (#,
    // Size, Time, the Remove door) keeps the 48 that fits its
    // content.
    fn pavimento(predefinite: &[Larghezza], j: usize) -> f32 {
        match predefinite[j] {
            Larghezza::Peso(_) => 120.0,
            Larghezza::Fissa(_) => 48.0,
        }
    }
    // The pre-edge flex columns pin at their current width - nothing
    // left of the edge ever moves.
    for j in 0..colonna {
        if libera(stato, predefinite, j) {
            stato[j] = Some(tabella.w[j]);
        }
    }
    let minimo = -(tabella.w[colonna] - pavimento(predefinite, colonna));
    // The free flex columns past the edge.
    let dopo: Vec<usize> = ((colonna + 1)..predefinite.len())
        .filter(|&j| libera(stato, predefinite, j))
        .collect();
    if dopo.is_empty() {
        // No free flex past the edge: the column IMMEDIATELY right
        // of the edge pays (fixed or pinned - it narrows). The edge
        // follows the pointer, the last column never moves. The
        // payer never GAINS beyond its census default (CLAUDE's
        // reading of the user's screen, 4 dic 23:55: a leftward
        // drag fed Size ~480px and the flex never refilled - a
        // desert before the right-anchored columns): a payment moves
        // room INTO the payer's budget, never past it - so the sole
        // flex column of a table always keeps its fill and a
        // leftward drag on its edge is a rubber wall.
        let pagatore = colonna + 1;
        let massima = match predefinite[pagatore] {
            // A fixed payer caps at its census default.
            Larghezza::Fissa(w) => w,
            // A flex payer fills by nature: it only gives back what
            // an earlier drag took, never more than it holds.
            Larghezza::Peso(_) => tabella.w[pagatore],
        };
        let pav_pagatore = pavimento(predefinite, pagatore);
        let stanza = (tabella.w[pagatore] - pav_pagatore).max(0.0);
        let delta = delta.clamp(minimo, stanza);
        let nuovo_pagatore =
            (tabella.w[pagatore] - delta).clamp(pav_pagatore, massima.max(pav_pagatore));
        let delta = tabella.w[pagatore] - nuovo_pagatore;
        stato[colonna] = Some((tabella.w[colonna] + delta).max(pavimento(predefinite, colonna)));
        stato[pagatore] = Some(nuovo_pagatore);
    } else {
        // The free flex past the edge shares the payment - each
        // keeps its 120 floor.
        let stanza: f32 = dopo
            .iter()
            .map(|&j| (tabella.w[j] - pavimento(predefinite, j)).max(0.0))
            .sum();
        let delta = delta.clamp(minimo, stanza);
        stato[colonna] = Some((tabella.w[colonna] + delta).max(pavimento(predefinite, colonna)));
    }
}

/// What the header answered: the sorting click of a data column,
/// and the edge drag that resizes the column to its left (B6: the
/// column index and the horizontal delta of this frame).
#[derive(Default)]
pub(super) struct EsitoTestata {
    /// A data column header was clicked (the three-state cycle
    /// speaks its key).
    pub ordinamento: Option<usize>,
    /// An edge between two columns is being dragged: the column to
    /// the LEFT of the edge, and its width delta for this frame.
    pub bordo: Option<(usize, f32)>,
}

impl Finestra {
    /// Paint the header of `tabella`: the titles (12/500 muted) at the
    /// left padding, or right-aligned where `a_destra`; an optional
    /// fill and an optional bottom border, both inside the header.
    /// EVERY data column answers the click (Sprint B, the user's
    /// voice of the 4 dic: «mettere l'ordinamento su tutte le
    /// colonne»): `colonne_ordinabili` lists them, the call returns
    /// the clicked one and the caller answers with the three-state
    /// cycle. `ordinata` speaks the currently sorted column and its
    /// direction: the chevron rides AFTER the census title (nothing
    /// pinned moves) and only speaks under a sorting, so the census
    /// lanes never see it.
    #[allow(clippy::too_many_arguments)] // a header call is the whole
    // table: the titles, the alignments, the census id map, the
    // sortable columns, the sorted one, the fill, the border and the
    // notched ones. The grid carries the same view-whole-config
    // shape.
    pub(super) fn testata_tabella(
        &self,
        ui: &egui::Ui,
        tabella: &Tabella,
        titoli: &[&str],
        a_destra: &[bool],
        id_colonne: &[usize],
        colonne_ordinabili: &[usize],
        ordinata: Option<(usize, bool)>,
        fondo: Option<Color32>,
        bordo_sotto: bool,
        colonne_con_tacca: &[usize],
    ) -> EsitoTestata {
        let mut esito = EsitoTestata::default();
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
                let largo_gallea = gallea.size().x;
                pittore.testo_in_cella(x, cella, gallea, self.token.muted);
                // The sorting chevron of the sorted column (Sprint
                // B, the user's voice of the 4 dic: «mettere
                // l'ordinamento su tutte le colonne»): it paints
                // only under a sorting, so the census lanes never
                // see it.
                if ordinata == Some((c, true)) {
                    let freccia = egui::Rect::from_min_size(
                        egui::pos2(x + largo_gallea + 6.0, cella.center().y - 5.0),
                        egui::vec2(10.0, 10.0),
                    );
                    tratto::chevron_su(pittore, freccia, self.token.muted);
                } else if ordinata == Some((c, false)) {
                    let freccia = egui::Rect::from_min_size(
                        egui::pos2(x + largo_gallea + 6.0, cella.center().y - 5.0),
                        egui::vec2(10.0, 10.0),
                    );
                    tratto::chevron_giu(pittore, freccia, self.token.muted);
                }
                // The clickable sorting cell (Sprint B): every data
                // column header answers the pointer.
                if colonne_ordinabili.contains(&c)
                    && ui
                        .interact(
                            cella,
                            egui::Id::new("testata-colonna")
                                .with(&id)
                                .with(id_colonne[c]),
                            egui::Sense::click(),
                        )
                        .clicked()
                {
                    esito.ordinamento = Some(c);
                }
            }
            // The census suffix of the column: the position column
            // rides the head of the array but speaks the LAST id
            // (CLAUDE's census of the 4 dic: the existing column ids
            // never change).
            crate::finestra::registro::registra(&format!("{id}.{}", id_colonne[c]), cella);
        }
        // The resize edges (B6, the user's voice of the 4 dic: «il
        // drag lo si mette su tutte le colonne»): EVERY boundary
        // between two columns drags - the column to the LEFT of the
        // edge changes width (floor 48; the flex columns absorb down
        // to their own padding floor). The REST notch stays only on
        // CLAUDE's «voce 16» columns - his census pins those pixels -
        // as a hint of the richest spots; on ANY edge the hover grows
        // the notch to the full 2x34 header band in muted with the
        // <-> cursor, and the drag speaks accent. Nothing ever
        // descends into the rows.
        for c in 1..tabella.w.len() {
            let bordo_x = rett.left() + tabella.x[c];
            let zona = egui::Rect::from_min_size(
                egui::pos2(bordo_x - 3.0, rett.top()),
                egui::vec2(6.0, alta_celle),
            );
            let risposta = ui.interact(
                zona,
                egui::Id::new("bordo-colonna").with(&id).with(id_colonne[c]),
                egui::Sense::drag(),
            );
            let con_tacca = colonne_con_tacca.contains(&(c - 1));
            let (largo, alto, colore) = if risposta.dragged() {
                (2.0, alta_celle, self.token.accent)
            } else if risposta.hovered() {
                (2.0, alta_celle, self.token.muted)
            } else if con_tacca {
                (1.0, 14.0, self.token.border)
            } else {
                (0.0, 0.0, self.token.border)
            };
            if largo > 0.0 {
                let tacca = egui::Rect::from_min_size(
                    egui::pos2(bordo_x - 1.0, rett.top() + 10.0),
                    egui::vec2(largo, alto),
                );
                pittore.rect_filled(tacca, 0.0, colore);
            }
            if risposta.hovered() || risposta.dragged() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if risposta.dragged() {
                let delta = risposta.drag_delta().x;
                if delta != 0.0 {
                    esito.bordo = Some((c - 1, delta));
                }
            }
            // The census id of the rest notch: a child of the column
            // header (1b 2.1.2.1.1.1 / 2.1.2.1.2.1, Single
            // 2.2.1.2.1.1.1 / 2.2.1.2.1.4.1). Only the notch columns
            // register - the census never sees the others.
            if con_tacca {
                crate::finestra::registro::registra(
                    &format!("{id}.{}.1", id_colonne[c - 1]),
                    egui::Rect::from_min_size(
                        egui::pos2(bordo_x - 1.0, rett.top() + 10.0),
                        egui::vec2(1.0, 14.0),
                    ),
                );
            }
        }
        esito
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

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
//!
//! B5 (Sprint B): the rows are VIRTUALIZED - the grid speaks the
//! total count and the uniform height, and paints only the range the
//! viewport asks for. The drag, the follow law and the census speak
//! the same numbers they always did: the pointer rides inside the
//! painted range, the front row's place is arithmetic, and the
//! census only ever measured the visible rows.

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
        segui: Option<usize>,
    ) {
        // The list scrollbar law (componenti::legge_barra_elenco):
        // VISIBLE when the rows exceed the height, floating so the
        // census width of the cells never moves. Restored after.
        let stile_barra = super::componenti::legge_barra_elenco(ui, self.token.faint);
        // The scroll state id (what id_salt builds below: the parent
        // ui's persistent id combined with the salt).
        let id_scroll_id = ui.make_persistent_id(egui::Id::new(id_scroll));
        // B5, the virtualized rows: show_rows computes the stride
        // from the OUTER ui's spacing - zero it around the call (the
        // callers' own spacing stays theirs, restored after).
        let spaziatura_y = ui.spacing().item_spacing.y;
        ui.spacing_mut().item_spacing.y = 0.0;
        // What the follow law (CLAUDE's voice 19) reads from the
        // painted pass: the front row's top inside the view, the
        // visible height and the content height.
        let mut fronte_nella_vista: Option<(f32, f32, f32)> = None;
        egui::ScrollArea::vertical()
            .id_salt(id_scroll)
            .animated(false)
            .auto_shrink([false, false])
            .scroll_bar_visibility(
                eframe::egui::containers::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
            )
            .max_height((fondo_carta - margine_sotto - ui.cursor().top()).max(120.0))
            // B5, the virtualized rows (Sprint B: «prestazioni con
            // migliaia di file»): the grid hands egui the TOTAL row
            // count and the uniform row height, and paints only the
            // range the viewport asks for (plus its overscan). A
            // thousand rows cost what fifteen do - the census only
            // ever measured the visible ones, so nothing moves. The
            // uniform height is the grid's own law (tabella.
            // alta_riga), the one premise show_rows asks.
            .show_rows(ui, tabella.alta_riga, righe.len(), |ui, range| {
                // The range's start, kept for the follow arithmetic
                // below (the loop consumes the range).
                let inizio_range = range.start;
                // The drag map: every painted row with its rect and
                // its SESSION index.
                let mut mappa_righe: Vec<(usize, egui::Rect)> = Vec::new();
                let mut rilascio = false;
                for k in range {
                    let elemento = &righe[k];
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
                    // CLAUDE's voice 22, the visibility law (his B5
                    // review): egui's show_rows paints one row past
                    // the fold (its overscan) - clipped, invisible. A
                    // row fully outside the clip is neither painted
                    // nor REGISTERED: the census measures what the
                    // screen shows, the registry speaks the same law
                    // (no second law for invisible rows). The
                    // allocation above stays - the stride and the
                    // drag map keep their arithmetic.
                    if !ui.clip_rect().intersects(riga) {
                        continue;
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
                // B5: the map speaks the PAINTED rows - the range
                // the viewport holds - and the pointer rides inside
                // it, so the boundary the pointer names is the same
                // boundary the full list named before.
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
                // The follow law reads the front row's place in the
                // view. B5: the front may sit BELOW the painted
                // range (that is when the chase must run), so the
                // place speaks as arithmetic, not as a painted rect:
                // the first painted row's top plus the stride the
                // rows share - the same number the painted rect
                // carried when everything was painted.
                if let Some(fronte) = segui
                    && let Some((_, r0)) = mappa_righe.first()
                    && let Some(pos) = righe.iter().position(|r| indice_di(r) == fronte)
                {
                    let y_fronte = r0.top() + (pos - inizio_range) as f32 * tabella.alta_riga;
                    let vista = ui.clip_rect();
                    fronte_nella_vista = Some((
                        y_fronte - vista.top(),
                        vista.height(),
                        righe.len() as f32 * tabella.alta_riga,
                    ));
                }
            });
        ui.spacing_mut().item_spacing.y = spaziatura_y;
        // The auto-scroll of the run (CLAUDE's voice 19, the user:
        // «durante l'elaborazione la lista scorresse a mano che
        // vengono processati»): the FRONT of the run - the first row
        // not yet finished - rides a dead zone from the top of the
        // view to two thirds of its height; past it (or above it)
        // the view CHASES the anchor at one third, smoothly,
        // recalculated every frame. The user's hand (wheel or bar)
        // suspends the following; it resumes when the user scrolls
        // the front back into the dead zone. No scroll at rest, no
        // scroll on the census lanes: the law only speaks while a
        // front row is handed over.
        if segui.is_none() {
            // The follow is off (another view, a filter, a sorting):
            // the baseline resets, so a drift is never misread as
            // the user's hand when the follow returns.
            self.offset_atteso = None;
        }
        if let Some((y, h, contenuto)) = fronte_nella_vista
            && let Some(mut stato) =
                egui::containers::scroll_area::State::load(ui.ctx(), id_scroll_id)
        {
            let attuale = stato.offset.y;
            match self.offset_atteso {
                // The baseline: the first frame of a run (or after a
                // pause of the follow) only learns where the view is.
                None => self.offset_atteso = Some(attuale),
                // A drift the follow did not write is the user's
                // hand: the following suspends.
                Some(atteso) => {
                    if (attuale - atteso).abs() > 1.0 {
                        self.segui_sospeso = true;
                    }
                }
            }
            let zona_morta = 0.0..=h * 2.0 / 3.0;
            let ancora = h / 3.0;
            if self.segui_sospeso {
                // The user scrolls the front back into the dead
                // zone: the following resumes from there.
                if zona_morta.contains(&y) {
                    self.segui_sospeso = false;
                    self.segui_in_caccia = false;
                    self.offset_atteso = Some(attuale);
                }
            } else {
                // The dead zone decides WHEN a chase starts - never
                // when it stops: past the fold (or above the view)
                // the chase rides until the front sits at the ⅓
                // anchor, then it rests until the front crosses the
                // fold again (a step every third of the view).
                if !zona_morta.contains(&y) {
                    self.segui_in_caccia = true;
                }
                if self.segui_in_caccia {
                    let mira = (attuale + y - ancora).clamp(0.0, (contenuto - h).max(0.0));
                    if (mira - attuale).abs() < 0.5 {
                        // Arrived: the front rests at the anchor.
                        self.segui_in_caccia = false;
                        self.offset_atteso = Some(attuale);
                    } else {
                        // The chase: a smooth step every frame (the
                        // spinner already repaints the run).
                        let nuovo = attuale + (mira - attuale) * 0.4;
                        stato.offset.y = nuovo;
                        stato.store(ui.ctx(), id_scroll_id);
                        self.offset_atteso = Some(nuovo);
                        ui.ctx().request_repaint();
                    }
                } else {
                    // Quiet in the dead zone: whatever the view
                    // holds is the new baseline the user's hand will
                    // drift from.
                    self.offset_atteso = Some(attuale);
                }
            }
        }
        super::componenti::ripristina_barra_elenco(ui, stile_barra);
    }
}

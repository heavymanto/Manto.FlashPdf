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

//! Shared widgets: doors (buttons), the classic window chrome, the wizard Next.

use super::*;

impl Finestra {
    /// A door with a stroke icon beside its word (the mockup style):
    /// one hit area, the icon painted at the left, the label at its
    /// right - never an emoji glyph (the mockup-fidelity skill §4.11).
    /// The mockup doors carry many small parameters (sizes, colors,
    /// states): the factory speaks them all at once.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn porta_iconata(
        &self,
        ui: &mut egui::Ui,
        icona: fn(&egui::Painter, egui::Rect, Color32),
        testo: &str,
        corpo: f32,
        altezza: f32,
        riempimento: Color32,
        bordo: Option<egui::Stroke>,
        attivo: bool,
    ) -> egui::Response {
        // The compact cut (pad 12) - the header rows.
        self.porta_iconata_pad(
            ui,
            icona,
            testo,
            corpo,
            altezza,
            12.0,
            12.0,
            riempimento,
            bordo,
            attivo,
        )
    }

    /// The same door with explicit padding: the census measures
    /// DIFFERENT air per zone (the drop-zone doors ride on 20, the
    /// navigation doors on ~17, the compact header doors on 12 -
    /// MANUALE-ELEMENTI, screens 01 and 02). The left pad speaks the
    /// icon, the right one closes the door - the mockups themselves
    /// are asymmetric where our font cut runs narrower.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn porta_iconata_pad(
        &self,
        ui: &mut egui::Ui,
        icona: fn(&egui::Painter, egui::Rect, Color32),
        testo: &str,
        corpo: f32,
        altezza: f32,
        pad_x: f32,
        pad_destro: f32,
        riempimento: Color32,
        bordo: Option<egui::Stroke>,
        attivo: bool,
    ) -> egui::Response {
        let colore_testo = if attivo {
            // The primary fills (accent, and the dark New batch)
            // speak WHITE and wear the semibold cut (the mockups).
            if riempimento == self.token.accent || riempimento == self.token.text {
                self.token.on_accent
            } else {
                self.token.text
            }
        } else {
            self.token.faint
        };
        let primaria =
            attivo && (riempimento == self.token.accent || riempimento == self.token.text);
        let famiglia = if primaria {
            egui::FontFamily::Name("Inter-SemiBold".into())
        } else {
            egui::FontFamily::Proportional
        };
        let font = egui::FontId::new(corpo, famiglia);
        let gallea = galley_semplice(ui, testo.to_owned(), font, colore_testo);
        let lato_icona = corpo * 1.15;
        let larghezza = pad_x + lato_icona + 6.0 + gallea.size().x + pad_destro;
        let (rett, risposta) = ui.allocate_exact_size(
            egui::vec2(larghezza.max(52.0), altezza),
            if attivo {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let pittore = ui.painter();
        pittore.rect_filled(rett, 10.0, riempimento);
        if let Some(tratto) = bordo {
            pittore.rect_stroke(rett, 10.0, tratto, egui::StrokeKind::Inside);
        }
        let r_icona = egui::Rect::from_min_size(
            egui::pos2(rett.left() + pad_x, rett.center().y - lato_icona / 2.0),
            egui::vec2(lato_icona, lato_icona),
        );
        icona(pittore, r_icona, colore_testo);
        pittore.testo_centrato_v(r_icona.right() + 6.0, rett, gallea, colore_testo);
        // The hover speaks: a soft veil over the door.
        if attivo && risposta.hovered() {
            pittore.rect_filled(rett, 10.0, Color32::from_black_alpha(12));
        }
        risposta
    }

    /// The header drag of the classic modal window (the user's
    /// review, 01/12/2026: «fisso, non draggabile»): dragging the
    /// chrome header moves the whole window - the offset rides the
    /// shared anchor and survives the confirm→moving morph.
    pub(super) fn trascina_da_testata(&mut self, ui: &mut egui::Ui, rett_testata: egui::Rect) {
        let risposta = ui.interact(
            rett_testata,
            egui::Id::new("trascina-modale"),
            egui::Sense::drag(),
        );
        if risposta.dragged() {
            self.trascina_modale += risposta.drag_delta();
        }
    }

    /// The classic-window header (C4): 45 tall on
    /// chrome, the 18 px icon, the 14/600 title, the ✕ door (32x32,
    /// radius 6 - muted and live, or faint and disabled). Registers
    /// the census 4.1.1 tree. Returns the header rect.
    pub(super) fn testata_finestra_classica(
        &mut self,
        ui: &mut egui::Ui,
        icona: fn(&egui::Painter, egui::Rect, Color32),
        colore_icona: Color32,
        titolo: &str,
        chiusura_attiva: bool,
    ) -> egui::Rect {
        let origine = ui.cursor().min;
        let (_ritt, _) = ui.allocate_exact_size(egui::vec2(478.0, 45.0), egui::Sense::hover());
        let rett_testata = egui::Rect::from_min_size(origine, egui::vec2(478.0, 45.0));
        let pittore = ui.painter();
        pittore.rect_filled(rett_testata, 0.0, self.token.chrome);
        pittore.line_segment(
            [
                rett_testata.left_bottom(),
                egui::pos2(rett_testata.right(), rett_testata.bottom()),
            ],
            egui::Stroke::new(1.0_f32, self.token.border),
        );
        let rett_icona = egui::Rect::from_min_size(
            egui::pos2(origine.x + 16.0, origine.y + 14.0),
            egui::vec2(18.0, 18.0),
        );
        icona(pittore, rett_icona, colore_icona);
        let gallea_titolo = galley_semplice(
            ui,
            titolo.to_owned(),
            egui::FontId::new(14.0, egui::FontFamily::Name("Inter-SemiBold".into())),
            self.token.text,
        );
        pittore.galley(
            egui::pos2(origine.x + 44.0, origine.y + 14.0),
            gallea_titolo,
            self.token.text,
        );
        // The ✕ door (census 4.1.1.3).
        let rett_chiusura = egui::Rect::from_min_size(
            egui::pos2(origine.x + 440.0, origine.y + 6.0),
            egui::vec2(32.0, 32.0),
        );
        let rett_x = egui::Rect::from_min_size(
            egui::pos2(rett_chiusura.left() + 9.0, rett_chiusura.top() + 9.0),
            egui::vec2(14.0, 14.0),
        );
        let colore_x = if chiusura_attiva {
            self.token.muted
        } else {
            self.token.faint
        };
        if !chiusura_attiva {
            pittore.rect_stroke(
                rett_chiusura,
                6.0,
                egui::Stroke::new(1.0_f32, self.token.border),
                egui::StrokeKind::Inside,
            );
        }
        tratto::x(pittore, rett_x, colore_x);
        if chiusura_attiva
            && ui
                .interact(
                    rett_chiusura,
                    ui.id().with("finestra-classica-x"),
                    egui::Sense::click(),
                )
                .clicked()
        {
            // The ✕ closes whichever classic window is open (a
            // confirmation or a message).
            self.annulla_conferma();
            self.chiudi_messaggio();
        }
        crate::finestra::registro::registra("4.1.1", rett_testata);
        crate::finestra::registro::registra("4.1.1.1", rett_icona);
        crate::finestra::registro::registra(
            "4.1.1.2",
            egui::Rect::from_min_size(
                egui::pos2(origine.x + 44.0, origine.y + 14.0),
                egui::vec2(386.0, 17.0),
            ),
        );
        crate::finestra::registro::registra("4.1.1.3", rett_chiusura);
        crate::finestra::registro::registra("4.1.1.3.1", rett_x);
        rett_testata
    }

    /// The chrome footer of the classic window (C4): 65 tall on
    /// chrome with the top divider. Registers the census 4.1.3 box
    /// and returns it - the doors ride at +13, 40 tall, radius 8.
    pub(super) fn piede_finestra_classica(
        &self,
        ui: &mut egui::Ui,
        fondo_corpo: f32,
    ) -> egui::Rect {
        let origine = egui::pos2(ui.cursor().left(), fondo_corpo);
        let (_ritt, _) = ui.allocate_exact_size(egui::vec2(478.0, 65.0), egui::Sense::hover());
        let rett_piede = egui::Rect::from_min_size(origine, egui::vec2(478.0, 65.0));
        let pittore = ui.painter();
        pittore.rect_filled(rett_piede, 0.0, self.token.chrome);
        pittore.line_segment(
            [
                rett_piede.left_top(),
                egui::pos2(rett_piede.right(), rett_piede.top()),
            ],
            egui::Stroke::new(1.0_f32, self.token.border),
        );
        crate::finestra::registro::registra("4.1.3", rett_piede);
        rett_piede
    }

    pub(super) fn etichetta_stato(
        &self,
        ui: &mut egui::Ui,
        testo: &str,
        id: &str,
    ) -> egui::Response {
        // The A3 law (01/12/2026): the state label is ONE plain
        // 12 px run, painted as a bare galley - the registered box
        // IS the galley (the test verifies the width against the
        // same galley; the attack edge stays census-exact). The ID
        // rides the caller: the step-1 bar numbers the state 3.1
        // (C1 - the Back door left), every other
        // step speaks 3.2.
        let gallea = galley_semplice(
            ui,
            testo.to_owned(),
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
            self.token.muted,
        );
        let (rett, risposta) = ui.allocate_exact_size(gallea.size(), egui::Sense::hover());
        ui.painter()
            .galley(rett.left_top(), gallea, self.token.muted);
        crate::finestra::registro::registra(id, rett);
        risposta
    }

    /// The Next door of the wizard (C2): DISABLED
    /// speaks gray (field fill, border, faint word, weight 500) and
    /// ENABLED speaks the soft accent (accentSoft fill, accent
    /// border, accent word, weight 600) - both 44 tall, radius 10,
    /// the 16 px chevron at the right, a 2 px border on hover. The
    /// disabled hover carries the hint (C3: the hints left the bar
    /// and became tooltips).
    pub(super) fn porta_next(
        &self,
        ui: &mut egui::Ui,
        abilitato: bool,
        tooltip: &str,
    ) -> egui::Response {
        let colore = if abilitato {
            self.token.accent
        } else {
            self.token.faint
        };
        let famiglia = if abilitato {
            egui::FontFamily::Name("Inter-SemiBold".into())
        } else {
            egui::FontFamily::Proportional
        };
        let gallea = galley_semplice(
            ui,
            self.tr.nav_next().to_owned(),
            egui::FontId::new(14.0, famiglia),
            colore,
        );
        let largo = 17.0 + gallea.size().x + 6.0 + 16.1 + 17.0;
        let (rett, risposta) = ui.allocate_exact_size(
            egui::vec2(largo, 44.0),
            if abilitato {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let pittore = ui.painter();
        pittore.rect_filled(
            rett,
            10.0,
            if abilitato {
                self.token.accent_soft
            } else {
                self.token.field
            },
        );
        let spessore = if abilitato && risposta.hovered() {
            2.0_f32
        } else {
            1.0_f32
        };
        pittore.rect_stroke(
            rett,
            10.0,
            egui::Stroke::new(
                spessore,
                if abilitato {
                    self.token.accent
                } else {
                    self.token.border
                },
            ),
            egui::StrokeKind::Inside,
        );
        pittore.testo_centrato_v(rett.left() + 17.0, rett, gallea, colore);
        tratto::chevron_destra(
            pittore,
            egui::Rect::from_min_size(
                egui::pos2(rett.right() - 33.1, rett.center().y - 8.05),
                egui::vec2(16.1, 16.1),
            ),
            colore,
        );
        if !abilitato && risposta.hovered() {
            // D2: the hint is a FIXED-seat tooltip,
            // not egui's cursor-chasing one - the style of the
            // census 07 4.2.1.1: the dark #1F242C pill (same in
            // Light and Dark), radius 6, padding 6/10, Inter 400
            // 12 in #F1F3F7, the soft shadow 0 4 12, right-aligned
            // to the door's right edge with 8 of air above it.
            let gallea_tip = galley_semplice(
                ui,
                tooltip.to_owned(),
                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                Color32::from_rgb(241, 243, 247),
            );
            let rett_tip = egui::Rect::from_min_size(
                egui::pos2(
                    rett.right() - gallea_tip.size().x - 20.0,
                    rett.top() - 8.0 - (gallea_tip.size().y + 12.0),
                ),
                egui::vec2(gallea_tip.size().x + 20.0, gallea_tip.size().y + 12.0),
            );
            // The foreground layer: the bar's own clip must never
            // cut the tooltip that speaks ABOVE it.
            let pittore_tip = ui.ctx().layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("tooltip-next"),
            ));
            let ombra = egui::Shadow {
                offset: [0, 4],
                blur: 12,
                spread: 0,
                color: Color32::from_rgba_unmultiplied(16, 24, 40, 46),
            };
            pittore_tip.add(ombra.as_shape(rett_tip, 6.0));
            pittore_tip.rect_filled(rett_tip, 6.0, Color32::from_rgb(31, 36, 44));
            pittore_tip.galley(
                egui::pos2(rett_tip.left() + 10.0, rett_tip.top() + 6.0),
                gallea_tip,
                Color32::from_rgb(241, 243, 247),
            );
        }
        risposta
    }

    /// The veil of the modal dialogs (census 4): the whole window,
    /// title bar included, dimmed; it swallows every click below.
    pub(super) fn velo_modale(&self, ctx: &Context) {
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
    }

    /// The classic modal window (C4): 480 wide, radius 12, no padding
    /// (header, body and footer own their chrome). ONE egui id for the
    /// confirm and the move, so the ask morphs into the progress; the
    /// anchor carries the header drag.
    pub(super) fn finestra_modale(&self) -> egui::Window<'static> {
        egui::Window::new("conferma")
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
    }
}

/// A stroke icon painter (the `tratto` family).
pub(super) type Tratto = fn(&egui::Painter, egui::Rect, Color32);

/// R5: a door of the bars, by RULES (no census widths). The width is
/// pad + [icon + gap] + label + [gap + icon] + pad - the pad includes
/// the border, the label is measured by our fonts. A `larga` door keeps
/// a fixed width and centers its content. The icons register as
/// `{id}.1`, `{id}.2` in reading order.
#[derive(Clone, Copy)]
pub(super) struct Porta<'a> {
    pub(super) id: &'a str,
    pub(super) testo: &'a str,
    pub(super) forte: bool,
    pub(super) sinistra: Option<Tratto>,
    pub(super) destra: Option<Tratto>,
    pub(super) lato_icona: f32,
    pub(super) gap_sinistra: f32,
    pub(super) gap_destra: f32,
    pub(super) pad: f32,
    pub(super) altezza: f32,
    pub(super) larga: Option<f32>,
    pub(super) fondo: Color32,
    pub(super) bordo: Option<Color32>,
    pub(super) colore: Color32,
    pub(super) attiva: bool,
    pub(super) raggio: f32,
    pub(super) corpo: f32,
}

impl<'a> Porta<'a> {
    /// The plain bar door: 44 tall, pad 17 (16 + the 1 px border),
    /// 16 px icons with a gap of 6, the 14 px regular label.
    pub(super) fn barra(id: &'a str, testo: &'a str, fondo: Color32, colore: Color32) -> Self {
        Porta {
            id,
            testo,
            forte: false,
            sinistra: None,
            destra: None,
            lato_icona: 16.1,
            gap_sinistra: 6.0,
            gap_destra: 6.0,
            pad: 17.0,
            altezza: 44.0,
            larga: None,
            fondo,
            bordo: None,
            colore,
            attiva: true,
            raggio: 10.0,
            corpo: 14.0,
        }
    }

    /// The door of a classic-window footer (C4): 40 tall, radius 8,
    /// the 14/600 label, pad 16 (+ the border), icons at a gap of 8.
    pub(super) fn piede(id: &'a str, testo: &'a str, fondo: Color32, colore: Color32) -> Self {
        Porta {
            forte: true,
            lato_icona: 16.0,
            gap_sinistra: 8.0,
            gap_destra: 8.0,
            pad: 16.0,
            altezza: 40.0,
            raggio: 8.0,
            ..Porta::barra(id, testo, fondo, colore)
        }
    }
}

impl Finestra {
    /// The width a `Porta` will take (the same law it paints by).
    pub(super) fn misura_porta(&self, ui: &egui::Ui, p: &Porta<'_>) -> f32 {
        if let Some(larga) = p.larga {
            return larga;
        }
        let famiglia = if p.forte {
            egui::FontFamily::Name("Inter-SemiBold".into())
        } else {
            egui::FontFamily::Proportional
        };
        let testo = galley_semplice(
            ui,
            p.testo.to_owned(),
            egui::FontId::new(p.corpo, famiglia),
            p.colore,
        )
        .size()
        .x;
        let sx = p.sinistra.map_or(0.0, |_| p.lato_icona + p.gap_sinistra);
        let dx = p.destra.map_or(0.0, |_| p.gap_destra + p.lato_icona);
        p.pad + sx + testo + dx + p.pad
    }

    /// Paints one `Porta` at the layout cursor and returns its response.
    pub(super) fn porta(&self, ui: &mut egui::Ui, p: Porta<'_>) -> egui::Response {
        let famiglia = if p.forte {
            egui::FontFamily::Name("Inter-SemiBold".into())
        } else {
            egui::FontFamily::Proportional
        };
        let gallea = galley_semplice(
            ui,
            p.testo.to_owned(),
            egui::FontId::new(p.corpo, famiglia),
            p.colore,
        );
        let sx = p.sinistra.map_or(0.0, |_| p.lato_icona + p.gap_sinistra);
        let dx = p.destra.map_or(0.0, |_| p.gap_destra + p.lato_icona);
        let contenuto = sx + gallea.size().x + dx;
        let largo = p.larga.unwrap_or(p.pad + contenuto + p.pad);
        let (rett, risposta) = ui.allocate_exact_size(
            egui::vec2(largo, p.altezza),
            if p.attiva {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let pittore = ui.painter();
        pittore.rect_filled(rett, p.raggio, p.fondo);
        if let Some(bordo) = p.bordo {
            pittore.rect_stroke(
                rett,
                p.raggio,
                egui::Stroke::new(1.0_f32, bordo),
                egui::StrokeKind::Inside,
            );
        }
        let mut x = if p.larga.is_some() {
            rett.center().x - contenuto / 2.0
        } else {
            rett.left() + p.pad
        };
        let icona = |x: f32| {
            egui::Rect::from_min_size(
                egui::pos2(x, rett.center().y - p.lato_icona / 2.0),
                egui::vec2(p.lato_icona, p.lato_icona),
            )
        };
        let mut n = 0;
        crate::finestra::registro::registra(p.id, rett);
        if let Some(tratto) = p.sinistra {
            let r = icona(x);
            tratto(pittore, r, p.colore);
            n += 1;
            crate::finestra::registro::registra(&format!("{}.{n}", p.id), r);
            x += p.lato_icona + p.gap_sinistra;
        }
        let largo_testo = gallea.size().x;
        pittore.testo_centrato_v(x, rett, gallea, p.colore);
        x += largo_testo;
        if let Some(tratto) = p.destra {
            let r = icona(x + p.gap_destra);
            tratto(pittore, r, p.colore);
            n += 1;
            crate::finestra::registro::registra(&format!("{}.{n}", p.id), r);
        }
        if p.attiva && risposta.hovered() {
            pittore.rect_filled(rett, p.raggio, Color32::from_black_alpha(12));
        }
        risposta
    }

    /// The doors of a classic-window footer (C4), packed from the RIGHT
    /// edge (pad 16, the doors at +13, a gap of 10). `porte` lists them
    /// right to left; the responses come back in the same order.
    pub(super) fn porte_del_piede(
        &self,
        ui: &mut egui::Ui,
        rett_piede: egui::Rect,
        porte: &[Porta<'_>],
    ) -> Vec<egui::Response> {
        let zona = egui::Rect::from_min_max(
            egui::pos2(rett_piede.left() + 16.0, rett_piede.top() + 13.0),
            egui::pos2(rett_piede.right() - 16.0, rett_piede.top() + 53.0),
        );
        let mut risposte = Vec::new();
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(zona)
                .layout(egui::Layout::right_to_left(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for p in porte {
                    risposte.push(self.porta(ui, *p));
                }
            },
        );
        risposte
    }
}

/// The busy spinner as a stroke icon: a rotating arc (the repaint keeps
/// it alive).
pub(super) fn spinner(pittore: &egui::Painter, rett: egui::Rect, colore: Color32) {
    pittore.ctx().request_repaint();
    let centro = rett.center();
    let raggio = rett.width() / 2.0 - 1.0;
    let inizio = pittore.ctx().input(|i| i.time) as f32 * 4.0;
    let mut precedente: Option<egui::Pos2> = None;
    for k in 0..=10 {
        let angolo = inizio + (k as f32 / 10.0) * 4.4;
        let punto = egui::pos2(
            centro.x + angolo.cos() * raggio,
            centro.y + angolo.sin() * raggio,
        );
        if let Some(prima) = precedente {
            pittore.line_segment([prima, punto], egui::Stroke::new(2.6_f32, colore));
        }
        precedente = Some(punto);
    }
}

/// The list scrollbar law (§3.2 of PIANO-ELENCO-E-OPZIONI, the
/// user's voce 12: «la barra non c'è e quindi a prima vista sembra
/// statica»). The bar is VISIBLE when the rows exceed the height,
/// but it FLOATS over the census layout — it allocates no width, so
/// the pinned full-width cells never move. The T15w solid law (a
/// bar that owns its space) contradicted the census measure (the
/// solid bar would eat 9.4 of the cells' width); the floating law
/// satisfies both: 8 wide AT REST too (never the hairline the eye
/// never finds), 2 of air from the content, transparent track. The
/// handle speaks the `faint` token at FULL opacity — egui's
/// `gamma_multiply` darkens the RGB by the opacity factor, so a
/// 0.6-resting `strong` handle lands at #343A43 on a #313741 card,
/// invisible; `faint` solid is visible on both themes. Returns what
/// it replaced: hand it to [`ripristina_barra_elenco`] after the
/// list is painted (`end` reads the style of the outer ui).
pub(super) fn legge_barra_elenco(
    ui: &mut egui::Ui,
    maniglia: egui::Color32,
) -> (egui::style::ScrollStyle, [egui::Color32; 3]) {
    let precedente_scroll = ui.style().spacing.scroll;
    let mut s = precedente_scroll;
    s.floating = true;
    s.floating_allocated_width = 0.0;
    s.bar_width = 8.0;
    s.floating_width = 8.0;
    s.bar_inner_margin = 2.0;
    s.bar_outer_margin = 0.0;
    s.foreground_color = true;
    s.dormant_background_opacity = 0.0;
    s.active_background_opacity = 0.0;
    s.interact_background_opacity = 0.0;
    s.dormant_handle_opacity = 1.0;
    s.active_handle_opacity = 1.0;
    s.interact_handle_opacity = 1.0;
    ui.style_mut().spacing.scroll = s;
    let precedente_fg = [
        ui.style().visuals.widgets.inactive.fg_stroke.color,
        ui.style().visuals.widgets.hovered.fg_stroke.color,
        ui.style().visuals.widgets.active.fg_stroke.color,
    ];
    {
        let st = ui.style_mut();
        st.visuals.widgets.inactive.fg_stroke.color = maniglia;
        st.visuals.widgets.hovered.fg_stroke.color = maniglia;
        st.visuals.widgets.active.fg_stroke.color = maniglia;
    }
    (precedente_scroll, precedente_fg)
}

/// Restores what [`legge_barra_elenco`] replaced.
pub(super) fn ripristina_barra_elenco(
    ui: &mut egui::Ui,
    precedente: (egui::style::ScrollStyle, [egui::Color32; 3]),
) {
    ui.style_mut().spacing.scroll = precedente.0;
    let st = ui.style_mut();
    st.visuals.widgets.inactive.fg_stroke.color = precedente.1[0];
    st.visuals.widgets.hovered.fg_stroke.color = precedente.1[1];
    st.visuals.widgets.active.fg_stroke.color = precedente.1[2];
}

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
//! The DOC collages of the manual: the census pages that lay real
//! components on a documentation grid. Screen 07
//! («dettagli - flag disabilitato, toast, About») is a three-column
//! page - the Output panel in its doc variant, the view-switch toast
//! pill, the About card - each painted with the numbers of
//! `manuale/dati/07-details-disabled-flag-toast-about.json`.
//!
//! The page exists ONLY behind `feature = "mockup"`: the real app
//! never shows these columns side by side; the census measures the
//! components at doc positions and this paint speaks them, so the
//! NRT can verify the geometry (the internals ride the same fonts
//! and tokens of the real passes - `prepara` applies them).

use eframe::egui::{self, Color32, Context, Pos2, Rect, Vec2};

use super::galley_semplice;
use crate::finestra::{Finestra, registro};
use crate::tratto;

impl Finestra {
    /// Screen 07: the details collage (Output doc panel, toast,
    /// About). Two passes of this give the registry a stable paint.
    pub fn giro_collage_dettagli(&mut self, ctx: &Context) {
        self.prepara(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(self.token.bg))
            .show(ctx, |ui| {
                self.collage_uscita(ui);
                self.collage_toast(ui);
                self.collage_about(ui);
                self.collage_next(ui);
            });
    }

    /// Column 4 (census 07, group 4): the WIZARD NEXT law of C2 —
    /// the dark tooltip pill over the disabled gray door, the
    /// enabled light-blue one beside.
    fn collage_next(&self, ui: &mut egui::Ui) {
        registro::registra(
            "4",
            Rect::from_min_size(Pos2::new(48.0, 507.69), Vec2::new(1184.0, 150.0)),
        );
        parola(
            ui,
            "4.1",
            Rect::from_min_size(Pos2::new(48.0, 507.69), Vec2::new(1184.0, 15.0)),
            "WIZARD \u{AB}NEXT\u{BB} \u{2014} DISABLED (GREY + TOOLTIP ON HOVER) \u{B7} ENABLED (LIGHT BLUE)",
            egui::FontId::new(12.0, egui::FontFamily::Name("Inter-SemiBold".into())),
            self.token.muted,
        );
        // The chrome card (census 4.2): radius 14.
        let card = Rect::from_min_size(Pos2::new(48.0, 536.69), Vec2::new(1184.0, 121.0));
        ui.painter().rect_filled(card, 14.0, self.token.chrome);
        registro::registra("4.2", card);
        // The disabled sample group (census 4.2.1): the tooltip pill
        // and the door.
        registro::registra(
            "4.2.1",
            Rect::from_min_size(Pos2::new(73.0, 557.69), Vec2::new(176.5, 79.0)),
        );
        // The tooltip pill (census 4.2.1.1): the dark #1F242C card,
        // radius 6, the light word centered.
        let pill = Rect::from_min_size(Pos2::new(73.0, 557.69), Vec2::new(176.5, 27.0));
        ui.painter()
            .rect_filled(pill, 6.0, Color32::from_rgb(31, 36, 44));
        let gallea_pill = galley_semplice(
            ui,
            self.tr.add_to_continue().to_owned(),
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
            Color32::from_rgb(241, 243, 247),
        );
        ui.painter().galley(
            Pos2::new(
                pill.center().x - gallea_pill.size().x / 2.0,
                pill.center().y - gallea_pill.size().y / 2.0,
            ),
            gallea_pill,
            Color32::from_rgb(241, 243, 247),
        );
        registro::registra("4.2.1.1", pill);
        // The disabled door (census 4.2.1.2) - the same porta_next
        // of the bar, gray with its live hover tooltip, scoped at
        // its absolute census seat.
        let mut risposta_dis = None;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_size(
                Pos2::new(162.17, 592.69),
                Vec2::new(87.33, 44.0),
            )),
            |ui| {
                risposta_dis = Some(self.porta_next(ui, false, self.tr.add_to_continue()));
            },
        );
        if let Some(risposta) = risposta_dis {
            registro::registra("4.2.1.2", risposta.rect);
            registro::registra(
                "4.2.1.2.1",
                Rect::from_min_size(
                    Pos2::new(
                        risposta.rect.right() - 33.1,
                        risposta.rect.center().y - 8.05,
                    ),
                    Vec2::new(16.0, 16.0),
                ),
            );
        }
        // The enabled door (census 4.2.2): the light-blue state.
        let mut risposta_ab = None;
        ui.scope_builder(
            egui::UiBuilder::new().max_rect(Rect::from_min_size(
                Pos2::new(313.5, 592.69),
                Vec2::new(87.75, 44.0),
            )),
            |ui| {
                risposta_ab = Some(self.porta_next(ui, true, self.tr.add_to_continue()));
            },
        );
        if let Some(risposta) = risposta_ab {
            registro::registra("4.2.2", risposta.rect);
            registro::registra(
                "4.2.2.1",
                Rect::from_min_size(
                    Pos2::new(
                        risposta.rect.right() - 33.1,
                        risposta.rect.center().y - 8.05,
                    ),
                    Vec2::new(16.0, 16.0),
                ),
            );
        }
    }

    /// Column 1: the Output panel in its doc variant (no Mode
    /// section - the census page crops to the destination and the
    /// flags; padding 20, radius 14).
    fn collage_uscita(&self, ui: &mut egui::Ui) {
        let x = 48.0;
        didascalia(
            ui,
            "1",
            "1.1",
            x,
            333.39,
            "CLEAR FLAG - SAME FOLDER AS SOURCE",
            self.token.muted,
        );
        // The panel card (census 1.2).
        let card = Rect::from_min_size(Pos2::new(x, 77.0), Vec2::new(373.33, 304.39));
        ui.painter().rect_filled(card, 14.0, self.token.card);
        ui.painter().rect_stroke(
            card,
            14.0,
            egui::Stroke::new(1.0_f32, self.token.border),
            egui::StrokeKind::Inside,
        );
        registro::registra("1.2", card);
        // The section title (census 1.2.1: 15 px semibold).
        parola(
            ui,
            "1.2.1",
            Rect::from_min_size(Pos2::new(69.0, 98.0), Vec2::new(331.33, 19.0)),
            self.tr.output_title(),
            egui::FontId::new(15.0, egui::FontFamily::Name("Inter-SemiBold".into())),
            self.token.text,
        );
        // The Destination group (census 1.2.2).
        let gruppo_dest = Rect::from_min_size(Pos2::new(69.0, 135.0), Vec2::new(331.33, 65.0));
        registro::registra("1.2.2", gruppo_dest);
        parola(
            ui,
            "1.2.2.1",
            Rect::from_min_size(gruppo_dest.left_top(), Vec2::new(331.33, 15.0)),
            self.tr.output_destination(),
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
            self.token.muted,
        );
        // The destination box (census 1.2.2.2: field fill, radius 10).
        let box_dest = Rect::from_min_size(Pos2::new(69.0, 158.0), Vec2::new(331.33, 42.0));
        ui.painter().rect_filled(box_dest, 10.0, self.token.field);
        ui.painter().rect_stroke(
            box_dest,
            10.0,
            egui::Stroke::new(1.0_f32, self.token.border),
            egui::StrokeKind::Inside,
        );
        registro::registra("1.2.2.2", box_dest);
        parola(
            ui,
            "1.2.2.2.1",
            Rect::from_min_size(Pos2::new(82.0, 171.0), Vec2::new(228.38, 16.0)),
            self.tr.output_same_folder(),
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            self.token.text,
        );
        // The Choose door (census 1.2.2.2.2).
        let scegli = Rect::from_min_size(Pos2::new(318.38, 163.0), Vec2::new(76.95, 32.0));
        ui.painter().rect_filled(scegli, 7.0, self.token.card);
        ui.painter().rect_stroke(
            scegli,
            7.0,
            egui::Stroke::new(1.0_f32, self.token.border),
            egui::StrokeKind::Inside,
        );
        parola(
            ui,
            "1.2.2.2.2",
            scegli,
            self.tr.action_choose(),
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
            self.token.text,
        );
        // The Existing files group (census 1.2.3).
        let gruppo_esistenti =
            Rect::from_min_size(Pos2::new(69.0, 218.0), Vec2::new(331.33, 142.39));
        registro::registra("1.2.3", gruppo_esistenti);
        parola(
            ui,
            "1.2.3.1",
            Rect::from_min_size(gruppo_esistenti.left_top(), Vec2::new(72.52, 15.0)),
            self.tr.existing_title(),
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
            self.token.muted,
        );
        // The overwrite row (census 1.2.3.2): the checkbox is ON.
        let riga_sovrascrive = Rect::from_min_size(Pos2::new(69.0, 243.0), Vec2::new(331.33, 33.0));
        registro::registra("1.2.3.2", riga_sovrascrive);
        casella(
            ui,
            "1.2.3.2.1",
            Rect::from_min_size(Pos2::new(69.0, 244.0), Vec2::new(16.0, 16.0)),
            true,
            true,
            &self.token,
        );
        // R5: the text column runs from +28 to the row's end.
        let largo_testi = riga_sovrascrive.right() - 97.0;
        let gruppo_sovrascrive =
            Rect::from_min_size(Pos2::new(97.0, 243.0), Vec2::new(largo_testi, 33.0));
        registro::registra("1.2.3.2.2", gruppo_sovrascrive);
        parola(
            ui,
            "1.2.3.2.2.1",
            Rect::from_min_size(gruppo_sovrascrive.left_top(), Vec2::new(largo_testi, 16.0)),
            self.tr.existing_overwrite(),
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            self.token.text,
        );
        parola(
            ui,
            "1.2.3.2.2.2",
            Rect::from_min_size(Pos2::new(97.0, 261.0), Vec2::new(largo_testi, 15.0)),
            self.tr.existing_overwrite_desc(),
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
            self.token.muted,
        );
        // The clear row (census 1.2.3.3): the checkbox is OFF and
        // DISABLED (same-folder destination), the info note speaks.
        let riga_pulisce = Rect::from_min_size(Pos2::new(69.0, 288.0), Vec2::new(331.33, 72.39));
        registro::registra("1.2.3.3", riga_pulisce);
        casella(
            ui,
            "1.2.3.3.1",
            Rect::from_min_size(Pos2::new(69.0, 289.0), Vec2::new(16.0, 16.0)),
            false,
            false,
            &self.token,
        );
        let gruppo_pulisce = Rect::from_min_size(Pos2::new(97.0, 288.0), Vec2::new(303.33, 72.39));
        registro::registra("1.2.3.3.2", gruppo_pulisce);
        parola(
            ui,
            "1.2.3.3.2.1",
            Rect::from_min_size(gruppo_pulisce.left_top(), Vec2::new(303.33, 16.0)),
            self.tr.existing_clear(),
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            self.token.faint,
        );
        // The note (census 1.2.3.3.2.2): the info circle at its left,
        // the wrapped words beside it.
        let nota = Rect::from_min_size(Pos2::new(97.0, 310.0), Vec2::new(303.33, 50.39));
        registro::registra("1.2.3.3.2.2", nota);
        let info = Rect::from_min_size(Pos2::new(97.0, 311.0), Vec2::new(14.0, 14.0));
        tratto::info(ui.painter(), info, self.token.muted);
        registro::registra("1.2.3.3.2.2.1", info);
        paragrafo(
            ui,
            "",
            &Rect::from_min_size(Pos2::new(117.0, 310.0), Vec2::new(283.33, 50.39)),
            self.tr.existing_clear_disabled(),
            egui::FontId::new(12.0, egui::FontFamily::Proportional),
            self.token.muted,
        );
    }

    /// Column 2: the toast card with the view-switch pill riding at
    /// its foot (census 2.x).
    fn collage_toast(&self, ui: &mut egui::Ui) {
        let x = 453.33;
        didascalia(
            ui,
            "2",
            "2.1",
            x,
            329.0,
            "FIRST VIEW SWITCH - TOAST (AUTO-HIDES)",
            self.token.muted,
        );
        // The card (census 2.2: chrome fill, radius 14).
        let card = Rect::from_min_size(Pos2::new(x, 77.0), Vec2::new(373.33, 300.0));
        ui.painter().rect_filled(card, 14.0, self.token.chrome);
        ui.painter().rect_stroke(
            card,
            14.0,
            egui::Stroke::new(1.0_f32, self.token.border),
            egui::StrokeKind::Inside,
        );
        registro::registra("2.2", card);
        // The pill (census 2.2.1): the dark toast, pinned at the
        // doc position.
        let pill = Rect::from_min_size(Pos2::new(474.33, 295.63), Vec2::new(331.33, 60.38));
        ui.painter()
            .rect_filled(pill, 12.0, Color32::from_rgb(0x1F, 0x24, 0x2C));
        registro::registra("2.2.1", pill);
        // The layout icon (census 2.2.1.1: 18 px).
        let icona = Rect::from_min_size(Pos2::new(490.33, 316.81), Vec2::new(18.0, 18.0));
        tratto::colonne(ui.painter(), icona, Color32::from_rgb(0x8E, 0xA6, 0xFF));
        registro::registra("2.2.1.1", icona);
        // The words (census 2.2.1.2: the box 233.3 x 36.4, two
        // lines of 13 on the light-on-dark color).
        let parole = Rect::from_min_size(Pos2::new(520.33, 307.63), Vec2::new(233.3, 36.4));
        paragrafo(
            ui,
            "",
            &parole,
            self.tr.toast_view_switch(),
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            Color32::from_rgb(0xF1, 0xF3, 0xF7),
        );
        registro::registra("2.2.1.2", parole);
        // The dismiss door (census 2.2.1.3: 32 x 32 with the 14 px x).
        let chiudi = Rect::from_min_size(Pos2::new(765.66, 309.81), Vec2::new(32.0, 32.0));
        registro::registra("2.2.1.3", chiudi);
        tratto::x(
            ui.painter(),
            Rect::from_center_size(chiudi.center(), Vec2::new(14.0, 14.0)),
            Color32::from_rgb(0xC3, 0xCA, 0xD6),
        );
        registro::registra(
            "2.2.1.3.1",
            Rect::from_center_size(chiudi.center(), Vec2::new(14.0, 14.0)),
        );
    }

    /// Column 3: the About card (census 3.x) - the same content of
    /// the real popover, stretched to the doc column.
    fn collage_about(&self, ui: &mut egui::Ui) {
        let x = 858.66;
        didascalia(
            ui,
            "3",
            "3.1",
            x,
            299.0,
            "ABOUT - OPENS FROM THE LOGO",
            self.token.muted,
        );
        // The card (census 3.2: padding 22, radius 14).
        let card = Rect::from_min_size(Pos2::new(x, 77.0), Vec2::new(373.34, 270.0));
        ui.painter().rect_filled(card, 14.0, self.token.card);
        ui.painter().rect_stroke(
            card,
            14.0,
            egui::Stroke::new(1.0_f32, self.token.border),
            egui::StrokeKind::Inside,
        );
        registro::registra("3.2", card);
        // The header (census 3.2.1): the 40 px logo square beside
        // the name and the version.
        let intestazione = Rect::from_min_size(Pos2::new(881.66, 100.0), Vec2::new(327.34, 40.0));
        registro::registra("3.2.1", intestazione);
        let quadrato = Rect::from_min_size(intestazione.left_top(), Vec2::new(40.0, 40.0));
        ui.painter().rect_filled(quadrato, 11.0, self.token.accent);
        registro::registra("3.2.1.1", quadrato);
        tratto::fulmine(
            ui.painter(),
            Rect::from_center_size(quadrato.center(), Vec2::new(20.0, 20.0)),
            self.token.on_accent,
        );
        registro::registra(
            "3.2.1.1.1",
            Rect::from_center_size(quadrato.center(), Vec2::new(20.0, 20.0)),
        );
        // The name and the version (census 3.2.1.2).
        let nome_versione = Rect::from_min_size(Pos2::new(933.66, 102.0), Vec2::new(118.3, 36.0));
        registro::registra("3.2.1.2", nome_versione);
        parola(
            ui,
            "3.2.1.2.1",
            Rect::from_min_size(nome_versione.left_top(), Vec2::new(118.3, 20.0)),
            crate::texts::app_name(),
            egui::FontId::new(16.0, egui::FontFamily::Name("Inter-Bold".into())),
            self.token.text,
        );
        parola(
            ui,
            "3.2.1.2.2",
            Rect::from_min_size(Pos2::new(933.66, 124.0), Vec2::new(118.3, 14.0)),
            &self.tr.about_version(env!("CARGO_PKG_VERSION")),
            egui::FontId::new(12.0, egui::FontFamily::Monospace),
            self.token.muted,
        );
        // The description (census 3.2.2: two lines of 13).
        paragrafo(
            ui,
            "3.2.2",
            &Rect::from_min_size(Pos2::new(881.66, 158.0), Vec2::new(327.34, 39.0)),
            self.tr.about_description(),
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            self.token.muted,
        );
        // The info table (census 3.2.3: hairline border, radius 10).
        let tabella = Rect::from_min_size(Pos2::new(881.66, 215.0), Vec2::new(327.34, 75.0));
        ui.painter().rect_stroke(
            tabella,
            10.0,
            egui::Stroke::new(1.0_f32, self.token.soft),
            egui::StrokeKind::Inside,
        );
        registro::registra("3.2.3", tabella);
        // Row 1 (census 3.2.3.1): License / AGPL-3.0 with the
        // separator under it.
        let riga_licenza = Rect::from_min_size(Pos2::new(882.66, 216.0), Vec2::new(325.34, 37.0));
        registro::registra("3.2.3.1", riga_licenza);
        ui.painter().line_segment(
            [
                Pos2::new(tabella.left(), riga_licenza.bottom()),
                Pos2::new(tabella.right(), riga_licenza.bottom()),
            ],
            egui::Stroke::new(1.0_f32, self.token.soft),
        );
        parola(
            ui,
            "3.2.3.1.1",
            Rect::from_min_size(Pos2::new(894.66, 226.0), Vec2::new(47.64, 16.0)),
            self.tr.about_license(),
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            self.token.muted,
        );
        parola(
            ui,
            "3.2.3.1.2",
            Rect::from_min_size(Pos2::new(1137.13, 226.0), Vec2::new(58.88, 16.0)),
            "AGPL-3.0",
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            self.token.text,
        );
        // Row 2 (census 3.2.3.2): Source code / GitHub.
        let riga_sorgente = Rect::from_min_size(Pos2::new(882.66, 253.0), Vec2::new(325.34, 36.0));
        registro::registra("3.2.3.2", riga_sorgente);
        parola(
            ui,
            "3.2.3.2.1",
            Rect::from_min_size(Pos2::new(894.66, 263.0), Vec2::new(77.94, 16.0)),
            self.tr.about_source(),
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            self.token.muted,
        );
        parola(
            ui,
            "3.2.3.2.2",
            Rect::from_min_size(Pos2::new(1139.45, 263.0), Vec2::new(56.55, 16.0)),
            "GitHub \u{2197}",
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            self.token.accent,
        );
        // The third-party row (census 3.2.4).
        parola(
            ui,
            "3.2.4",
            Rect::from_min_size(Pos2::new(881.66, 308.0), Vec2::new(327.34, 16.0)),
            self.tr.about_third_party(),
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            self.token.accent,
        );
    }
}

/// The caption of a doc column (census x.1): Inter 600 12 muted on a
/// full-column box, and the group box that owns the whole column.
fn didascalia(
    ui: &mut egui::Ui,
    gruppo: &str,
    id: &str,
    x: f32,
    altezza_gruppo: f32,
    testo: &str,
    colore: Color32,
) {
    registro::registra(
        gruppo,
        Rect::from_min_size(Pos2::new(x, 48.0), Vec2::new(373.33, altezza_gruppo)),
    );
    let rett = Rect::from_min_size(Pos2::new(x, 48.0), Vec2::new(373.33, 15.0));
    let gallea = galley_semplice(
        ui,
        testo.to_owned(),
        egui::FontId::new(12.0, egui::FontFamily::Name("Inter-SemiBold".into())),
        colore,
    );
    ui.painter().galley(rett.left_top(), gallea, colore);
    registro::registra(id, rett);
}

/// A single-line word in its census box (vertically centered, no
/// wrap): the box is the law, the galley rides inside it.
fn parola(
    ui: &mut egui::Ui,
    id: &str,
    rett: Rect,
    testo: &str,
    font: egui::FontId,
    colore: Color32,
) {
    let gallea = galley_semplice(ui, testo.to_owned(), font, colore);
    ui.painter().galley(
        Pos2::new(rett.left(), rett.center().y - gallea.size().y / 2.0),
        gallea,
        colore,
    );
    if !id.is_empty() {
        registro::registra(id, rett);
    }
}

/// A wrapped paragraph in its census box: the mockup line-heights
/// (18.2/19.5) are CSS air our galley cannot speak - the box is the
/// law, the galley rides centered inside it.
#[allow(clippy::too_many_arguments)]
fn paragrafo(
    ui: &mut egui::Ui,
    id: &str,
    rett: &Rect,
    testo: &str,
    font: egui::FontId,
    colore: Color32,
) {
    let gallea = ui.fonts(|fonti| fonti.layout(testo.to_owned(), font, colore, rett.width()));
    ui.painter().galley(
        Pos2::new(rett.left(), rett.center().y - gallea.size().y / 2.0),
        gallea,
        colore,
    );
    if !id.is_empty() {
        registro::registra(id, *rett);
    }
}

/// The 16 px census checkbox: accent fill with the stroke check when
/// on, the quiet field with its border when off or disabled.
fn casella(
    ui: &mut egui::Ui,
    id: &str,
    rett: Rect,
    spuntata: bool,
    abilitata: bool,
    token: &crate::tema::Token,
) {
    ui.painter().rect_filled(
        rett,
        4.0,
        if spuntata && abilitata {
            token.accent
        } else {
            token.field
        },
    );
    ui.painter().rect_stroke(
        rett,
        4.0,
        egui::Stroke::new(1.0_f32, if abilitata { token.border } else { token.soft }),
        egui::StrokeKind::Inside,
    );
    if spuntata && abilitata {
        tratto::spunta(
            ui.painter(),
            Rect::from_center_size(rett.center(), Vec2::new(10.0, 10.0)),
            token.on_accent,
        );
    }
    registro::registra(id, rett);
}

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

//! The custom title bar: logo/About door, layout selector, step indicator, language, theme, window commands.

use super::*;

impl Finestra {
    /// The custom title bar; returns the logo rect (the About close reads it).
    pub(super) fn barra_del_titolo(&mut self, ctx: &Context) -> egui::Rect {
        // The output zone. Single screen (§6.1/§6.4): the Output card
        // on the RIGHT of the list. Wizard: the T15x bottom stack
        // (UX05 owns its own review screen).
        // The title bar (UX03, §3): the chrome of the window - the
        // system decorations are gone (`main` builds the viewport
        // undecorated), this bar owns the whole top of the window.
        // From the left: the logo (the About door) and the name, the
        // layout selector, then the step indicator of the wizard (the
        // Single screen leaves the center free - drag space), and on
        // the right the language menu, the theme toggle and the three
        // window commands. The bar wears `chrome`, the border below
        // speaks `border`.
        // The logo rect of the pass: the About close reads it (the
        // logo toggles, its click must not close the popover).
        let mut rett_logo = egui::Rect::ZERO;
        // The manual: wizard bar 52 + 1 border = 53; single screen 48 + 1 = 49.
        let altezza_barra = if self.preferenze.layout == Layout::SingleScreen {
            49.0
        } else {
            53.0
        };
        egui::TopBottomPanel::top("titolo")
            .exact_height(altezza_barra)
            .frame(
                egui::Frame::NONE
                    // Manual §8 (30 nov 2026): "barre del titolo e di
                    // navigazione del wizard su `chrome`" - both bars
                    // speak chrome now, single and wizard alike.
                    // The bottom border is painted BY HAND below: a
                    // frame stroke overflows the panel by its width
                    // and the central panel started 2 px low (the
                    // census wants the cards at y 77, not 79).
                    .fill(self.token.chrome)
                    .inner_margin(egui::Margin::symmetric(10, 0)),
            )
            .show(ctx, |ui| {
                // The bar strip in ABSOLUTE terms: the clip rect IS
                // the panel (0..53) - the content max_rect rides +1
                // (the stroke) and the census wants y 0.
                let striscia_barra = ui.clip_rect();
                // The hand-painted bottom border (census: the bar is
                // 52 of chrome + 1 of border = 53).
                ui.painter().line_segment(
                    [
                        egui::pos2(
                            striscia_barra.left(),
                            striscia_barra.bottom() - 0.5,
                        ),
                        egui::pos2(
                            striscia_barra.right(),
                            striscia_barra.bottom() - 0.5,
                        ),
                    ],
                    egui::Stroke::new(1.0_f32, self.token.border),
                );
                // The NRT registry: the bar rect (manual "1", border
                // included in the height). exact_height speaks the
                // total: 52 content + 1 border = 53.
                crate::finestra::registro::registra("1", striscia_barra);
                // The census group boxes: the two bar groups ride
                // 432.45-wide flex boxes at the margins (1.1 from x
                // 10, 1.3 ending at the window edge) - the step
                // span below centers on what they leave. The SINGLE
                // screen speaks a different census: bar 49, the
                // groups at +6, the left one 627 wide (no steps to
                // leave room for) and the right cluster numbered
                // 1.2 (the steps own 1.2 on the wizard).
                let single = self.preferenze.layout == Layout::SingleScreen;
                let id_destro = if single { "1.2" } else { "1.3" };
                // The B1 law (01/12/2026): the cluster boxes grow half
                // of the extra width - the census reads 432.45/627 at
                // 1280 and 512.45/707 at 1440.
                let base_cluster = if single { 627.0 } else { 432.45 };
                let largo_cluster =
                    base_cluster + (striscia_barra.width() - 1280.0).max(0.0) * 0.5;
                crate::finestra::registro::registra(
                    "1.1",
                    egui::Rect::from_min_size(
                        egui::pos2(
                            striscia_barra.left() + 10.0,
                            striscia_barra.top() + if single { 6.0 } else { 8.0 },
                        ),
                        egui::vec2(largo_cluster, 36.0),
                    ),
                );
                crate::finestra::registro::registra(
                    id_destro,
                    egui::Rect::from_min_size(
                        egui::pos2(
                            striscia_barra.right() - largo_cluster,
                            striscia_barra.top(),
                        ),
                        egui::vec2(
                            largo_cluster,
                            if single { 48.0 } else { 52.0 },
                        ),
                    ),
                );
                // The manual: the left group (About, selector) and
                // the language/theme cluster ride a 36-tall band at
                // y 8 (a 34-tall button centers to y 9, the census
                // law); the window commands ride y 0 for the FULL
                // content height (52).
                let altezza_contenuto = striscia_barra.height() - 1.0;
                // The three zones of the bar: the left group (logo,
                // name, layout selector), the right cluster (language,
                // theme, window commands) and the free center between
                // them (step indicator + drag zone) - painted AFTER,
                // over what the two groups leave free.
                let mut fine_sinistra = 0.0;
                let mut bordo_cluster = striscia_barra.right() - 170.0;
                // The commands hug the window's right edge (census:
                // close ends AT 1280, no margin).
                let rett_comandi = egui::Rect::from_min_max(
                    egui::pos2(
                        striscia_barra.right() - 150.0,
                        striscia_barra.top(),
                    ),
                    egui::pos2(
                        striscia_barra.right(),
                        striscia_barra.top() + altezza_contenuto,
                    ),
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(rett_comandi)
                        .layout(egui::Layout::right_to_left(egui::Align::Min)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        // Close: a 46×52 hit area with the stroke ×
                        // (mockup §4.10 - plain typography is gone;
                        // manual 1.3.5: 46 x the full bar height).
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(46.0, altezza_contenuto), egui::Sense::click());
                        crate::finestra::registro::registra(&format!("{id_destro}.5"), rett);
                        tratto::x(
                            ui.painter(),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{id_destro}.5.1"),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                        );
                        if risposta.hovered() {
                            ui.painter().rect_filled(
                                rett,
                                0.0,
                                Color32::from_rgba_unmultiplied(201, 53, 58, 28),
                            );
                        }
                        if risposta.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        ui.add_space(6.0);
                        // Maximize: the icon speaks the STATE (the
                        // restore squares when the window already
                        // rides the whole screen - the user's review,
                        // 29 nov 2026).
                        let massimizzata_ora = ctx
                            .input(|i| i.viewport().maximized)
                            .unwrap_or(false);
                        let icona_max = if massimizzata_ora {
                            tratto::ripristina
                        } else {
                            tratto::massimizza
                        };
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(46.0, altezza_contenuto), egui::Sense::click());
                        crate::finestra::registro::registra(&format!("{id_destro}.4"), rett);
                        icona_max(
                            ui.painter(),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{id_destro}.4.1"),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                        );
                        if risposta.hovered() {
                            ui.painter()
                                .rect_filled(rett, 0.0, Color32::from_black_alpha(10));
                        }
                        if risposta.clicked() {
                            let massimizzata =
                                ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!massimizzata));
                        }
                        ui.add_space(6.0);
                        // Minimize (manual 1.3.3).
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(46.0, altezza_contenuto), egui::Sense::click());
                        crate::finestra::registro::registra(&format!("{id_destro}.3"), rett);
                        tratto::minimizza(
                            ui.painter(),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            &format!("{id_destro}.3.1"),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(10.0, 10.0)),
                        );
                        if risposta.hovered() {
                            ui.painter()
                                .rect_filled(rett, 0.0, Color32::from_black_alpha(10));
                        }
                        if risposta.clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                    },
                );
                // The left group (manual 1.1): About + selector on a
                // 36-tall band at y 8, from the bar's left margin
                // (y 6 on the 49-tall single bar).
                let riga_sinistra = egui::Rect::from_min_max(
                    egui::pos2(
                        striscia_barra.left() + 10.0,
                        striscia_barra.top() + if single { 6.0 } else { 8.0 },
                    ),
                    egui::pos2(
                        striscia_barra.right() - 170.0,
                        striscia_barra.top() + if single { 42.0 } else { 44.0 },
                    ),
                );
                ui.scope_builder(
                    egui::UiBuilder::new()
                        .max_rect(riga_sinistra)
                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                    |ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        // The About door (manual 1.1.1: content-sized
                    // 142.9x34 - padding 0/8, the 22 px square, gap
                    // 10, the name 600/13; the fixed 186 was a
                    // phantom). ONE 34 px transparent button - the
    // 22 px accent square with the stroke bolt, the product name
    // 600/13 beside it (the name speaks the app_name key of §3.1 -
    // never written by hand).
                    let risposta_logo = {
                        let font = egui::FontId::new(
                            13.0,
                            egui::FontFamily::Name("Inter-SemiBold".into()),
                        );
                        let nome = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                crate::texts::app_name().to_owned(),
                                font,
                                self.token.text,
                            )
                        });
                        // The census 1.1.1: 142.86 wide - our
                        // SemiBold 13 measures ~2 wider than the
                        // mockup's, the trailing pad shrinks to 6 to
                        // stay inside the ±2.
                        let largo_about = 8.0 + 22.0 + 10.0 + nome.size().x + 6.0;
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(largo_about, 34.0), egui::Sense::click());
                        let pittore = ui.painter();
                        if risposta.hovered() {
                            pittore.rect_filled(rett, 8.0, self.token.field);
                        }
                        let quadrato = egui::Rect::from_min_size(
                            egui::pos2(rett.left() + 8.0, rett.center().y - 11.0),
                            egui::vec2(22.0, 22.0),
                        );
                        pittore.rect_filled(quadrato, 6.0, self.token.accent);
                        tratto::fulmine(
                            pittore,
                            egui::Rect::from_center_size(quadrato.center(), egui::vec2(12.0, 12.0)),
                            self.token.on_accent,
                        );
                        crate::finestra::registro::registra(
                            "1.1.1.1.1",
                            egui::Rect::from_center_size(quadrato.center(), egui::vec2(12.0, 12.0)),
                        );
                        pittore.galley(
                            egui::pos2(
                                quadrato.right() + 10.0,
                                rett.center().y - nome.size().y / 2.0,
                            ),
                            nome,
                            self.token.text,
                        );
                        crate::finestra::registro::registra("1.1.1", rett);
                        crate::finestra::registro::registra("1.1.1.1", quadrato);
                        risposta
                    };
                    // The logo TOGGLES the About popover (§9.3): the
                    // click that opens it must not close it again on
                    // the same release.
                    if risposta_logo.clicked() {
                        self.about_aperto = !self.about_aperto;
                    }
                    // The popover closes on a click outside BOTH its
                    // rect and the logo (the About block reads this).
                    rett_logo = risposta_logo.rect;
                    ui.add_space(12.0);
                    // The layout selector (manual 1.1.2: 206x36,
                    // content-sized): ONE segmented control (mockup:
                    // container radius 9, field fill, border, 3 px
                    // padding; the voices 28 px, radius 6; the active
                    // one filled with card and a hairline).
                    let selettore = egui::Frame::NONE
                        .fill(self.token.field)
                        .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                        .corner_radius(9.0)
                        .inner_margin(egui::Margin::same(3))
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            // The census voices ride 28 tall: egui's
                            // interact_size (36) would floor them
                            // higher, the button padding speaks the
                            // census air (~11.3 per side).
                            ui.style_mut().spacing.button_padding = egui::vec2(11.3, 4.0);
                            ui.style_mut().spacing.interact_size = egui::vec2(36.0, 28.0);
                            ui.horizontal(|ui| {
                                for (layout, nome) in [
                                    (Layout::StepByStep, self.tr.layout_step_by_step()),
                                    (Layout::SingleScreen, self.tr.layout_single_screen()),
                                ] {
                                    let attivo = self.preferenze.layout == layout;
                                    let voce = egui::Button::new(
                                        egui::RichText::new(nome).size(12.0).color(if attivo {
                                            self.token.text
                                        } else {
                                            self.token.muted
                                        }),
                                    )
                                    .min_size(egui::vec2(0.0, 28.0))
                                    .corner_radius(6.0)
                                    .fill(if attivo {
                                        self.token.card
                                    } else {
                                        Color32::TRANSPARENT
                                    })
                                    .stroke(egui::Stroke::NONE);
                                    let risposta_voce = ui.add(voce);
                                    // The census ids speak the POSITION
                                    // (1.1.2.1 Step by step, 1.1.2.2
                                    // Single screen), not the state.
                                    crate::finestra::registro::registra(
                                        if layout == Layout::StepByStep {
                                            "1.1.2.1"
                                        } else {
                                            "1.1.2.2"
                                        },
                                        risposta_voce.rect,
                                    );
                                    if risposta_voce.clicked() {
                                        self.scegli_layout(layout);
                                    }
                                }
                            });
                        });
                    crate::finestra::registro::registra("1.1.2", selettore.response.rect);
                    // Where the left group ends. The `right()` of the
                    // cursor is INFINITE in an unwrapped horizontal
                    // row - the LEFT edge of the next free slot is the
                    // honest end of the group.
                    fine_sinistra = ui.cursor().left();
                    // The language/theme cluster (manual 1.3): the
                    // theme square ends 20 px before the commands
                    // (census 01: theme 1076..1110, minimize at 1130),
                    // the language door 6 before the theme.
                    let bordo_destra = rett_comandi.left() - 20.0;
                    let riga_destra = egui::Rect::from_min_max(
                        egui::pos2(
                            bordo_destra - 400.0,
                            striscia_barra.top() + if single { 6.0 } else { 8.0 },
                        ),
                        egui::pos2(
                            bordo_destra,
                            striscia_barra.top() + if single { 42.0 } else { 44.0 },
                        ),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(riga_destra)
                            .layout(egui::Layout::right_to_left(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                        // The theme toggle (§9.2): a bordered 34×34
                        // square with the stroke moon/sun (the glyph
                        // coverage problems of the emoji die here).
                        let glifo = if self.theme.is_dark() {
                            tratto::sole
                        } else {
                            tratto::luna
                        };
                        let consiglio = if self.theme.is_dark() {
                            self.tr.theme_to_light()
                        } else {
                            self.tr.theme_to_dark()
                        };
                        let (rett, risposta) =
                            ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::click());
                        crate::finestra::registro::registra(&format!("{id_destro}.2"), rett);
                        let pittore = ui.painter();
                        pittore.rect_filled(rett, 8.0, self.token.field);
                        pittore.rect_stroke(
                            rett,
                            8.0,
                            egui::Stroke::new(1.0_f32, self.token.border),
                            egui::StrokeKind::Inside,
                        );
                        glifo(
                            pittore,
                            egui::Rect::from_center_size(rett.center(), egui::vec2(16.0, 16.0)),
                            self.token.text,
                        );
                        crate::finestra::registro::registra(
                            &format!("{id_destro}.2.1"),
                            egui::Rect::from_center_size(rett.center(), egui::vec2(16.0, 16.0)),
                        );
                        if risposta.clicked() {
                            self.commuta_tema();
                        }
                        risposta.on_hover_text(consiglio);
                        ui.add_space(6.0);
                        // The language menu (manual 1.3.1: 54.4x34,
                        // content-sized - padding 0/8/0/10, the code
                        // 600/12, gap 6, chevron 12): a bordered 34 px
                        // door with a real popup under it. It is the
                        // leftmost voice of the cluster - its left
                        // edge bounds the center.
                        let (rett, risposta_lingua) = {
                            let codice = self.tr.lang().code().to_uppercase();
                            let gallea = ui.fonts(|fonti| {
                                fonti.layout_no_wrap(
                                    codice,
                                    egui::FontId::new(
                                        12.0,
                                        egui::FontFamily::Name("Inter-SemiBold".into()),
                                    ),
                                    self.token.text,
                                )
                            });
                            let largo_lingua = 10.0 + gallea.size().x + 6.0 + 12.0 + 8.0;
                            let (rett, risposta) = ui.allocate_exact_size(
                                egui::vec2(largo_lingua, 34.0),
                                egui::Sense::click(),
                            );
                            let pittore = ui.painter();
                            pittore.rect_filled(rett, 8.0, self.token.field);
                            pittore.rect_stroke(
                                rett,
                                8.0,
                                egui::Stroke::new(1.0_f32, self.token.border),
                                egui::StrokeKind::Inside,
                            );
                            pittore.galley(
                                egui::pos2(
                                    rett.left() + 10.0,
                                    rett.center().y - gallea.size().y / 2.0,
                                ),
                                gallea,
                                self.token.text,
                            );
                            tratto::chevron_giu(
                                pittore,
                                egui::Rect::from_center_size(
                                    egui::pos2(rett.right() - 14.0, rett.center().y),
                                    egui::vec2(12.0, 12.0),
                                ),
                                self.token.text,
                            );
                            crate::finestra::registro::registra(&format!("{id_destro}.1"), rett);
                            crate::finestra::registro::registra(
                                &format!("{id_destro}.1.1"),
                                egui::Rect::from_center_size(
                                    egui::pos2(rett.right() - 14.0, rett.center().y),
                                    egui::vec2(12.0, 12.0),
                                ),
                            );
                            (rett, risposta)
                        };
                        #[expect(
                            deprecated,
                            reason = "the Popup API of 0.32 needs a builder rewrite; the old door works"
                        )]
                        {
                            // popup_below_widget RENDERS an open popup,
                            // it does not OPEN one (the doc: "You must
                            // open the popup with Memory::open_popup or
                            // toggle_popup") - the door never spoke, the
                            // menu read as blocked (the user's review,
                            // 29 nov 2026). The click toggles the memory.
                            if risposta_lingua.clicked() {
                                ui.ctx().memory_mut(|m| {
                                    m.toggle_popup(egui::Id::new("menu-lingua"))
                                });
                            }
                            egui::popup_below_widget(
                                ui,
                                egui::Id::new("menu-lingua"),
                                &risposta_lingua,
                                egui::PopupCloseBehavior::CloseOnClickOutside,
                                |ui: &mut egui::Ui| {
                                    // The voices on ONE line each (the
                                    // popup inherits the 64 px door as
                                    // its minimum width and "Italiano"
                                    // wrapped - the user's review, 29
                                    // nov 2026).
                                    ui.set_min_width(96.0);
                                    for lingua in Lang::ALL {
                                        if ui
                                            .selectable_label(
                                                self.tr.lang() == lingua,
                                                lingua.name(),
                                            )
                                            .clicked()
                                        {
                                            self.scegli_lingua(lingua);
                                        }
                                    }
                                },
                            );
                        }
                        bordo_cluster = rett.left();
                        });
                    });
                // The center, painted over what the two groups left
                // free: the step indicator of the wizard (or nothing
                // on the Single screen) and the drag zone that fills
                // the rest. Either way the free zone drags the window
                // and the double click maximizes it (the reviser's
                // law).
                let sinistra = (fine_sinistra + 10.0).min(bordo_cluster - 10.0);
                let destra = (bordo_cluster - 10.0).max(sinistra);
                // The census: the step indicator rides a 22-tall band
                // at y 15 (the vertical center of the 52-tall
                // content).
                let mezzo = egui::Rect::from_min_max(
                    egui::pos2(sinistra, striscia_barra.top() + 15.0),
                    egui::pos2(destra, striscia_barra.top() + 37.0),
                );
                // The census: the two bar groups ride 432-wide boxes
                // at the margins (1.1 ends at 442.45, 1.3 starts at
                // 847.55) - the step group centers in the span they
                // leave (center 645).
                let casella = 432.45 + (striscia_barra.width() - 1280.0).max(0.0) * 0.5;
                let span_passi = egui::Rect::from_min_max(
                    egui::pos2(
                        striscia_barra.left() + 10.0 + casella,
                        striscia_barra.top() + 15.0,
                    ),
                    egui::pos2(
                        striscia_barra.right() - casella,
                        striscia_barra.top() + 37.0,
                    ),
                );
                ui.scope_builder(egui::UiBuilder::new().max_rect(mezzo), |ui| {
                    if self.preferenze.layout == Layout::StepByStep {
                        ui.scope_builder(egui::UiBuilder::new().max_rect(span_passi), |ui| {
                            self.indicatore_dei_passi(ui);
                        });
                    }
                    // The drag zone rides the WHOLE strip, OVER the
                    // indicator too: the stepper is VISUAL ONLY (the
                    // user's review, 30 nov 2026: "non cliccabile per
                    // spostare l'app se clicchi sulla sezione del
                    // wf") - the whole free band moves the window,
                    // the double click maximizes.
                    let zona = ui.interact(
                        mezzo,
                        egui::Id::new("zona-drag-barra"),
                        egui::Sense::click_and_drag(),
                    );
                    if zona.drag_started() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                    }
                    if zona.double_clicked() {
                        let massimizzata =
                            ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                        ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!massimizzata));
                    }
                });
            });
        rett_logo
    }
}

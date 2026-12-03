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

//! The pass of one frame: theme setup, panels, overlays.

use super::*;

impl Finestra {
    /// One pass of the window: the same `update` eframe calls on
    /// every frame, and what the tests call headless.
    /// The head of every paint: the tokens of the theme, the fonts,
    /// the registry of the window. Shared by `giro` and the doc
    /// collages of the manual (screen 07) so the census pages paint
    /// under the SAME laws of the real passes.
    pub(super) fn prepara(&mut self, ctx: &Context) {
        // The colors of egui (panels, menus, popups) are those of the
        // tokens: recomputed only when the theme changes.
        if self.tema_applicato != Some(self.theme) {
            self.token = Token::di(self.theme, Tinta::Cool);
            ctx.set_style(tema::stile(&self.token));
            // The scrollbar law (T15w, the reviser's report on the
            // real window: «lo scroll è sparito»): the scrollbars of
            // the window are SOLID and always visible. The egui
            // default is the FLOATING style - 1.6 px wide and fully
            // transparent at rest - a pop-up bar the eye never finds;
            // here the bar owns its space and its handle speaks in
            // the TEXT color of the zone (`foreground_color`: at rest
            // egui reads `widgets.noninteractive.fg_stroke`, which
            // `colora` already themes), so it contrasts with the
            // panel on every theme.
            let mut scroll = egui::style::ScrollStyle::solid();
            scroll.foreground_color = true;
            ctx.style_mut(|s| s.spacing.scroll = scroll);
            self.tema_applicato = Some(self.theme);
        }
        // The font families (UX01: Inter, JetBrains Mono and the icon
        // family), registered ONCE as a safety net: `main` registers
        // them at creation (active from the first pass), and a
        // headless context gets them here - but `set_fonts` only
        // becomes active at the START of THE NEXT pass, so this
        // cannot serve the pass that runs it.
        if !self.fonti_pronti {
            ctx.set_fonts(fonti::definizioni());
            self.fonti_pronti = true;
        }
        // The token set of the pass, registered for the popups.
        tema::registra(ctx, &self.token);
        // The window floor (voce 13), enforced by the shell itself:
        // the OS resize of an undecorated window does not always
        // honor the builder's `with_min_inner_size` - when the inner
        // rect falls below the floor, one InnerSize command lifts it
        // back (the next pass sees the corrected size and stays
        // quiet).
        if let Some(rett) = ctx.input(|i| i.viewport().inner_rect)
            && (rett.width() < MINIMO_FINESTRA.x - 0.5 || rett.height() < MINIMO_FINESTRA.y - 0.5)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::Vec2::new(
                rett.width().max(MINIMO_FINESTRA.x),
                rett.height().max(MINIMO_FINESTRA.y),
            )));
            // egui paints on input only: without this request the
            // pass that would VERIFY the correction never runs -
            // the drag's modal loop defers the command, the mouse
            // goes quiet and the window stayed below the floor (the
            // user's screenshot: 935 px, right edge clipped). The
            // request repeats until the rect reads legal again.
            ctx.request_repaint();
        }
        // The NRT registry: the window itself (census "0").
        registro::registra("0", ctx.screen_rect());
    }

    pub fn giro(&mut self, ctx: &Context) {
        self.prepara(ctx);
        // The marshalling drain, first thing: what the worker sent
        // home since the last pass folds into the session now (the
        // repaint request is what woke the window).
        self.scarica();
        // The mover thread of the Recycle-Bin modal folds the same
        // way (census 10).
        self.scarica_spostamento(ctx);
        // The throttled repaint of an open run (UX05 §5.3, the law
        // of section 4): the window asks for the NEXT pass within
        // 50 ms while converting - never one redraw per file, the
        // interface must not slow the engine. The rare closures
        // (report, failures) still knock at once from the worker.
        if self.in_corsa {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
        // The X is inert while a run is in flight (reviser law: no
        // torn runs, no queue).
        if self.in_corsa && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        // The drag&drop enters from the egui dropped-files channel
        // and reaches the session through the same door of the
        // dialogs.
        let cadute: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|file| file.path.clone())
                .collect()
        });
        if !cadute.is_empty() {
            self.aggiungi(&cadute);
        }
        self.barra_inferiore_single(ctx);
        let rett_logo = self.barra_del_titolo(ctx);
        // The Output panel (UX05: the SINGLE screen keeps it at the
        // right of the list, section 6.4; the WIZARD shows it beside
        // the review, section 5.2). One paint, two windows - the
        // panel order law: the side panel claims its strip after the
        // title bar. §5.2 AND §6.4: on a NARROW window BOTH views
        // stack - the Output panel leaves the right edge and lands
        // under the list (the user's review, 29 nov 2026: "devo
        // allargarla parecchio" - the 340 px panel squeezed the
        // center under the table's minimum and the columns read as
        // cut; the mockup minimum width is a wide-screen luxury).
        let schermo_stretto = ctx.screen_rect().width() < 980.0;
        let mostra_uscita = self.preferenze.layout == Layout::SingleScreen
            || self.passo_corrente() == PassoWizard::Revisione;
        let pannello_a_fianco = mostra_uscita && !schermo_stretto;
        // THE MOCKUP LAW the user had to point at (30 nov 2026: "3
        // box sono sopra la griglia, il 4 sopra le opzioni"): the
        // metric tiles ride a FULL-WIDTH strip ABOVE the list/options
        // split - three over the grid, the fourth over the options
        // panel. Inside the central column they squeezed to ~200 px
        // and the fourth fought the panel edge.
        if self.preferenze.layout == Layout::SingleScreen {
            egui::TopBottomPanel::top("metriche-single")
                // The mockup draws NO line under the tile strip (the
                // user's review, 1 dic 2026: "una riga orizzontale
                // sotto i box") - the egui panel separator stays off.
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.bg)
                        .inner_margin(egui::Margin {
                            left: 24,
                            right: 24,
                            top: 20,
                            bottom: 0,
                        }),
                )
                .show(ctx, |ui| self.le_metriche(ui));
        }
        if pannello_a_fianco {
            // The gutters: the wizard panel rides 20/24, the SINGLE
            // panel 16/24 (16 under the metric strip); the card is the
            // fixed column of `largo_pannello`.
            let single = self.preferenze.layout == Layout::SingleScreen;
            egui::SidePanel::right("uscita")
                // The mockup draws NO line at the gutter (the user's
                // review, 1 dic 2026: "una verticale sulla dx", both
                // layouts) - the egui panel separator stays off.
                .show_separator_line(false)
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.bg)
                        .inner_margin(egui::Margin {
                            left: if single { 16 } else { 20 },
                            right: 24,
                            top: if single { 16 } else { 20 },
                            // A constant 20: the aside card ends with the
                            // list card.
                            bottom: 20,
                        }),
                )
                .resizable(false)
                .show(ctx, |ui| {
                    // The panel is a FIXED column (R5): 300 on the
                    // single screen, 340 on the wizard.
                    let single = self.preferenze.layout == Layout::SingleScreen;
                    let largo = self.largo_pannello(single, ctx.screen_rect().width());
                    let (minimo, massimo) = (largo, largo);
                    ui.set_min_width(minimo);
                    ui.set_max_width(massimo);
                    self.pannello_output(ui);
                });
        }
        // The rows: a pure carving of the session (name, outcome,
        // time, fallback reasons) under the localized headers. Zero
        // decisions here - everything comes from the core. The
        // headers are PLAIN labels: `ui.strong` would paint them in
        // `strong_text_color`, which the MantoPad palette sets to the
        // ACTIVE widget stroke (the risalto - white on Chiaro):
        // invisible on the panel. MantoPad paints plain or weak text
        // on its panels, the strong color is for the slider thumbs.
        //
        // T15u (the reviser's report): the list SCROLLS under a FIXED
        // header and keeps the drawing of the retired nwg ListView -
        // a detailed list with four fixed slots (280/110/90/400, the
        // T15e column widths). A cell longer than its slot is cut at
        // the slot edge (truncate), it cannot push the next column.
        // The body (mockup): padding 20/24 around the cards, gap 20
        // between the list and the Output panel.
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(self.token.bg)
                    // The census: the DROP ZONE rides at y 77 (margin
                    // 24, screen 01); every other content - the
                    // review, the converting card, the summary -
                    // starts at y 73 (margin 20, screens 02/04). The
                    // SINGLE screen speaks 16 under its metric strip
                    // (the census 06: the list card at 181 = tiles
                    // bottom 165 + 16). When the Output panel rides
                    // BESIDE the list (census 02) the right margin
                    // speaks 0: the list card ends where the panel
                    // box begins and the 20 px gutter is the panel's
                    // own left margin.
                    .inner_margin(egui::Margin {
                        left: 24,
                        right: if pannello_a_fianco { 0 } else { 24 },
                        top: if self.preferenze.layout == Layout::SingleScreen {
                            16
                        } else if self.passo_corrente() != PassoWizard::Uno {
                            20
                        } else {
                            24
                        },
                        bottom: if self.preferenze.layout == Layout::SingleScreen {
                            // The card margin is a CONSTANT 20.
                            20
                        } else if self.passo_corrente() != PassoWizard::Uno {
                            20
                        } else {
                            24
                        },
                    }),
            )
            .show(ctx, |ui| {
                if self.preferenze.layout == Layout::SingleScreen {
                    // The Single screen (mockup §6): the LIST CARD
                    // alone - the metric tiles moved to the
                    // full-width strip ABOVE the list/options split
                    // (the mockup law). The paint is PINNED to the
                    // census 06 - see lista_single.
                    self.lista_single(ui, schermo_stretto);
                } else {
                    // The wizard (UX05 §5): one step at a time over the
                    // same state.
                    match self.passo_corrente() {
                        PassoWizard::Uno => self.zona_del_drop(ui),
                        PassoWizard::Revisione => self.revisione(ui, schermo_stretto),
                        PassoWizard::Conversione => self.scheda_della_conversione(ui),
                        PassoWizard::Riepilogo => self.riepilogo(ui),
                    }
                }
            });
        // The typed message of the popup, if one is open.
        // (voce 10: the SAME classic window as the confirmations).
        self.dialogo_messaggio(ctx);
        self.dialogo_conferma(ctx);
        self.dialogo_spostamento(ctx);
        self.popover_about(ctx, rett_logo);
        self.toast_cambio_vista(ctx);
        // The resize handles of the undecorated window (reviser law:
        // the window behaves like a normal Windows one - resize from
        // every border and corner).
        maniglie_del_bordo(ctx);
    }
}

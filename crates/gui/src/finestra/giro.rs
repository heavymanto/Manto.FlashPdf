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
        // The bottom bar. Single screen (§6.5): the state on the left,
        // the actions on the right, on `chrome`. Wizard: the fused
        // status strip of T15w (UX05 owns its navigation bar).
        if self.preferenze.layout == Layout::SingleScreen {
            egui::TopBottomPanel::bottom("status")
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.chrome)
                        .inner_margin(egui::Margin::symmetric(24, 12)),
                )
                .show(ctx, |ui| {
                    // The census 3: the whole bottom bar (the outer
                    // box, margins included) - FLUID (the B1 law:
                    // the full window width at any size).
                    crate::finestra::registro::registra(
                        "3",
                        egui::Rect::from_min_max(
                            egui::pos2(0.0, ui.max_rect().top() - 12.0),
                            egui::pos2(
                                ui.ctx().screen_rect().width(),
                                ui.max_rect().bottom() + 12.0,
                            ),
                        ),
                    );
                    ui.horizontal(|ui| {
                        // The left: the state of the phase.
                        let fase = Fase::di(
                            self.session.rows().len(),
                            self.in_corsa,
                            self.corsa_chiusa(),
                        );
                        let avanzamento = self.session.progress();
                        match fase {
                            Fase::Empty => {
                                ui.label(
                                    egui::RichText::new(
                                        self.tr.status_ready_engine(env!("CARGO_PKG_VERSION")),
                                    )
                                    .size(12.5)
                                    .color(self.token.muted),
                                );
                            }
                            Fase::Ready => {
                                let destinazione = match &self.preferenze.destination {
                                    Destinazione::StessaCartella => {
                                        self.tr.output_same_folder().to_owned()
                                    }
                                    Destinazione::Cartella(dir) => {
                                        dir.to_string_lossy().into_owned()
                                    }
                                };
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} · {} → {destinazione}",
                                        self.tr.bottom_documents(self.session.rows().len()),
                                        if self.preferenze.output == ModoUscita::Merged {
                                            self.tr.output_merged()
                                        } else {
                                            self.tr.output_per_doc()
                                        },
                                    ))
                                    .size(12.5)
                                    .color(self.token.muted),
                                );
                            }
                            Fase::Converting => {
                                // The census 3.1: the spinner at the
                                // left, the thread count beside it
                                // (RB-2: the count waits for the
                                // backend - the plain word speaks
                                // without it).
                                let risposta_spin = ui.add(egui::Spinner::new().size(14.0));
                                let _ = risposta_spin;
                                // The census seats, FLUID in the bar
                                // (27/28 under its top edge).
                                let cima_barra = ui.max_rect().top() - 12.0;
                                crate::finestra::registro::registra(
                                    "3.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 28.0),
                                        egui::vec2(14.0, 14.0),
                                    ),
                                );
                                ui.add_space(8.0);
                                let testo_status = match self.thread_lavoratori {
                                    Some(n) => self.tr.status_converting_threads(n),
                                    None => self.tr.row_working().to_owned(),
                                };
                                let gallea_status = ui.fonts(|fonti| {
                                    fonti.layout_no_wrap(
                                        testo_status.clone(),
                                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                        self.token.muted,
                                    )
                                });
                                let risposta_status = ui.label(
                                    egui::RichText::new(testo_status)
                                        .size(13.0)
                                        .color(self.token.muted),
                                );
                                let _ = risposta_status;
                                crate::finestra::registro::registra(
                                    "3.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 27.0),
                                        // The galley law (A3): the box
                                        // speaks OUR galley width.
                                        egui::vec2(gallea_status.size().x, 16.0),
                                    ),
                                );
                            }
                            Fase::Done => {
                                // The census 11 (C5, CLAUDE 14:46):
                                // the ok check and the completed line
                                // in muted 13 - the box and the check
                                // carry their own ids.
                                let cima_barra = ui.max_rect().top() - 12.0;
                                let fatti = avanzamento.done;
                                let tempo = self
                                    .testo_tempo()
                                    .unwrap_or_else(|| self.tr.non_applicabile().to_owned());
                                let testo = format!(
                                    "{} \u{B7} {}",
                                    self.tr.bottom_completed(),
                                    self.tr.bottom_pdfs(fatti, &tempo)
                                );
                                let gallea_fatto = ui.fonts(|fonti| {
                                    fonti.layout_no_wrap(
                                        testo,
                                        egui::FontId::new(13.0, egui::FontFamily::Proportional),
                                        self.token.muted,
                                    )
                                });
                                let largo_fatto = gallea_fatto.size().x;
                                tratto::spunta(
                                    ui.painter(),
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 28.0),
                                        egui::vec2(14.0, 14.0),
                                    ),
                                    self.token.ok,
                                );
                                ui.painter().galley(
                                    egui::pos2(46.0, cima_barra + 27.0),
                                    gallea_fatto,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra(
                                    "3.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 28.0),
                                        egui::vec2(14.0, 14.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "3.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(24.0, cima_barra + 27.0),
                                        // The galley law (A3): the box
                                        // speaks OUR galley width (the
                                        // painted word rides after the
                                        // check at +22).
                                        egui::vec2(largo_fatto, 16.0),
                                    ),
                                );
                            }
                        }
                        // The right: the actions of the phase.
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            // The census gaps speak PURE add_space (the
                            // default item_spacing would add its own).
                            ui.spacing_mut().item_spacing.x = 0.0;
                            let fase = Fase::di(
                                self.session.rows().len(),
                                self.in_corsa,
                                self.corsa_chiusa(),
                            );
                            match fase {
                                Fase::Empty => {
                                    ui.add_enabled(false, egui::Button::new(self.tr.convert()));
                                }
                                Fase::Ready => {
                                    // The primary (mockup: the stroke
                                    // bolt beside the count, 44 px).
                                    if self
                                        .porta_iconata(
                                            ui,
                                            tratto::fulmine,
                                            &self.tr.action_convert_n(self.session.rows().len()),
                                            14.0,
                                            44.0,
                                            self.token.accent,
                                            None,
                                            !self.in_corsa,
                                        )
                                        .clicked()
                                    {
                                        self.converti(ctx);
                                    }
                                }
                                Fase::Converting => {
                                    // The primary is not clickable while
                                    // the run is open (§6.5). The
                                    // census 3.3: 220x44 quiet at the
                                    // right; Cancel (3.2, RB-3) 80.48
                                    // wide beside it - MANUAL doors (a
                                    // Button would floor at its own
                                    // padding law).
                                    let percen = if avanzamento.total == 0 {
                                        0
                                    } else {
                                        (avanzamento.done as u32 * 100) / avanzamento.total as u32
                                    };
                                    let (rett_primaria, _) = ui.allocate_exact_size(
                                        egui::vec2(220.0, 44.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_primaria, 10.0, self.token.field);
                                        pittore.rect_stroke(
                                            rett_primaria,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.bottom_converting(percen),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.faint,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_primaria.center().x - gallea.size().x / 2.0,
                                                rett_primaria.center().y - gallea.size().y / 2.0,
                                            ),
                                            gallea,
                                            self.token.faint,
                                        );
                                    }
                                    crate::finestra::registro::registra("3.3", rett_primaria);
                                    ui.add_space(12.0);
                                    // TODO(backend): RB-3 - the run
                                    // cancellation is not in the batch
                                    // yet, the door stays disabled.
                                    let (rett_cancel, _) = ui.allocate_exact_size(
                                        egui::vec2(80.48, 44.0),
                                        egui::Sense::hover(),
                                    );
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_cancel, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_cancel,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.cancel().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.faint,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_cancel.center().x - gallea.size().x / 2.0,
                                                rett_cancel.center().y - gallea.size().y / 2.0,
                                            ),
                                            gallea,
                                            self.token.faint,
                                        );
                                    }
                                    crate::finestra::registro::registra("3.2", rett_cancel);
                                }
                                Fase::Done => {
                                    // The census 11 (C5): the four
                                    // secondaries and the dark primary
                                    // at the right - Export report,
                                    // Open output folder, Convert
                                    // again, New batch. MANUAL doors at
                                    // the census widths, the same
                                    // actions of the wizard summary
                                    // (§5.4 - no duplicated logic).
                                    let cima_barra = ui.max_rect().top() - 12.0;
                                    // The doors ride RIGHT-ANCHORED (the
                                    // census 1280 seats: New batch ends
                                    // at the right padding edge - at
                                    // 1440 the cluster shifts with it).
                                    let destra = ui.max_rect().right();
                                    // New batch (3.5): the dark primary.
                                    let rett_batch = egui::Rect::from_min_size(
                                        egui::pos2(destra - 132.42, cima_barra + 13.0),
                                        egui::vec2(132.42, 44.0),
                                    );
                                    let risposta_batch =
                                        ui.allocate_rect(rett_batch, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_batch, 10.0, self.token.text);
                                        let rett_piu = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rett_batch.left() + 18.0,
                                                rett_batch.top() + 14.0,
                                            ),
                                            egui::vec2(16.0, 16.0),
                                        );
                                        tratto::piu(pittore, rett_piu, self.token.on_accent);
                                        let gallea_batch = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.action_new_batch().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                                ),
                                                self.token.on_accent,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_piu.right() + 6.0,
                                                rett_batch.center().y - gallea_batch.size().y / 2.0,
                                            ),
                                            gallea_batch,
                                            self.token.on_accent,
                                        );
                                        crate::finestra::registro::registra("3.5", rett_batch);
                                        crate::finestra::registro::registra("3.5.1", rett_piu);
                                    }
                                    ui.add_space(12.0);
                                    // Convert again (3.4): secondary.
                                    let rett_ancora = egui::Rect::from_min_size(
                                        egui::pos2(destra - 272.03, cima_barra + 13.0),
                                        egui::vec2(127.61, 44.0),
                                    );
                                    let risposta_ancora =
                                        ui.allocate_rect(rett_ancora, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_ancora, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_ancora,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea_ancora = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.convert_again().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_ancora.center().x
                                                    - gallea_ancora.size().x / 2.0,
                                                rett_ancora.center().y
                                                    - gallea_ancora.size().y / 2.0,
                                            ),
                                            gallea_ancora,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra("3.4", rett_ancora);
                                    }
                                    ui.add_space(12.0);
                                    // Open output folder (3.3): secondary
                                    // with the folder icon.
                                    let rett_apri = egui::Rect::from_min_size(
                                        egui::pos2(destra - 468.23, cima_barra + 13.0),
                                        egui::vec2(184.2, 44.0),
                                    );
                                    let risposta_apri =
                                        ui.allocate_rect(rett_apri, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_apri, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_apri,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let rett_cartella = egui::Rect::from_min_size(
                                            egui::pos2(
                                                rett_apri.left() + 17.0,
                                                rett_apri.top() + 14.0,
                                            ),
                                            egui::vec2(16.0, 16.0),
                                        );
                                        tratto::cartella(pittore, rett_cartella, self.token.text);
                                        let gallea_apri = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.action_open_output().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_cartella.right() + 7.0,
                                                rett_apri.center().y - gallea_apri.size().y / 2.0,
                                            ),
                                            gallea_apri,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra("3.3", rett_apri);
                                        crate::finestra::registro::registra("3.3.1", rett_cartella);
                                    }
                                    ui.add_space(12.0);
                                    // Export report (3.2): the same
                                    // action of the wizard summary.
                                    let rett_report = egui::Rect::from_min_size(
                                        egui::pos2(destra - 602.64, cima_barra + 13.0),
                                        egui::vec2(122.41, 44.0),
                                    );
                                    let risposta_report =
                                        ui.allocate_rect(rett_report, egui::Sense::click());
                                    {
                                        let pittore = ui.painter();
                                        pittore.rect_filled(rett_report, 10.0, self.token.card);
                                        pittore.rect_stroke(
                                            rett_report,
                                            10.0,
                                            egui::Stroke::new(1.0_f32, self.token.border),
                                            egui::StrokeKind::Inside,
                                        );
                                        let gallea_report = ui.fonts(|fonti| {
                                            fonti.layout_no_wrap(
                                                self.tr.action_export_report().to_owned(),
                                                egui::FontId::new(
                                                    14.0,
                                                    egui::FontFamily::Proportional,
                                                ),
                                                self.token.text,
                                            )
                                        });
                                        pittore.galley(
                                            egui::pos2(
                                                rett_report.center().x
                                                    - gallea_report.size().x / 2.0,
                                                rett_report.center().y
                                                    - gallea_report.size().y / 2.0,
                                            ),
                                            gallea_report,
                                            self.token.text,
                                        );
                                        crate::finestra::registro::registra("3.2", rett_report);
                                    }
                                    // The doors speak through their
                                    // allocated responses.
                                    if risposta_batch.clicked() {
                                        self.nuovo_batch();
                                    }
                                    if risposta_ancora.clicked() {
                                        self.converti(ctx);
                                    }
                                    if risposta_apri.clicked() && self.rivela.is_some() {
                                        self.apri_uscita();
                                    }
                                    if risposta_report.clicked() {
                                        let report = self.report_testuale();
                                        self.salva_report(report);
                                    }
                                }
                            }
                        });
                    });
                });
        } else {
            // The navigation bar of the wizard (UX05, section 5):
            // fixed at the bottom, on `chrome` with a top border -
            // Back at the left edge, the state text in muted, the
            // flexible space, the hint and the primary door at the
            // right edge.
            egui::TopBottomPanel::bottom("navigazione")
                // The census 01 ("3"): 73 tall = 1 border + 14 + 44
                // + 14, from y 727 to the window's foot.
                .exact_height(73.0)
                .frame(
                    egui::Frame::NONE
                        .fill(self.token.chrome)
                        .stroke(egui::Stroke::new(1.0_f32, self.token.border))
                        .inner_margin(egui::Margin::symmetric(24, 14)),
                )
                .show(ctx, |ui| {
                    let striscia_nav = ui.clip_rect();
                    crate::finestra::registro::registra("3", striscia_nav);
                    // The census: the doors and the texts ride a
                    // 44-tall band at y +15 (742 of 727).
                    let fascia_nav = egui::Rect::from_min_max(
                        egui::pos2(striscia_nav.left() + 24.0, striscia_nav.top() + 15.0),
                        egui::pos2(striscia_nav.right() - 24.0, striscia_nav.top() + 59.0),
                    );
                    ui.scope_builder(
                        egui::UiBuilder::new()
                            .max_rect(fascia_nav)
                            .layout(egui::Layout::left_to_right(egui::Align::Center)),
                        |ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            self.barra_di_navigazione(ui, ctx);
                        },
                    );
                });
        }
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
            // The census gutters: the wizard panel rides 20/24 with a
            // 340.31 card (light-02); the SINGLE panel rides 16/24
            // with a 300.36 card (light-06: the card lands at
            // 955.64..1256 x 181..724, 16 under the metric strip and
            // 6 over the bottom bar).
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
                            // The B1 law, CLAUDE 13:44: the constant 20
                            // (the aside card ends with the list card).
                            bottom: 20,
                        }),
                )
                .resizable(false)
                .show(ctx, |ui| {
                    // The B1 law (01/12/2026): the panel width grows a
                    // hair per pixel beyond 1280, capped (the census
                    // reads 300.36/300.52 and 340.31/340.47).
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
                            // The B1 law, CLAUDE 13:44: the card margin
                            // is a CONSTANT 20 (the old census read a
                            // 543 card overflowing its 530 layout box
                            // at 1280 - the regenerated mockup lands
                            // on the box).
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
        if let Some(testo) = self.messaggio.clone() {
            egui::Window::new(crate::texts::TITLE)
                .collapsible(false)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.label(testo);
                    ui.add_space(6.0);
                    if ui.button(self.tr.ok()).clicked() {
                        self.chiudi_messaggio();
                    }
                });
        }
        // The pending confirmation (§8.2/§8.3): a centered card over
        // a dimmed screen. Esc speaks as Cancel; there is no "do not
        // ask again" - the modal comes back every time (§8.2).
        if self.conferma.is_some() {
            if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.conferma = None;
            } else {
                // The veil over the whole screen (census 4).
                let schermo = ctx.screen_rect();
                egui::Area::new(egui::Id::new("velario"))
                    .order(egui::Order::Middle)
                    .fixed_pos(schermo.min)
                    .interactable(true)
                    .show(ctx, |ui| {
                        let (rett, _) =
                            ui.allocate_exact_size(schermo.size(), egui::Sense::click());
                        ui.painter().rect_filled(
                            rett,
                            0.0,
                            Color32::from_rgba_unmultiplied(21, 23, 28, 115),
                        );
                        crate::finestra::registro::registra("4", rett);
                    });
                // The classic window (C4, CLAUDE 14:17): 480 wide,
                // radius 12, NO padding - the header, the body and
                // the footer own their chrome. The SAME egui id the
                // moving modal speaks (the user's review, 01/12/2026:
                // the confirm closed and the moving one was BORN a
                // second later, bigger - one window must MORPH); the
                // anchor carries the header drag.
                let risposta_dialogo = egui::Window::new("conferma")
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
                    .show(ctx, |ui| match self.conferma.clone() {
                        Some(Conferma::ChiarisciDestinazione { cartella }) => {
                            // The classic window (C4, CLAUDE 14:17):
                            // 480x287 - the SAME height the moving
                            // phase speaks (the user's note, 01/12
                            // 2026: the confirm at 246 grew to 287
                            // when the progress line arrived - «si
                            // allarga, brutto»). The body reserves
                            // the progress strip empty: the morph
                            // swaps the content, the window never
                            // moves. (Census 03 measured 246/134 -
                            // five ids ride TOLLERATI until the
                            // regeneration.)
                            ui.set_min_width(478.0);
                            ui.set_max_width(478.0);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let rett_testata = self.testata_finestra_classica(
                                ui,
                                tratto::cestino,
                                self.token.warn,
                                self.tr.confirm_clear_title(),
                                true,
                            );
                            self.trascina_da_testata(ui, rett_testata);
                            // The body (census 4.1.2 at 175 - the
                            // loader height): the text and the path
                            // box keep their 03 seats, the strip at
                            // +128 waits empty for the progress.
                            let contati = pdf_primo_livello(&cartella).len();
                            let corpo_top = rett_testata.bottom();
                            let (_ritt, _) = ui.allocate_exact_size(
                                egui::vec2(478.0, 175.0),
                                egui::Sense::hover(),
                            );
                            {
                                // The galleys first (the helpers borrow
                                // the ui mutably - the painter comes
                                // after).
                                let mut corpo = egui::text::LayoutJob {
                                    wrap: egui::text::TextWrapping::wrap_at_width(438.0),
                                    ..Default::default()
                                };
                                corpo.append(
                                    &self.tr.confirm_clear_lead(contati),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Name("Inter-Bold".into()),
                                        ),
                                        color: self.token.text,
                                        ..Default::default()
                                    },
                                );
                                corpo.append(
                                    self.tr.confirm_clear_tail(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Proportional,
                                        ),
                                        color: self.token.muted,
                                        ..Default::default()
                                    },
                                );
                                let gallea_corpo = ui.fonts(|fonti| fonti.layout_job(corpo));
                                let gallea_percorso = galley_con_puntini_in_mezzo(
                                    ui,
                                    cartella.to_string_lossy().into_owned(),
                                    egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                    self.token.text,
                                    144.5,
                                );
                                let pittore = ui.painter();
                                pittore.galley(
                                    egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                    gallea_corpo,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left(), corpo_top),
                                        egui::vec2(478.0, 175.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                        egui::vec2(438.0, 42.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2.1.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 22.0),
                                        egui::vec2(87.39, 17.0),
                                    ),
                                );
                                // The path box (census 4.1.2.2): field,
                                // radius 8, the folder icon and the
                                // mono path.
                                let rett_box = egui::Rect::from_min_size(
                                    egui::pos2(rett_testata.left() + 20.0, corpo_top + 76.0),
                                    egui::vec2(438.0, 38.0),
                                );
                                pittore.rect_filled(rett_box, 8.0, self.token.field);
                                pittore.rect_stroke(
                                    rett_box,
                                    8.0,
                                    egui::Stroke::new(1.0_f32, self.token.border),
                                    egui::StrokeKind::Inside,
                                );
                                let rett_cartella = egui::Rect::from_min_size(
                                    egui::pos2(rett_box.left() + 13.0, rett_box.top() + 11.0),
                                    egui::vec2(16.0, 16.0),
                                );
                                tratto::cartella(pittore, rett_cartella, self.token.muted);
                                pittore.galley(
                                    egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                                    gallea_percorso,
                                    self.token.text,
                                );
                                crate::finestra::registro::registra("4.1.2.2", rett_box);
                                crate::finestra::registro::registra("4.1.2.2.1", rett_cartella);
                                crate::finestra::registro::registra(
                                    "4.1.2.2.2",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                                        egui::vec2(144.5, 14.0),
                                    ),
                                );
                            }
                            // The footer: Cancel and Clear and convert
                            // (at the loader seat - corpo 175).
                            let rett_piede = self.piede_finestra_classica(ui, corpo_top + 175.0);
                            let risposta_resta = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 216.58, rett_piede.top() + 13.0),
                                    egui::vec2(83.03, 40.0),
                                ),
                                self.tr.cancel(),
                                self.token.card,
                                self.token.text,
                                Some(egui::Stroke::new(1.0_f32, self.token.border)),
                                true,
                                "4.1.3.1",
                            );
                            if risposta_resta.clicked() {
                                self.annulla_conferma();
                            }
                            let risposta_via = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 309.61, rett_piede.top() + 13.0),
                                    egui::vec2(152.39, 40.0),
                                ),
                                self.tr.confirm_clear_ok(),
                                self.token.danger,
                                self.token.on_accent,
                                None,
                                true,
                                "4.1.3.2",
                            );
                            if risposta_via.clicked() {
                                self.conferma_svuotamento(ctx);
                            }
                        }
                        Some(Conferma::SvuotaLista { documenti }) => {
                            // The classic window (C4): 480x194 - the
                            // header with the list-x icon in accent,
                            // the text-only body with the bold
                            // reassurance, the footer.
                            ui.set_min_width(478.0);
                            ui.set_max_width(478.0);
                            ui.spacing_mut().item_spacing.y = 0.0;
                            let rett_testata = self.testata_finestra_classica(
                                ui,
                                tratto::elenco_x,
                                self.token.accent,
                                &self.tr.confirm_remove_title(documenti),
                                true,
                            );
                            self.trascina_da_testata(ui, rett_testata);
                            // The body (census 4.1.2): the text alone.
                            let corpo_top = rett_testata.bottom();
                            let (_ritt, _) = ui
                                .allocate_exact_size(egui::vec2(478.0, 82.0), egui::Sense::hover());
                            {
                                let mut corpo = egui::text::LayoutJob {
                                    wrap: egui::text::TextWrapping::wrap_at_width(438.0),
                                    ..Default::default()
                                };
                                corpo.append(
                                    self.tr.confirm_remove_lead(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Proportional,
                                        ),
                                        color: self.token.muted,
                                        ..Default::default()
                                    },
                                );
                                corpo.append(
                                    self.tr.confirm_remove_bold(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Name("Inter-Bold".into()),
                                        ),
                                        color: self.token.text,
                                        ..Default::default()
                                    },
                                );
                                corpo.append(
                                    self.tr.confirm_remove_tail(),
                                    0.0,
                                    egui::TextFormat {
                                        font_id: egui::FontId::new(
                                            14.0,
                                            egui::FontFamily::Proportional,
                                        ),
                                        color: self.token.muted,
                                        ..Default::default()
                                    },
                                );
                                let gallea_corpo = ui.fonts(|fonti| fonti.layout_job(corpo));
                                ui.painter().galley(
                                    egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                    gallea_corpo,
                                    self.token.muted,
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                        egui::vec2(438.0, 42.0),
                                    ),
                                );
                                crate::finestra::registro::registra(
                                    "4.1.2.1",
                                    egui::Rect::from_min_size(
                                        egui::pos2(rett_testata.left() + 20.0, corpo_top + 22.0),
                                        egui::vec2(436.77, 38.0),
                                    ),
                                );
                            }
                            // The footer: Cancel and Remove from list.
                            let rett_piede = self.piede_finestra_classica(ui, corpo_top + 82.0);
                            let risposta_resta = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 223.78, rett_piede.top() + 13.0),
                                    egui::vec2(83.03, 40.0),
                                ),
                                self.tr.cancel(),
                                self.token.card,
                                self.token.text,
                                Some(egui::Stroke::new(1.0_f32, self.token.border)),
                                true,
                                "4.1.3.1",
                            );
                            if risposta_resta.clicked() {
                                self.annulla_conferma();
                            }
                            let risposta_via = self.porta_finestra_classica(
                                ui,
                                egui::Rect::from_min_size(
                                    egui::pos2(rett_piede.left() + 316.81, rett_piede.top() + 13.0),
                                    egui::vec2(145.19, 40.0),
                                ),
                                self.tr.confirm_remove_go(),
                                self.token.accent,
                                self.token.on_accent,
                                None,
                                true,
                                "4.1.3.2",
                            );
                            if risposta_via.clicked() {
                                self.conferma_rimozione_lista();
                            }
                        }
                        None => {}
                    });
                // The census dialog box (4.1): the window response.
                if let Some(risposta) = risposta_dialogo {
                    crate::finestra::registro::registra("4.1", risposta.response.rect);
                }
            }
        }
        // The moving modal (census 10, the C4 classic window): the
        // §8.2 word was spoken - the PDFs leave on their OWN thread
        // and the dialog shows the progress. Cancel is DISABLED, Esc
        // does nothing, the dialog closes by itself at the end and
        // the run starts. The window speaks the SAME egui id and the
        // SAME veil as the confirm that spoke the word: one classic
        // window that MORPHS from the ask to the progress (the
        // user's review, 01/12/2026: two windows - the first closed,
        // a dark second, then a BIGGER one reborn - «molto brutto»).
        let spostamento_attivo = self
            .spostamento
            .as_ref()
            .map(|spostamento| (spostamento.fatti, spostamento.totale));
        if let Some((fatti, totale)) = spostamento_attivo {
            // The veil over the whole screen (the same law - and the
            // same AREA - of the confirmations).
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
            let risposta_dialogo = egui::Window::new("conferma")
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
                .show(ctx, |ui| {
                    // The classic window (C4): 480x287 - the header
                    // with the bin, the body with the count, the path
                    // and the progress, the footer with the busy
                    // doors.
                    ui.set_min_width(478.0);
                    ui.set_max_width(478.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let rett_testata = self.testata_finestra_classica(
                        ui,
                        tratto::cestino,
                        self.token.warn,
                        self.tr.confirm_clear_title(),
                        false,
                    );
                    self.trascina_da_testata(ui, rett_testata);
                    // The body (census 4.1.2): 175 tall.
                    let corpo_top = rett_testata.bottom();
                    let (_ritt, _) =
                        ui.allocate_exact_size(egui::vec2(478.0, 175.0), egui::Sense::hover());
                    let destinazione = match &self.preferenze.destination {
                        Destinazione::StessaCartella => String::new(),
                        Destinazione::Cartella(dir) => dir.to_string_lossy().into_owned(),
                    };
                    {
                        // The galleys first (the helpers borrow the ui
                        // mutably - the painter comes after).
                        // The count text (4.1.2.1) with the bold lead.
                        let mut corpo = egui::text::LayoutJob {
                            wrap: egui::text::TextWrapping::wrap_at_width(438.0),
                            ..Default::default()
                        };
                        corpo.append(
                            &self.tr.confirm_clear_lead(totale),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(
                                    14.0,
                                    egui::FontFamily::Name("Inter-Bold".into()),
                                ),
                                color: self.token.text,
                                ..Default::default()
                            },
                        );
                        corpo.append(
                            self.tr.confirm_clear_tail(),
                            0.0,
                            egui::TextFormat {
                                font_id: egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                color: self.token.muted,
                                ..Default::default()
                            },
                        );
                        let gallea_corpo = ui.fonts(|fonti| fonti.layout_job(corpo));
                        let gallea_percorso = galley_con_puntini_in_mezzo(
                            ui,
                            destinazione.clone(),
                            egui::FontId::new(12.0, egui::FontFamily::Monospace),
                            self.token.text,
                            144.5,
                        );
                        let pittore = ui.painter();
                        pittore.galley(
                            egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                            gallea_corpo,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            "4.1.2",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left(), corpo_top),
                                egui::vec2(478.0, 175.0),
                            ),
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.1",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 20.0, corpo_top + 20.0),
                                egui::vec2(438.0, 42.0),
                            ),
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.1.1",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 20.0, corpo_top + 22.0),
                                egui::vec2(87.39, 17.0),
                            ),
                        );
                        // The path box (4.1.2.2).
                        let rett_box = egui::Rect::from_min_size(
                            egui::pos2(rett_testata.left() + 20.0, corpo_top + 76.0),
                            egui::vec2(438.0, 38.0),
                        );
                        pittore.rect_filled(rett_box, 8.0, self.token.field);
                        pittore.rect_stroke(
                            rett_box,
                            8.0,
                            egui::Stroke::new(1.0_f32, self.token.border),
                            egui::StrokeKind::Inside,
                        );
                        let rett_cartella = egui::Rect::from_min_size(
                            egui::pos2(rett_box.left() + 13.0, rett_box.top() + 11.0),
                            egui::vec2(16.0, 16.0),
                        );
                        tratto::cartella(pittore, rett_cartella, self.token.muted);
                        pittore.galley(
                            egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                            gallea_percorso,
                            self.token.text,
                        );
                        crate::finestra::registro::registra("4.1.2.2", rett_box);
                        crate::finestra::registro::registra("4.1.2.2.1", rett_cartella);
                        crate::finestra::registro::registra(
                            "4.1.2.2.2",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_box.left() + 39.0, rett_box.top() + 12.0),
                                egui::vec2(144.5, 14.0),
                            ),
                        );
                        // The progress (4.1.2.3): the danger bar and
                        // the line with the mono counts.
                        let rett_binario = egui::Rect::from_min_size(
                            egui::pos2(rett_testata.left() + 20.0, corpo_top + 128.0),
                            egui::vec2(438.0, 6.0),
                        );
                        pittore.rect_filled(rett_binario, 6.0, self.token.track);
                        let frazione = if totale == 0 {
                            0.0
                        } else {
                            fatti as f32 / totale as f32
                        };
                        let rett_riempimento = egui::Rect::from_min_size(
                            rett_binario.min,
                            egui::vec2((rett_binario.width() * frazione).max(2.0), 6.0),
                        );
                        pittore.rect_filled(rett_riempimento, 6.0, self.token.danger);
                        crate::finestra::registro::registra(
                            "4.1.2.3",
                            egui::Rect::from_min_size(
                                egui::pos2(rett_testata.left() + 20.0, corpo_top + 128.0),
                                egui::vec2(438.0, 27.0),
                            ),
                        );
                        crate::finestra::registro::registra("4.1.2.3.1", rett_binario);
                        crate::finestra::registro::registra("4.1.2.3.1.1", rett_riempimento);
                        // The progress line: mono counts and muted
                        // words, laid by hand so the count boxes land
                        // their census seats.
                        let riga = egui::pos2(rett_testata.left() + 20.0, corpo_top + 140.0);
                        let testo_fatti = crate::texts::migliaia(fatti);
                        let testo_totale = crate::texts::migliaia(totale);
                        let gallea_fatti = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                testo_fatti.clone(),
                                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                self.token.text,
                            )
                        });
                        let gallea_di = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                " of ".to_owned(),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        let gallea_totale = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                testo_totale.clone(),
                                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                                self.token.text,
                            )
                        });
                        let gallea_coda = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                format!(" moved \u{B7} {}", self.tr.moving_esc_note()),
                                egui::FontId::new(12.0, egui::FontFamily::Proportional),
                                self.token.muted,
                            )
                        });
                        let largo_fatti = gallea_fatti.size().x;
                        let largo_di = gallea_di.size().x;
                        let largo_totale = gallea_totale.size().x;
                        pittore.galley(
                            egui::pos2(riga.x, riga.y + 1.0),
                            gallea_fatti,
                            self.token.text,
                        );
                        pittore.galley(
                            egui::pos2(riga.x + largo_fatti, riga.y + 1.0),
                            gallea_di,
                            self.token.muted,
                        );
                        pittore.galley(
                            egui::pos2(riga.x + largo_fatti + largo_di, riga.y + 1.0),
                            gallea_totale,
                            self.token.text,
                        );
                        pittore.galley(
                            egui::pos2(
                                riga.x + largo_fatti + largo_di + largo_totale,
                                riga.y + 1.0,
                            ),
                            gallea_coda,
                            self.token.muted,
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.3.2",
                            egui::Rect::from_min_size(riga, egui::vec2(438.0, 15.0)),
                        );
                        let passo = 7.23_f32;
                        crate::finestra::registro::registra(
                            "4.1.2.3.2.1",
                            egui::Rect::from_min_size(
                                egui::pos2(riga.x, riga.y + 1.0),
                                egui::vec2(testo_fatti.chars().count() as f32 * passo, 14.0),
                            ),
                        );
                        crate::finestra::registro::registra(
                            "4.1.2.3.2.2",
                            egui::Rect::from_min_size(
                                egui::pos2(riga.x + largo_fatti + largo_di, riga.y + 1.0),
                                egui::vec2(testo_totale.chars().count() as f32 * passo, 14.0),
                            ),
                        );
                    }
                    // The footer: Cancel DISABLED, the busy danger
                    // primary with the spinner.
                    let rett_piede = self.piede_finestra_classica(ui, corpo_top + 175.0);
                    let _risposta_cancel = self.porta_finestra_classica(
                        ui,
                        egui::Rect::from_min_size(
                            egui::pos2(rett_piede.left() + 152.63, rett_piede.top() + 13.0),
                            egui::vec2(81.03, 40.0),
                        ),
                        self.tr.cancel(),
                        self.token.field,
                        self.token.faint,
                        Some(egui::Stroke::new(1.0_f32, self.token.border)),
                        false,
                        "4.1.3.1",
                    );
                    let rett_primaria = egui::Rect::from_min_size(
                        egui::pos2(rett_piede.left() + 243.66, rett_piede.top() + 13.0),
                        egui::vec2(218.34, 40.0),
                    );
                    {
                        let pittore = ui.painter();
                        pittore.rect_filled(rett_primaria, 8.0, self.token.danger);
                        let gallea_primaria = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.moving_title().to_owned(),
                                egui::FontId::new(
                                    14.0,
                                    egui::FontFamily::Name("Inter-SemiBold".into()),
                                ),
                                self.token.on_accent,
                            )
                        });
                        // The spinner rides BEFORE the word (census
                        // 4.1.3.2.1 at +16 of the door).
                        ui.ctx().request_repaint();
                        let centro_spin =
                            egui::pos2(rett_primaria.left() + 16.0 + 8.0, rett_primaria.center().y);
                        let istante = ui.ctx().input(|i| i.time) as f32;
                        let inizio = istante * 4.0;
                        let mut precedente: Option<egui::Pos2> = None;
                        for k in 0..=10 {
                            let angolo = inizio + (k as f32 / 10.0) * 4.4;
                            let punto = egui::pos2(
                                centro_spin.x + angolo.cos() * 7.0,
                                centro_spin.y + angolo.sin() * 7.0,
                            );
                            if let Some(prima) = precedente {
                                pittore.line_segment(
                                    [prima, punto],
                                    egui::Stroke::new(2.6_f32, self.token.on_accent),
                                );
                            }
                            precedente = Some(punto);
                        }
                        pittore.galley(
                            egui::pos2(
                                rett_primaria.left() + 16.0 + 16.0 + 6.0,
                                rett_primaria.center().y - gallea_primaria.size().y / 2.0,
                            ),
                            gallea_primaria,
                            self.token.on_accent,
                        );
                        crate::finestra::registro::registra("4.1.3.2", rett_primaria);
                        crate::finestra::registro::registra(
                            "4.1.3.2.1",
                            egui::Rect::from_center_size(
                                egui::pos2(
                                    rett_primaria.left() + 16.0 + 8.0,
                                    rett_primaria.center().y,
                                ),
                                egui::vec2(16.0, 16.0),
                            ),
                        );
                    }
                });
            if let Some(risposta) = risposta_dialogo {
                crate::finestra::registro::registra("4.1", risposta.response.rect);
            }
        } // The About popover (§9.3): anchored under the logo, closed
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
        // The view-switch toast (§7): bottom center, dark card, it
        // dismisses itself after five seconds or at its Dismiss.
        if let Some(iniziato) = self.toast_da {
            if iniziato.elapsed().as_secs() >= 5 {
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
        // The resize handles of the undecorated window (reviser law:
        // the window behaves like a normal Windows one - resize from
        // every border and corner).
        maniglie_del_bordo(ctx);
    }
}

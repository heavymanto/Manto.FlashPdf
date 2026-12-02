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

//! The wizard bottom navigation bar and the step indicator.

use super::*;

impl Finestra {
    pub(super) fn barra_di_navigazione(&mut self, ui: &mut egui::Ui, ctx: &Context) {
        let passo = self.passo_corrente();
        // The left door (census 3.1: 44 tall, the chevron LEFT with
        // 17 of air) - C1 (CLAUDE 14:17): the FIRST step paints NO
        // Back door at all («le porte che non fanno niente sono
        // rumore», the user's own note); the cancellation of the run
        // stays disabled behind RB-3.
        if !matches!(passo, PassoWizard::Uno) {
            let (testo_back, back_abilitato, torna_indietro) = match passo {
                PassoWizard::Uno => (self.tr.nav_back(), false, false),
                PassoWizard::Revisione => (self.tr.nav_back(), true, true),
                // TODO(backend): RB-3 - the run cancellation is not in
                // the batch yet, the door stays disabled.
                PassoWizard::Conversione => (self.tr.cancel(), false, false),
                PassoWizard::Riepilogo => (self.tr.nav_back_to_list(), true, true),
            };
            // The census 3.1 widths: the «Back to list» door of the
            // summary speaks 128.97 - our galley runs ~1.3 narrow, the
            // right pad absorbs it so the state label lands its census
            // attack edge (165.0).
            let pad_destro_back = if matches!(passo, PassoWizard::Riepilogo) {
                let galley = ui.fonts(|fonti| {
                    fonti.layout_no_wrap(
                        testo_back.to_owned(),
                        egui::FontId::new(14.0, egui::FontFamily::Proportional),
                        Color32::WHITE,
                    )
                });
                (128.97 - 17.0 - 14.0 * 1.15 - 6.0 - galley.size().x).max(17.0)
            } else {
                17.0
            };
            let porta_back = self.porta_iconata_pad(
                ui,
                tratto::chevron_sinistra,
                testo_back,
                14.0,
                44.0,
                17.0,
                pad_destro_back,
                self.token.card,
                Some(egui::Stroke::new(1.0_f32, self.token.strong)),
                back_abilitato,
            );
            crate::finestra::registro::registra("3.1", porta_back.rect);
            crate::finestra::registro::registra(
                "3.1.1",
                egui::Rect::from_min_size(
                    egui::pos2(
                        porta_back.rect.left() + 17.0,
                        porta_back.rect.center().y - 8.05,
                    ),
                    egui::vec2(16.1, 16.1),
                ),
            );
            if porta_back.clicked() && torna_indietro {
                match passo {
                    PassoWizard::Revisione => self.torna_al_passo_uno(),
                    PassoWizard::Riepilogo => self.torna_alla_revisione(),
                    _ => {}
                }
            }
            ui.add_space(12.0);
        }
        // The state of the step, muted.
        let riepilogo = match passo {
            PassoWizard::Uno => self.tr.status_ready_engine(self.versione_parlata()),
            PassoWizard::Revisione => {
                let destinazione = match &self.preferenze.destination {
                    Destinazione::StessaCartella => self.tr.output_same_folder().to_owned(),
                    Destinazione::Cartella(dir) => dir.to_string_lossy().into_owned(),
                };
                format!(
                    "{} · {} → {destinazione}",
                    self.tr.bottom_documents(self.session.rows().len()),
                    if self.preferenze.output == ModoUscita::Merged {
                        self.tr.output_merged()
                    } else {
                        self.tr.output_per_doc()
                    },
                )
            }
            // §5.4 speaks "Completed at <hh:mm> · <mode>"; the local
            // clock is not reachable without a new dependency (none
            // in the graph), so the completion speaks without the
            // hour - honest over invented.
            PassoWizard::Riepilogo => format!(
                "{} · {}",
                self.tr.bottom_completed(),
                if self.preferenze.output == ModoUscita::Merged {
                    self.tr.output_merged()
                } else {
                    self.tr.output_per_doc()
                },
            ),
            PassoWizard::Conversione => self.tr.stopping_note().to_owned(),
        };
        let _risposta_stato = self.etichetta_stato(
            ui,
            &riepilogo,
            if matches!(passo, PassoWizard::Uno) {
                "3.1"
            } else {
                "3.2"
            },
        );
        // The right cluster: the hint and the primary door.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            match passo {
                PassoWizard::Uno => {
                    // The Next door (C1/C2, CLAUDE 14:17): census 3.2,
                    // the two-state law - gray on the empty step, the
                    // soft accent once the list carries documents. The
                    // hint left the bar (C3): it rides the disabled
                    // hover as a tooltip.
                    let abilitato = !self.session.rows().is_empty();
                    let risposta_next = self.porta_next(ui, abilitato, self.tr.add_to_continue());
                    crate::finestra::registro::registra("3.2", risposta_next.rect);
                    crate::finestra::registro::registra(
                        "3.2.1",
                        egui::Rect::from_min_size(
                            egui::pos2(
                                risposta_next.rect.right() - 33.1,
                                risposta_next.rect.center().y - 8.05,
                            ),
                            egui::vec2(16.1, 16.1),
                        ),
                    );
                    if abilitato && risposta_next.clicked() {
                        self.torna_alla_revisione();
                    }
                }
                PassoWizard::Revisione => {
                    // The primary (census 3.3: the bolt at +20, the
                    // chevron at the right, radius 10, accent): a
                    // MANUAL door, content-sized - the census 262.34
                    // is the width its own count paints (porta_iconata
                    // carries no trailing chevron).
                    let testo = self.tr.action_convert_n(self.session.rows().len());
                    let gallea = ui.fonts(|fonti| {
                        fonti.layout_no_wrap(
                            testo,
                            egui::FontId::new(
                                14.0,
                                egui::FontFamily::Name("Inter-SemiBold".into()),
                            ),
                            self.token.on_accent,
                        )
                    });
                    // The door: bolt + word + chevron with the gap
                    // absorbing our font cut - the census 262.34
                    // lands exact with the census count, a short
                    // count keeps the door compact (clamped).
                    let gap_parola = (262.34 - 78.0 - gallea.size().x).clamp(6.0, 20.0);
                    let largo_porta =
                        20.0 + 16.0 + 6.0 + gallea.size().x + gap_parola + 16.0 + 20.0;
                    let (rett, risposta) =
                        ui.allocate_exact_size(egui::vec2(largo_porta, 44.0), egui::Sense::click());
                    let pittore = ui.painter();
                    pittore.rect_filled(rett, 10.0, self.token.accent);
                    let rett_fulmine = egui::Rect::from_min_size(
                        egui::pos2(rett.left() + 20.0, rett.center().y - 8.0),
                        egui::vec2(16.0, 16.0),
                    );
                    tratto::fulmine(pittore, rett_fulmine, self.token.on_accent);
                    // The word rides beside the bolt (§4.11) - with
                    // the census count it fills the door up to the
                    // chevron.
                    pittore.galley(
                        egui::pos2(
                            rett_fulmine.right() + 6.0,
                            rett.center().y - gallea.size().y / 2.0,
                        ),
                        gallea,
                        self.token.on_accent,
                    );
                    let rett_chevron = egui::Rect::from_min_size(
                        egui::pos2(rett.right() - 36.0, rett.center().y - 8.0),
                        egui::vec2(16.0, 16.0),
                    );
                    tratto::chevron_destra(pittore, rett_chevron, self.token.on_accent);
                    crate::finestra::registro::registra("3.3", rett);
                    crate::finestra::registro::registra("3.3.1", rett_fulmine);
                    crate::finestra::registro::registra("3.3.2", rett_chevron);
                    if risposta.clicked() {
                        self.converti(ctx);
                    }
                }
                PassoWizard::Conversione => {
                    // The disabled Next of the converting bar (C3,
                    // CLAUDE 14:17): census 3.3, the gray state - the
                    // hint rides its hover as a tooltip.
                    let risposta_next = self.porta_next(ui, false, self.tr.auto_next());
                    crate::finestra::registro::registra("3.3", risposta_next.rect);
                    crate::finestra::registro::registra(
                        "3.3.1",
                        egui::Rect::from_min_size(
                            egui::pos2(
                                risposta_next.rect.right() - 33.1,
                                risposta_next.rect.center().y - 8.05,
                            ),
                            egui::vec2(16.1, 16.1),
                        ),
                    );
                }
                PassoWizard::Riepilogo => {
                    // The primary of the summary is the dark New
                    // batch (§5.4): the inverse of the accent door,
                    // the plus stroke icon beside the word (census
                    // 3.5: 132.42 wide, the 16 px icon at +18 - the
                    // right pad absorbs our font cut).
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
                    let pad_destro_batch =
                        (132.42 - 18.0 - 16.1 - 6.0 - gallea_batch.size().x).max(8.0);
                    let porta_batch = self.porta_iconata_pad(
                        ui,
                        tratto::piu,
                        self.tr.action_new_batch(),
                        14.0,
                        44.0,
                        18.0,
                        pad_destro_batch,
                        self.token.text,
                        None,
                        true,
                    );
                    crate::finestra::registro::registra("3.5", porta_batch.rect);
                    crate::finestra::registro::registra(
                        "3.5.1",
                        egui::Rect::from_min_size(
                            egui::pos2(
                                porta_batch.rect.left() + 18.0,
                                porta_batch.rect.center().y - 8.05,
                            ),
                            egui::vec2(16.1, 16.1),
                        ),
                    );
                    if porta_batch.clicked() {
                        self.nuovo_batch();
                    }
                    ui.add_space(12.0);
                    // Convert again (census 3.4: the outlined
                    // 127.61x44 door): a MANUAL door - a Button would
                    // floor at its own padding law.
                    {
                        let gallea_ancora = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.convert_again().to_owned(),
                                egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                self.token.text,
                            )
                        });
                        let (rett_ancora, risposta_ancora) =
                            ui.allocate_exact_size(egui::vec2(127.61, 44.0), egui::Sense::click());
                        let pittore = ui.painter();
                        pittore.rect_filled(rett_ancora, 10.0, self.token.card);
                        pittore.rect_stroke(
                            rett_ancora,
                            10.0,
                            egui::Stroke::new(1.0_f32, self.token.strong),
                            egui::StrokeKind::Inside,
                        );
                        pittore.galley(
                            egui::pos2(
                                rett_ancora.center().x - gallea_ancora.size().x / 2.0,
                                rett_ancora.center().y - gallea_ancora.size().y / 2.0,
                            ),
                            gallea_ancora,
                            self.token.text,
                        );
                        crate::finestra::registro::registra("3.4", rett_ancora);
                        if risposta_ancora.clicked() {
                            self.converti(ctx);
                        }
                    }
                    ui.add_space(12.0);
                    // Export report (census 3.3): RB-6 speaks
                    // GUI-side now - the door builds the report of
                    // the resolved run and saves it (the dialog picks
                    // the path). It was painted quiet behind the
                    // backend request; the user's review (1 dic 2026)
                    // unblocked it.
                    {
                        let gallea_report = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                self.tr.action_export_report().to_owned(),
                                egui::FontId::new(14.0, egui::FontFamily::Proportional),
                                self.token.text,
                            )
                        });
                        let (rett_report, _) =
                            ui.allocate_exact_size(egui::vec2(122.41, 44.0), egui::Sense::hover());
                        let pittore = ui.painter();
                        pittore.rect_filled(rett_report, 10.0, self.token.field);
                        pittore.rect_stroke(
                            rett_report,
                            10.0,
                            egui::Stroke::new(1.0_f32, self.token.border),
                            egui::StrokeKind::Inside,
                        );
                        pittore.galley(
                            egui::pos2(
                                rett_report.center().x - gallea_report.size().x / 2.0,
                                rett_report.center().y - gallea_report.size().y / 2.0,
                            ),
                            gallea_report,
                            self.token.faint,
                        );
                        crate::finestra::registro::registra("3.3", rett_report);
                        if ui
                            .interact(
                                rett_report,
                                ui.id().with("export-report"),
                                egui::Sense::click(),
                            )
                            .clicked()
                        {
                            let report = self.report_testuale();
                            self.salva_report(report);
                        }
                    }
                }
            }
        });
    }

    /// (`Documents`, `Convert`, `Summary`) as circles and connecting
    /// lines, derived from the phase. Not clickable, an indicator
    /// only.
    pub(super) fn indicatore_dei_passi(&self, ui: &mut egui::Ui) {
        // The zero-based index of the phase: 0 the review, 1 the
        // conversion, 2 the summary. UX05: the indicator follows the
        // SCREEN (the manual step of Back included), not the derived
        // phase alone.
        let indice = match self.passo_corrente() {
            PassoWizard::Uno | PassoWizard::Revisione => 0,
            PassoWizard::Conversione => 1,
            PassoWizard::Riepilogo => 2,
        };
        let passi = [
            (1, self.tr.step_documents()),
            (2, self.tr.step_convert()),
            (3, self.tr.step_summary()),
        ];
        // The indicator ADAPTS to the room the bar leaves it: full
        // on a mockup-wide window (1280), compact on a narrow one,
        // and bare circles when even the words do not fit - never an
        // overflow into the right cluster.
        let stanza = ui.available_width();
        let (con_parole, lato, connettore, corpo) = if stanza < 280.0 {
            (false, 16.0, 14.0, 10.0)
        } else if stanza < 400.0 {
            (true, 18.0, 16.0, 11.0)
        } else {
            // The census stepper: 22 px circles, 32 x 1 connectors,
            // labels 13 with 7 of gap after the circle (the census
            // text groups: 22 + 7 + word).
            (true, 22.0, 32.0, 13.0)
        };
        // MEASURE FIRST: the census group (373 wide on screen 01)
        // rides CENTERED in the free span - a justified or wrapped
        // label would eat the whole band, so the words are laid out
        // by hand and a pinned scope owns the exact group rect.
        // The A1 rule (01/12/2026): the ACTIVE step label speaks
        // Inter 600 (SemiBold), the others Inter 400 - the bold is
        // wider, the group re-centers on it.
        let gallee: Vec<_> = passi
            .iter()
            .enumerate()
            .map(|(i, (_, nome))| {
                let raggiunto = i <= indice;
                let famiglia = if i == indice {
                    egui::FontFamily::Name("Inter-SemiBold".into())
                } else {
                    egui::FontFamily::Proportional
                };
                ui.fonts(|fonti| {
                    fonti.layout_no_wrap(
                        nome.to_string(),
                        egui::FontId::new(corpo, famiglia),
                        if raggiunto {
                            self.token.text
                        } else {
                            self.token.muted
                        },
                    )
                })
            })
            .collect();
        let respiro_interno = if con_parole { 8.0 } else { 4.0 };
        let respiro_esterno = if con_parole { 10.0 } else { 4.0 };
        let largo_parole: f32 = if con_parole {
            gallee.iter().map(|g| g.size().x).sum::<f32>()
                + respiro_interno * passi.len() as f32
                + lato * passi.len() as f32
        } else {
            lato * passi.len() as f32
        };
        let largo_gruppo = largo_parole
            + if passi.len() > 1 {
                respiro_esterno * 2.0 * (passi.len() - 1) as f32
                    + connettore * (passi.len() - 1) as f32
            } else {
                0.0
            };
        let banda = ui.max_rect();
        let inizio = banda.left() + (banda.width() - largo_gruppo) / 2.0;
        let rett_gruppo = egui::Rect::from_min_size(
            egui::pos2(inizio, banda.top()),
            egui::vec2(largo_gruppo, lato),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(rett_gruppo)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                // The census rects (the group, the per-step texts,
                // the circles, the separators) speak the loop
                // counters.
                let mut inizio_gruppo = egui::Pos2::ZERO;
                let mut fine_gruppo = egui::Pos2::ZERO;
                for (i, (numero, _)) in passi.iter().enumerate() {
                    if i > 0 {
                        ui.add_space(respiro_esterno);
                        // The connecting line: `accent` up to the
                        // reached step, `strong` after it (census:
                        // 32 x 1).
                        let colore = if i <= indice {
                            self.token.accent
                        } else {
                            self.token.strong
                        };
                        let (rett, _) = ui
                            .allocate_exact_size(egui::vec2(connettore, 1.0), egui::Sense::hover());
                        ui.painter().rect_filled(rett, 0.5_f32, colore);
                        crate::finestra::registro::registra(
                            if i == 1 { "1.2.2" } else { "1.2.4" },
                            rett,
                        );
                        ui.add_space(respiro_esterno);
                    }
                    // The circle: painted by hand - a Button would
                    // floor at interact_size (36). A COMPLETED step
                    // (census 04: 1.2.1.1.1) wears the 12 px stroke
                    // CHECK, only the CURRENT one speaks its number.
                    let raggiunto = i <= indice;
                    let completato = i < indice;
                    let (rett_c, _) =
                        ui.allocate_exact_size(egui::vec2(lato, lato), egui::Sense::hover());
                    let pittore = ui.painter();
                    if raggiunto {
                        pittore.rect_filled(rett_c, lato / 2.0, self.token.accent);
                    } else {
                        pittore.rect_filled(rett_c, lato / 2.0, self.token.chrome);
                        pittore.rect_stroke(
                            rett_c,
                            lato / 2.0,
                            egui::Stroke::new(1.0_f32, self.token.strong),
                            egui::StrokeKind::Inside,
                        );
                    }
                    let colore_numero = if raggiunto {
                        self.token.on_accent
                    } else {
                        self.token.muted
                    };
                    if completato {
                        tratto::spunta(
                            pittore,
                            egui::Rect::from_center_size(rett_c.center(), egui::vec2(12.0, 12.0)),
                            self.token.on_accent,
                        );
                        crate::finestra::registro::registra(
                            match i {
                                0 => "1.2.1.1.1",
                                1 => "1.2.3.1.1",
                                _ => "1.2.5.1.1",
                            },
                            egui::Rect::from_center_size(rett_c.center(), egui::vec2(12.0, 12.0)),
                        );
                    } else {
                        let gallea_numero = ui.fonts(|fonti| {
                            fonti.layout_no_wrap(
                                numero.to_string(),
                                egui::FontId::new(corpo, egui::FontFamily::Proportional),
                                colore_numero,
                            )
                        });
                        pittore.galley(
                            egui::pos2(
                                rett_c.center().x - gallea_numero.size().x / 2.0,
                                rett_c.center().y - gallea_numero.size().y / 2.0,
                            ),
                            gallea_numero,
                            colore_numero,
                        );
                    }
                    crate::finestra::registro::registra(
                        match i {
                            0 => "1.2.1.1",
                            1 => "1.2.3.1",
                            _ => "1.2.5.1",
                        },
                        rett_c,
                    );
                    if i == 0 {
                        inizio_gruppo = rett_c.left_top();
                    }
                    if con_parole {
                        ui.add_space(respiro_interno);
                        // The word: the pre-measured galley, painted
                        // beside the circle at the census height.
                        let (rett_t, _) = ui.allocate_exact_size(
                            egui::vec2(gallee[i].size().x, lato),
                            egui::Sense::hover(),
                        );
                        let colore_parola = if raggiunto {
                            self.token.text
                        } else {
                            self.token.muted
                        };
                        ui.painter().galley(
                            egui::pos2(rett_t.left(), rett_t.center().y - gallee[i].size().y / 2.0),
                            gallee[i].clone(),
                            colore_parola,
                        );
                        fine_gruppo = egui::pos2(rett_t.right(), rett_c.bottom());
                        crate::finestra::registro::registra(
                            match i {
                                0 => "1.2.1",
                                1 => "1.2.3",
                                _ => "1.2.5",
                            },
                            egui::Rect::from_min_max(
                                rett_c.left_top(),
                                egui::pos2(rett_t.right(), rett_c.bottom()),
                            ),
                        );
                    }
                }
                crate::finestra::registro::registra(
                    "1.2",
                    egui::Rect::from_min_max(inizio_gruppo, fine_gruppo),
                );
            },
        );
    }
}

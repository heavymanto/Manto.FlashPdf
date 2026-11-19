// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Layer 2 of I-13 (series T15p-T15t, ADR-0013): the egui shell. It
//! paints every pixel, so the MantoPad themes apply to the letter;
//! it owns no conversion, discovery or merge logic - the injected
//! [`Session`] decides everything, the window only carves it at
//! every pass. The `giro` of one pass is the same `update` eframe
//! calls, callable headless (the `mrp-gui` pattern): the whole shell
//! is fast-lane testable. The actions (add, convert, the worker
//! marshalling via `ctx.request_repaint`) arrive in T15r.

use eframe::egui::{self, Align2, Color32, Context, FontId};

use crate::core::{Session, StatusState};
use crate::lang::Lang;
use crate::temi::stile::{self, Tavolozza};
use crate::temi::term::ThemeId;
use crate::texts::Catalog;

/// The window of `MantoConvertPdf-GUI.exe`.
pub struct Finestra {
    /// The session this window presents (I-13 layer 1, injected).
    session: Session,
    /// The texts of the window (the column headers): kept in step
    /// with the session's language by [`Finestra::set_language`] -
    /// one door, they can never diverge.
    tr: Catalog,
    /// The theme the window wears.
    theme: ThemeId,
    /// The palette of the theme (recomputed when the theme changes).
    tavolozza: Tavolozza,
    /// The theme the palette and the egui visuals were computed for.
    tema_applicato: Option<ThemeId>,
}

impl Finestra {
    /// The window over a session, wearing a theme. The factory call
    /// of `main` and of the tests (no `CreationContext`: there is
    /// nothing to install yet).
    pub fn nuova(session: Session, theme: ThemeId) -> Finestra {
        Finestra {
            session,
            tr: Catalog::default(),
            theme,
            tavolozza: Tavolozza::di(theme),
            tema_applicato: None,
        }
    }

    /// The session, read-only from the outside: the actions of T15r
    /// mutate it through the shell, never around it.
    pub fn session(&self) -> &Session {
        &self.session
    }

    /// Swaps the theme of a live window: the next pass repaints with
    /// the new visuals (the settings popup of T15s speaks here).
    pub fn set_theme(&mut self, theme: ThemeId) {
        self.theme = theme;
    }

    /// Speaks a language for the window (columns) and for the session
    /// (status lines) together.
    pub fn set_language(&mut self, lang: Lang) {
        self.tr = Catalog::new(lang);
        self.session.set_language(lang);
    }

    /// The status line color of a core state (the T15l D5 law on the
    /// MantoPad palette): ok is the green of the theme, a stale
    /// filter the warning yellow, a failure the error red.
    pub fn status_color(&self, state: StatusState) -> Color32 {
        match state {
            StatusState::Ok => self.tavolozza.log_info,
            StatusState::Stale => self.tavolozza.log_avviso,
            StatusState::Failed => self.tavolozza.log_errore,
        }
    }

    /// One pass of the window: the same `update` eframe calls on
    /// every frame, and what the tests call headless.
    pub fn giro(&mut self, ctx: &Context) {
        // The colors of egui (panels, menus, popups) are those of the
        // theme: recomputed only when the theme changes.
        if self.tema_applicato != Some(self.theme) {
            self.tavolozza = Tavolozza::di(self.theme);
            ctx.set_visuals(stile::visuals(&self.tavolozza));
            self.tema_applicato = Some(self.theme);
        }
        // The palette of the pass, registered for the popups (T15s).
        stile::registra(ctx, &self.tavolozza);
        // The status line, always on: the whole sentence comes from
        // the core, the window only colors it by state. Hand-placed
        // so the color is the state color (a plain Label would keep
        // the style text color).
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            let line = self.session.status_text();
            let color = self.status_color(self.session.status_state());
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width().max(0.0), 22.0),
                egui::Sense::hover(),
            );
            ui.painter().text(
                rect.left_center() + egui::vec2(8.0, 0.0),
                Align2::LEFT_CENTER,
                line,
                FontId::default(),
                color,
            );
        });
        // The rows: a pure carving of the session (name, outcome,
        // time, fallback reasons) under the localized headers. Zero
        // decisions here - everything comes from the core. The
        // headers are PLAIN labels: `ui.strong` would paint them in
        // `strong_text_color`, which the MantoPad palette sets to the
        // ACTIVE widget stroke (the risalto - white on Chiaro):
        // invisible on the panel. MantoPad paints plain or weak text
        // on its panels, the strong color is for the slider thumbs.
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::Grid::new("rows").num_columns(4).show(ui, |ui| {
                ui.label(self.tr.column_document());
                ui.label(self.tr.column_status());
                ui.label(self.tr.column_time());
                ui.label(self.tr.column_reasons());
                ui.end_row();
                for row in self.session.rows() {
                    ui.label(&row.name);
                    ui.label(self.tr.row_status(&row.status));
                    ui.label(row.ms.map(|ms| format!("{ms} ms")).unwrap_or_default());
                    ui.label(row.reason.as_deref().unwrap_or_default());
                    ui.end_row();
                }
            });
        });
    }
}

impl eframe::App for Finestra {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.giro(ctx);
    }
}

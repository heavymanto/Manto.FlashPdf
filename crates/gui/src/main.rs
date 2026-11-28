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

//! `MantoConvertPdf-GUI.exe` (I-13): the desktop window. The CLI stays
//! `MantoConvertPdf-CLI.exe` - the two executables are side by side,
//! self-describing, and independent (family naming, reviser decision
//! 19 nov 2026; no no-args dispatch, pre-T14 decision unchanged).
//!
//! T15q: the entry point moved from the nwg shell to eframe (the
//! series plan of T15p-T15t, ADR-0013); the old shell and its painter
//! are gone, `main` is a thin composition: settings, session, window.

// The console stays in debug builds (early crashes are readable),
// the release window is console-less.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use batch::ExistingFiles;

use gui::core::{Session, SessionOptions};
use gui::finestra::Finestra;
use gui::settings::Settings;

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    // The user's language and theme, if they ever chose them: a
    // missing or broken file is the factory default (English, follow
    // the system theme).
    let settings = Settings::load(&Settings::path());
    // The session the window presents (the options the nwg shell
    // built: no filter, no recursion, overwrite on collision).
    let session = Session::new(SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    // A chosen theme is worn as is; a fresh install (no choice yet)
    // follows the Windows theme when the context already speaks it,
    // with Dark as the honest fallback (the live follow is UX03, the
    // title bar owns it).
    let mut finestra = Finestra::nuova(session, settings.theme.unwrap_or(gui::tema::ThemeId::Dark));
    // The persisted preferences of the redesign (UX02): language,
    // collision policy, output mode, destination folder - the theme
    // is worn above, the tint and the layout speak when their views
    // arrive.
    finestra.imposta_preferenze(&settings);
    // The project icon in the title bar and the taskbar. UX03: the
    // window drops the system decorations - the chrome is ours
    // (§3), the resize handles and the drag zone live in the shell.
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_inner_size([1000.0, 700.0])
        .with_min_inner_size([480.0, 320.0])
        .with_title(gui::texts::window_title());
    if let Some(icona) = gui::icona::icona_finestra() {
        viewport = viewport.with_icon(std::sync::Arc::new(icona));
    }
    let opzioni = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    match eframe::run_native(
        "MantoConvertPdf",
        opzioni,
        Box::new(move |cc| {
            // The fonts are registered BEFORE the first pass (UX01:
            // Inter, JetBrains Mono and the icon family):
            // `set_fonts` becomes active at the start of the NEXT
            // pass, so a fresh install can never hit an unbound
            // family.
            cc.egui_ctx.set_fonts(gui::fonti::definizioni());
            // The system theme, if the context already speaks it and
            // the user never picked one.
            if settings.theme.is_none()
                && let Some(sistema) = cc.egui_ctx.input(|i| i.raw.system_theme)
            {
                let tema = match sistema {
                    eframe::egui::Theme::Light => gui::tema::ThemeId::Light,
                    eframe::egui::Theme::Dark => gui::tema::ThemeId::Dark,
                };
                finestra.set_theme(tema);
            }
            Ok(Box::new(finestra))
        }),
    ) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("the window could not start: {e}");
            1
        }
    }
}

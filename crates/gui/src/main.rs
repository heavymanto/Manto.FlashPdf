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
    // missing or broken file is the factory default (English, Dark).
    let settings = Settings::load(&Settings::path());
    // The session the window presents (the options the nwg shell
    // built: no filter, no recursion, overwrite on collision).
    let session = Session::new(SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    let mut finestra = Finestra::nuova(session, settings.theme);
    finestra.set_language(settings.lang);
    finestra.set_stile(settings.stile);
    // The project icon in the title bar and the taskbar.
    let mut viewport = eframe::egui::ViewportBuilder::default()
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
            // The icon family is registered BEFORE the first pass
            // (T15-icone): `set_fonts` becomes active at the start of
            // the NEXT pass, so a fresh install that wears icons
            // (from `settings.txt`) can never hit an unbound family.
            cc.egui_ctx.set_fonts(gui::icone::definizioni());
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

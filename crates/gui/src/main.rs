// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `MantoConvertPdf-GUI.exe` (I-13): the desktop window. The CLI stays
//! `MantoConvertPdf-CLI.exe` - the two executables are side by side,
//! self-describing, and independent (family naming, reviser decision
//! 19 nov 2026; no no-args dispatch, pre-T14 decision unchanged).

// The console stays in debug builds (early crashes are readable),
// the release window is console-less.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(message) = gui::shell::run() {
        native_windows_gui::error_message("MantoConvertPdf", &message);
        std::process::exit(1);
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! `MantoConvertPdf.exe` (I-13): the desktop window. The CLI stays
//! `mantoconvert.exe` - the two executables are side by side and
//! independent (reviser decision, pre-T14): no no-args dispatch.

// The console stays in debug builds (early crashes are readable),
// the release window is console-less.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    if let Err(message) = gui::shell::run() {
        native_windows_gui::error_message("MantoConvertPdf", &message);
        std::process::exit(1);
    }
}

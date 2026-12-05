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
// The DPI manifest of the executable (windows/app.rc + app.manifest).
//
// WHY: winit calls SetProcessDpiAwarenessContext at startup, but the
// call LOSES to a DPI context the process inherited from its
// launcher - launched from a context that already spoke DPI, the
// app ran UNAWARE: Windows bitmap-stretched it at 200%, every click
// landed half a button away (the "blocked" language menu) and the
// 1280x800 window stretched past the bottom of the screen (the
// "cut" boxes of the user review, 29 nov 2026). A manifest wins
// over any inheritance, whatever the launcher.
//
// windres ships with the GNU toolchain (the msvc toolchain does not
// link on this machine, ADR-0013 territory); zero new crates.
fn main() {
    println!("cargo:rerun-if-changed=windows/app.manifest");
    println!("cargo:rerun-if-changed=windows/app.rc");
    println!("cargo:rerun-if-changed=windows/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu")
    {
        let out_dir = std::env::var("OUT_DIR").expect("OUT_DIR speaks");
        let obj = std::path::Path::new(&out_dir).join("app_manifest.o");
        let rc_dir = std::path::Path::new(
            &std::env::var("CARGO_MANIFEST_DIR").expect("the manifest dir speaks"),
        )
        .join("windows");
        let esito = std::process::Command::new("windres")
            .current_dir(&rc_dir)
            .arg("app.rc")
            .arg("-O")
            .arg("coff")
            .arg("-o")
            .arg(&obj)
            .status();
        match esito {
            Ok(stato) if stato.success() => {
                println!("cargo:rustc-link-arg={}", obj.display());
            }
            _ => {
                println!("cargo:warning=the DPI manifest could not be embedded (windres failed)");
            }
        }
    }
}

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

//! The settings that survive the session (T15m): the language, the
//! theme and the button style (T15-icone), in an ASCII-tolerant
//! `settings.txt` next to the exe. Pattern recycled from
//! Manto.RustPad (`mrp-tui\src\settings.rs`). One `key=value` line
//! each, `#` for comments, anything the reader does not understand
//! becomes the default of that key - never an error (a hand edit in
//! Notepad cannot break the start). The file travels with the
//! executable (series T15i decision), not in %APPDATA%.

use std::io;
use std::path::{Path, PathBuf};

use crate::lang::Lang;
use crate::temi::term::ThemeId;

/// The button style of the surface (T15-icone, reviser Q1): the
/// written labels the reviser already approved - the default - or
/// the ratified glyphs of `crate::icone`. Both stay in the exe: the
/// choice lives here so the same window can wear either.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StilePulsanti {
    /// The written labels (the default: a fresh install keeps the
    /// design the reviser approved).
    Testo,
    /// The glyphs: the doors speak icons, the T15v tooltips speak
    /// the labels.
    Icone,
}

impl StilePulsanti {
    /// The factory default: the written labels.
    pub const DEFAULT: StilePulsanti = StilePulsanti::Testo;

    /// The stable code of the settings file.
    pub fn code(&self) -> &'static str {
        match self {
            StilePulsanti::Testo => "text",
            StilePulsanti::Icone => "icons",
        }
    }

    /// Reads a code of the settings file: `None` for anything else
    /// (the reader then keeps the default).
    pub fn parse(code: &str) -> Option<StilePulsanti> {
        match code {
            "text" => Some(StilePulsanti::Testo),
            "icons" => Some(StilePulsanti::Icone),
            _ => None,
        }
    }
}

/// The persisted settings: what the popup writes on OK and what the
/// shell reads at startup (D26-D28).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    /// The language the surface speaks.
    pub lang: Lang,
    /// The theme the surface wears.
    pub theme: ThemeId,
    /// The button style the surface wears (T15-icone).
    pub stile: StilePulsanti,
}

impl Default for Settings {
    /// The factory defaults: English and Dark - the MantoPad theme
    /// the reviser picked for the egui shell (Q6, T15p passo 0); a
    /// missing file is a fresh install.
    fn default() -> Settings {
        Settings::DEFAULT
    }
}

impl Settings {
    /// The factory defaults.
    pub const DEFAULT: Settings = Settings {
        lang: Lang::DEFAULT,
        theme: ThemeId::DEFAULT,
        stile: StilePulsanti::DEFAULT,
    };

    /// Where the settings live: next to the executable (they travel
    /// with the program, series T15i decision).
    pub fn path() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(Path::to_path_buf))
            .unwrap_or_default()
            .join("settings.txt")
    }

    /// The tolerant reader: one `key=value` per line, `#` comments,
    /// trimmed and lowercased codes. An unknown key or value leaves
    /// that key at its default; everything else is ignored.
    pub fn from_text(text: &str) -> Settings {
        let mut settings = Settings::DEFAULT;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim().to_ascii_lowercase();
            match key.trim().to_ascii_lowercase().as_str() {
                "lang" => {
                    if let Some(lang) = Lang::from_code(&value) {
                        settings.lang = lang;
                    }
                }
                "theme" => {
                    if let Some(theme) = ThemeId::parse(&value) {
                        settings.theme = theme;
                    }
                }
                "buttons" => {
                    if let Some(stile) = StilePulsanti::parse(&value) {
                        settings.stile = stile;
                    }
                }
                _ => {}
            }
        }
        settings
    }

    /// The file text: a comment that says what the file is, then the
    /// three lines. Deterministic, ASCII.
    pub fn to_text(&self) -> String {
        format!(
            "# MantoConvertPdf settings: language, theme and button style, saved by the program.\n\
             # Delete this file to return to the defaults (English, dark, text buttons).\n\
             lang={}\n\
             theme={}\n\
             buttons={}\n",
            self.lang.code(),
            self.theme.code(),
            self.stile.code()
        )
    }

    /// Reads the settings of a path: a missing, unreadable or broken
    /// file is the factory default - the start never fails on it.
    pub fn load(path: &Path) -> Settings {
        std::fs::read_to_string(path)
            .map(|text| Settings::from_text(&text))
            .unwrap_or_default()
    }

    /// Writes the settings to a path. The only fallible side: the
    /// caller decides how to speak a failure (the shell ignores it -
    /// the settings are a courtesy, not a contract).
    pub fn save(path: &Path, settings: &Settings) -> io::Result<()> {
        std::fs::write(path, settings.to_text())
    }
}

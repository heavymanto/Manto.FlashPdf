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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The settings that survive the session (UX01, ADR-0019): the
//! language and an OPTIONAL theme, in an ASCII-tolerant
//! `settings.txt` next to the exe. A fresh install carries no theme
//! and follows the Windows one; the first explicit choice of the
//! user is remembered. The retired six-theme codes migrate through
//! `ThemeId::parse`, and the eliminated `buttons=` key (T15-icone)
//! is simply not ours anymore - a file that still speaks it ignores
//! the line. Pattern recycled from Manto.RustPad
//! (`mrp-tui\src\settings.rs`): one `key=value` line each, `#` for
//! comments, anything the reader does not understand becomes the
//! default of that key - never an error (a hand edit in Notepad
//! cannot break the start). The file travels with the executable
//! (series T15i decision), not in %APPDATA%.

use std::io;
use std::path::{Path, PathBuf};

use crate::lang::Lang;
use crate::tema::ThemeId;

/// The persisted settings: what the surface writes when the user
/// picks and what the shell reads at startup.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Settings {
    /// The language the surface speaks.
    pub lang: Lang,
    /// The theme the surface wears: `None` follows the Windows theme
    /// (a fresh install, or a user who never picked).
    pub theme: Option<ThemeId>,
}

impl Default for Settings {
    /// The factory defaults: English, no theme (follow the system).
    fn default() -> Settings {
        Settings::DEFAULT
    }
}

impl Settings {
    /// The factory defaults.
    pub const DEFAULT: Settings = Settings {
        lang: Lang::DEFAULT,
        theme: None,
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
    /// that key at its default; everything else is ignored (the
    /// `buttons` key of the retired button style is unknown now).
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
                    // The parse migrates the retired six-theme codes;
                    // an unknown value stays None (follow the system).
                    settings.theme = ThemeId::parse(&value);
                }
                _ => {}
            }
        }
        settings
    }

    /// The file text: a comment that says what the file is, then the
    /// lines that carry a choice (no `theme=` line while following
    /// the system). Deterministic, ASCII.
    pub fn to_text(&self) -> String {
        let tema = match self.theme {
            Some(tema) => format!("theme={}\n", tema.code()),
            None => String::new(),
        };
        format!(
            "# MantoConvertPdf settings: language and theme, saved by the program.\n\
             # Delete this file to return to the defaults (English, follow the system theme).\n\
             lang={}\n\
             {tema}",
            self.lang.code(),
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

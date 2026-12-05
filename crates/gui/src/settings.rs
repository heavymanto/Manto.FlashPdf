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
use crate::tema::{ThemeId, Tinta};

/// The view layout of the surface (§1): the two views of the same
/// state. Persisted; the first run speaks the wizard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// The wizard: one step at a time (the default).
    StepByStep,
    /// Everything on one screen.
    SingleScreen,
}

impl Layout {
    /// The stable code of `settings.txt`.
    pub fn code(self) -> &'static str {
        match self {
            Layout::StepByStep => "step",
            Layout::SingleScreen => "single",
        }
    }

    /// The tolerant parse: unknown values are `None`.
    pub fn parse(s: &str) -> Option<Layout> {
        match s.trim().to_ascii_lowercase().as_str() {
            "step" => Some(Layout::StepByStep),
            "single" => Some(Layout::SingleScreen),
            _ => None,
        }
    }
}

/// The output mode of the surface (§5.2): one PDF per document, or
/// all the documents fused. Persisted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoUscita {
    /// One PDF per document, named after it (the default).
    PerDocument,
    /// One merged PDF, in list order.
    Merged,
}

impl ModoUscita {
    /// The stable code of `settings.txt`.
    pub fn code(self) -> &'static str {
        match self {
            ModoUscita::PerDocument => "per-document",
            ModoUscita::Merged => "merged",
        }
    }

    /// The tolerant parse: unknown values are `None`.
    pub fn parse(s: &str) -> Option<ModoUscita> {
        match s.trim().to_ascii_lowercase().as_str() {
            "per-document" => Some(ModoUscita::PerDocument),
            "merged" => Some(ModoUscita::Merged),
            _ => None,
        }
    }
}

/// The destination of the output (§5.2): next to each document, or a
/// folder of its own. Persisted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destinazione {
    /// `Same folder as each document` (the default). RB-1 owns the
    /// real per-document path: until it lands, the session anchors
    /// the separate output on the first input's parent (the honest
    /// approximation of the single-folder adds).
    StessaCartella,
    /// The chosen folder.
    Cartella(PathBuf),
}

impl Destinazione {
    /// The stable line of `settings.txt`: `same`, or the path.
    pub fn riga(&self) -> String {
        match self {
            Destinazione::StessaCartella => "same".to_owned(),
            Destinazione::Cartella(percorso) => percorso.to_string_lossy().into_owned(),
        }
    }

    /// The tolerant parse: `same`, or any other trimmed text as the
    /// folder path (an empty value is the default, not the root).
    pub fn parse(riga: &str) -> Destinazione {
        let riga = riga.trim();
        if riga.eq_ignore_ascii_case("same") || riga.is_empty() {
            Destinazione::StessaCartella
        } else {
            Destinazione::Cartella(PathBuf::from(riga))
        }
    }
}

/// The persisted settings: what the surface writes when the user
/// picks and what the shell reads at startup (§1 persistence table:
/// theme, tint, language, layout, output mode, destination, the two
/// existing-files flags - plus the seen-once view-switch toast).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The language the surface speaks.
    pub lang: Lang,
    /// The theme the surface wears: `None` follows the Windows theme
    /// (a fresh install, or a user who never picked).
    pub theme: Option<ThemeId>,
    /// The tint of the theme (cool the default).
    pub tint: Tinta,
    /// The view layout (Step by step on first run).
    pub layout: Layout,
    /// The output mode.
    pub output: ModoUscita,
    /// The destination.
    pub destination: Destinazione,
    /// Whether existing PDFs are overwritten (default) or skipped.
    pub overwrite_existing: bool,
    /// Whether the destination folder is cleared first (default off;
    /// the Recycle Bin move is RB-1's sibling, ADR-0020 territory).
    pub clear_destination_first: bool,
    /// Whether folder adds include the subfolders (CLAUDE's voice 18,
    /// default on): ONE value for the whole app - the drop-zone
    /// checkbox of step 1 and the Sources checkbox of the Options
    /// panel speak it. It rules the NEXT adds only; the list on the
    /// screen never rescans.
    pub subfolders: bool,
    /// Whether the view-switch toast was already seen once.
    pub seen_view_switch_toast: bool,
}

impl Default for Settings {
    /// The factory defaults: English, no theme (follow the system),
    /// and the redesign defaults of §1.
    fn default() -> Settings {
        Settings::DEFAULT
    }
}

impl Settings {
    /// The factory defaults.
    pub const DEFAULT: Settings = Settings {
        lang: Lang::DEFAULT,
        theme: None,
        tint: Tinta::Cool,
        layout: Layout::StepByStep,
        output: ModoUscita::PerDocument,
        destination: Destinazione::StessaCartella,
        overwrite_existing: true,
        clear_destination_first: false,
        subfolders: true,
        seen_view_switch_toast: false,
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
    /// trimmed values. An unknown key or value leaves that key at its
    /// default; everything else is ignored (the `buttons` key of the
    /// retired button style is unknown now). The file is UTF-8 (a
    /// destination path can speak any letter of the user), a hand
    /// edit in Notepad cannot break the start.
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
            let key = key.trim().to_ascii_lowercase();
            match key.as_str() {
                "lang" => {
                    // The code is ASCII: the reader normalizes the case
                    // (a destination path, instead, is never touched).
                    if let Some(lang) = Lang::from_code(&value.trim().to_ascii_lowercase()) {
                        settings.lang = lang;
                    }
                }
                "theme" => {
                    // The parse migrates the retired six-theme codes;
                    // an unknown value stays None (follow the system).
                    settings.theme = ThemeId::parse(value);
                }
                "tint" => {
                    if let Some(tinta) = Tinta::parse(value) {
                        settings.tint = tinta;
                    }
                }
                "layout" => {
                    if let Some(layout) = Layout::parse(value) {
                        settings.layout = layout;
                    }
                }
                "output" => {
                    if let Some(output) = ModoUscita::parse(value) {
                        settings.output = output;
                    }
                }
                "destination" => {
                    settings.destination = Destinazione::parse(value);
                }
                "overwrite" => {
                    settings.overwrite_existing = on_off(value, settings.overwrite_existing);
                }
                "clear" => {
                    settings.clear_destination_first =
                        on_off(value, settings.clear_destination_first);
                }
                "subfolders" => {
                    settings.subfolders = on_off(value, settings.subfolders);
                }
                "toast" => {
                    settings.seen_view_switch_toast =
                        on_off(value, settings.seen_view_switch_toast);
                }
                _ => {}
            }
        }
        settings
    }

    /// The file text: a comment that says what the file is, then one
    /// line per preference (no `theme=` line while following the
    /// system). Deterministic, UTF-8.
    pub fn to_text(&self) -> String {
        let tema = match self.theme {
            Some(tema) => format!("theme={}\n", tema.code()),
            None => String::new(),
        };
        format!(
            "# MantoFlashPdf settings: language, theme, tint, layout, output and existing-files choices.\n\
             # Delete this file to return to the defaults (English, follow the system theme).\n\
             lang={}\n\
             {tema}\
             tint={}\n\
             layout={}\n\
             output={}\n\
             destination={}\n\
             overwrite={}\n\
             clear={}\n\
             subfolders={}\n\
             toast={}\n",
            self.lang.code(),
            self.tint.code(),
            self.layout.code(),
            self.output.code(),
            self.destination.riga(),
            on_off_code(self.overwrite_existing),
            on_off_code(self.clear_destination_first),
            on_off_code(self.subfolders),
            on_off_code(self.seen_view_switch_toast),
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

/// The tolerant parse of an on/off value: unknown text keeps the
/// current value (never an error, the RustPad law).
fn on_off(valore: &str, attuale: bool) -> bool {
    match valore.trim().to_ascii_lowercase().as_str() {
        "on" => true,
        "off" => false,
        _ => attuale,
    }
}

/// The stable code of a bool.
fn on_off_code(valore: bool) -> &'static str {
    if valore { "on" } else { "off" }
}

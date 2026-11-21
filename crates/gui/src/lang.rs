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

//! The languages the GUI speaks (T15j, series verbale
//! `TMP\t15i\passo0\verbale-serie.md`). Reviser decision, 19 nov 2026:
//! English and Italian live in the code, **English is the default**
//! and nothing sniffs the system language. The technique is recycled
//! from Manto.RustPad (`mrp-core\src\lang.rs`), shrunk to what this
//! shell needs: no external files, no reader - the languages are
//! modules (T15k turns `texts` into a catalog on this enum).

/// A language of the shell. The variant order is the menu order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    /// English: the default and the guaranteed fallback.
    En,
    /// Italian.
    It,
}

impl Lang {
    /// Both languages, in combo order (English first: the default).
    pub const ALL: [Lang; 2] = [Lang::En, Lang::It];

    /// The reviser's default: English, no system detection.
    pub const DEFAULT: Lang = Lang::En;

    /// The stable code of the language - what `settings.txt` and the
    /// combo carry ("en", "it").
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::It => "it",
        }
    }

    /// The tolerant parse for `settings.txt`: a code that is not ours
    /// is `None` and the caller falls back to the default, never an
    /// error (pattern `mrp-tui\src\settings.rs`).
    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|lang| lang.code() == code)
    }

    /// The language's own name in the settings combo: an Italian sees
    /// "Italiano", not a translation of "English".
    pub fn name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::It => "Italiano",
        }
    }
}

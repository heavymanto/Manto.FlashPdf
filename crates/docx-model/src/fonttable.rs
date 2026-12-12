// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The fontTable vocabulary (I-02 amendment, G3 L-FONTTABLE (b),
//! 12 Dec 2026, verbale `TMP\g3\wt-fonttable\verbale.md` §2): one
//! `w:font` declaration per family name the document may request,
//! with the two attributes LibreOffice's substitution of a missing
//! family reads - the `w:family` class and the `w:pitch`. The
//! verbale's attribute matrix (M1, 24 variants) measured every
//! other attribute inert: altName, panose, charset, sig and
//! notTrueType never change the substitute, so they stay out of
//! the decision (`alt_name` is carried for the report only).

/// The `w:family` class of one fontTable declaration (ST_FontFamily):
/// the class LibreOffice maps a missing family through. `Auto` is a
/// value Word writes on real voices - per the measured law an auto
/// voice behaves exactly like NO voice (the class comes from the
/// style chain instead), so the consumers treat `Some(Auto)` and
/// `None` identically; the distinction survives the parse for the
/// report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontFamilyClass {
    Auto,
    Swiss,
    Roman,
    Modern,
    Script,
    Decorative,
}

/// The `w:pitch` of one fontTable declaration (ST_FontPitch): only
/// `Fixed` on a swiss voice changes the mapping (the mono posture,
/// Consolas on the bench).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FontPitch {
    Default,
    Fixed,
    Variable,
}

/// One `w:font` declaration of `word/fontTable.xml`: the family name
/// the runs ask for, with the voice the substitution reads.
#[derive(Debug, Clone, PartialEq)]
pub struct FontTableFont {
    /// The declared family name (`w:font/@w:name`).
    pub name: String,
    /// The `w:family` class; `None` when absent or unknown (the
    /// unknown value is inert, like every unmeasured attribute).
    pub family: Option<FontFamilyClass>,
    /// The `w:pitch`; `None` when absent or unknown.
    pub pitch: Option<FontPitch>,
    /// The `w:altName` (inert in every measured combination,
    /// carried for the report).
    pub alt_name: Option<String>,
}

impl FontTableFont {
    /// The folded key of the declaration (trim + lowercase, the same
    /// normalization R-10 par. 4.2 applies to family lookups).
    pub fn key(&self) -> String {
        self.name.trim().to_lowercase()
    }
}

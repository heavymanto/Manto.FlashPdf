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

//! The transparency report of the style resolution (I-03): the
//! anomalies tolerated while building the style tables (never
//! errors) and the cascade declarations the I-02 vocabulary does
//! not carry, counted (R-01 D9). Both are aggregated per document
//! and deduplicated per distinct variant, like the
//! `skipped_elements` pattern of I-02.

/// The outcome of the resolution for one document (I-03).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StyleReport {
    /// Tolerated anomalies: typed, no free-form strings.
    pub notes: Vec<StyleNote>,
    /// Cascade declarations the vocabulary does not represent,
    /// with their counts (R-01 D6/D9).
    pub dropped: Vec<DroppedProperty>,
}

/// One tolerated anomaly of the resolution (I-03, R-01 D2/D3/D7/D8).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StyleNote {
    /// A `w:pStyle`/`w:rStyle` pointing at a style that does not
    /// exist: resolved as if absent (default of the type), never
    /// an error (D2).
    UnknownStyleRef { style_id: String },
    /// A `w:basedOn` pointing at a style that does not exist: the
    /// chain stops there (D3).
    BasedOnMissing { style_id: String, parent: String },
    /// A `w:basedOn` cycle, truncated at the first repeated style
    /// (D3). `style_id` is the referenced leaf whose chain cycles.
    BasedOnCycle { style_id: String },
    /// Two defaults of the same style type: the first in document
    /// order wins (D3).
    DuplicateDefault { style_type: StyleType },
    /// Two styles sharing one id: the first in document order wins.
    DuplicateStyleId { style_id: String },
    /// A style reference used where the type does not fit: a
    /// `w:rStyle` toward a table or numbering style (ignored, D4),
    /// or a `w:pStyle` toward a non-paragraph style (used as if it
    /// were one, R-01 par. 5).
    WrongStyleType { style_id: String },
    /// A theme font reference whose theme slot is empty or whose
    /// theme part is missing: the slot stays undeclared (R-01
    /// par. 4.4).
    ThemeFontUnresolved { slot: ThemeSlot },
    /// A non-ascii font slot that resolves to a different typeface
    /// than the ascii slot (D5): the vocabulary carries only ascii,
    /// the divergence stays visible for the shaping work (T10).
    FontSlotDivergence { slot: ThemeSlot },
    /// A style color declared only through `w:themeColor`: no
    /// `w:val`, no color (D7).
    ColorThemeWithoutVal,
    /// A pBdr bottom color declared only through `w:themeColor`:
    /// no `w:val`, no color (I-02 amendment 12 Nov 2026, D7
    /// mirrored on the border).
    BorderColorThemeWithoutVal,
    /// A style underline declared as `none`: conflates with "not
    /// declared" (D8, `UnderlineStyle` has no off variant).
    UnderlineNone,
    /// The package has no `word/styles.xml`: the resolution works
    /// on direct properties only (I-03; extension ratified
    /// 9 Nov 2026).
    StylesPartMissing,
    /// The numbering-indent suppression of R-05 par. 4.6 (errata,
    /// 13 Nov 2026, T12f): `count` document paragraphs whose
    /// style-chain indent an effective numPr with numId 0 or
    /// undefined dropped (the direct indent survives). Counted at
    /// construction: `resolve_paragraph` never notes (I-03 Q1).
    NumberingIndentSuppressed { count: usize },
}

/// The type of a style, from `w:type` (I-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum StyleType {
    Paragraph,
    Character,
    Table,
    Numbering,
}

/// One font slot of `w:rFonts` as the report names it (I-03; the
/// ascii slot feeds `font_family`, D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ThemeSlot {
    Ascii,
    HAnsi,
    EastAsia,
    Cs,
}

/// One property the cascade declares and the resolution drops,
/// with the number of dropped declarations (R-01 D9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedProperty {
    pub property: Property,
    pub count: usize,
}

/// The dropped properties the report counts by name (I-03, R-01
/// D6/D9). `Other` carries the long tail of the Word dialect.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Property {
    /// `w:pBdr` sides other than the modeled `w:bottom` (I-02
    /// amendment, 11 Nov 2026: the bottom feeds the boundary step;
    /// the bar under titles is parsed, the other sides drop).
    ParagraphBorder,
    /// `w:outlineLvl`.
    OutlineLevel,
    // `KeepLines` left the enum on 18 Nov 2026 (T11b, I-02
    // amendment): it is modeled in the cascade now, no longer
    // dropped.
    /// `w:lang`.
    Language,
    /// `w:szCs`/`w:bCs`/`w:iCs` (D6).
    ComplexScriptVariant,
    /// Anything else, counted by element name.
    Other(String),
    // `Kerning` and `CharacterSpacing` left the enum on 13 Nov
    // 2026 (T12e, I-03 amendment): both are modeled in the cascade
    // now, no longer dropped.
}

impl StyleReport {
    /// Add one note, deduplicated per distinct variant (I-03
    /// extension: same note never appears twice).
    pub(crate) fn note(&mut self, note: StyleNote) {
        if !self.notes.contains(&note) {
            self.notes.push(note);
        }
    }

    /// Add `count` dropped declarations of one property.
    pub(crate) fn drop(&mut self, property: Property, count: usize) {
        if count == 0 {
            return;
        }
        if let Some(found) = self
            .dropped
            .iter_mut()
            .find(|dropped| dropped.property == property)
        {
            found.count += count;
        } else {
            self.dropped.push(DroppedProperty { property, count });
        }
    }
}

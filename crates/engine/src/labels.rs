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

//! The label race (T22g fix4, ratifica differita): the first-use
//! label table that decides which naked glyph uses re-anchor.
//!
//! Black-box law of the golden master (`TMP\t22\fix3\order.txt`,
//! `footer_ops.txt`, `stream_order5.txt`): the label of a glyph -
//! what its subset ToUnicode entry says - is the text of its FIRST
//! use in painting order, per face. When a page paints header, then
//! footer, then body on the SAME face, a footer cluster can define
//! the label ('à') and every later naked use of the same base glyph
//! ('a') mismatches: each one renders as a `/Span ActualText`
//! single glyph with a fresh Tm before and after it. The race
//! replicates the walk to produce the re-anchor set of
//! [`crate::align::place_line_reanchors`].
//!
//! Group uses (a `ccmp` decomposition base) note their cluster like
//! every first use but never join the set: fix3 spans every group
//! unconditionally (the label-matching footer cluster of
//! `footer_ops.txt` is spannated too - the mark has no ToUnicode
//! entry to extract from).

use std::collections::HashMap;

use crate::align::ComposedLine;

/// The first-use label table of one document: `(render font index,
/// glyph id) -> label`. Fed in painting order by [`LabelRace::refine`].
#[derive(Debug, Default)]
pub struct LabelRace {
    labels: HashMap<(usize, u16), String>,
}

impl LabelRace {
    /// An empty race: no face has met a use yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Notes the label of one glyph, first-wins: a label already
    /// noted is never overwritten (the subset code assignment of the
    /// reference keeps the first use).
    pub fn note(&mut self, font: usize, glyph: u16, text: &str) {
        self.labels
            .entry((font, glyph))
            .or_insert_with(|| text.to_string());
    }

    /// Walks one line's uses in order, noting every first use, and
    /// returns the re-anchor set: the glyph indices of the NAKED uses
    /// whose text differs from their face's label. `font_of`
    /// translates the line's run fonts into the race's key space -
    /// the identity on the document table, the cell remap on the
    /// merged table (T17e).
    pub fn refine(&mut self, line: &ComposedLine, font_of: impl Fn(usize) -> usize) -> Vec<usize> {
        let mut extra = Vec::new();
        for used in &line.uses {
            let Some(glyph) = line.glyphs.get(used.index) else {
                continue;
            };
            let Some(run) = line.runs.get(glyph.run) else {
                continue;
            };
            let key = (font_of(run.font), glyph.id);
            match self.labels.get(&key).cloned() {
                Some(label) => {
                    // A group's re-anchor is structural (fix3 spans
                    // every decomposition group): only naked uses
                    // join the set.
                    if label != used.text
                        && !line.actual.iter().any(|span| span.start == used.index)
                    {
                        extra.push(used.index);
                    }
                }
                None => {
                    // The first use defines the label and never
                    // re-anchors.
                    self.labels.insert(key, used.text.clone());
                }
            }
        }
        extra
    }
}

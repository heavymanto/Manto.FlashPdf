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

//! Text shaping and line breaking (I-05, task T10): real glyph
//! advances via rustybuzz, line breaking per rule R-03 (opportunities,
//! greedy on the rightmost eligible one, the hyphen-division
//! threshold, the emergency cut) and line metrics per rule R-02 (hhea
//! per run, max per metric on the line, the twip step between lines).
//!
//! The crate is pure computation on already-resolved inputs: `ShapeRun`
//! carries the text, the face bytes (I-04 `load`) and the body size; it
//! knows nothing about OOXML, pages (T11) or PDF emission (T12).

mod font_box;
mod hyphen;
mod lines;
mod metrics;
mod shape;
mod types;

pub use hyphen::{HyphenLanguage, HyphenMark, Hyphenation};
pub use lines::is_justified_east_asian;
pub use metrics::{
    auto_box_tw, boundary_advance_tw, cell_tail_lead_tw, grid_line_advance_tw, line_advance_tw,
};
pub use shape::{Shaper, glyph_scale, text_scale};
pub use types::{
    BreakKind, K_HYPHEN_DIVISION, K_JUSTIFY_COMPRESSION, K_JUSTIFY_ELLIPSIS_CLIFF,
    K_JUSTIFY_SPACE_WEIGHT, Line, LineMetrics, LineRule, ShapeRun, ShapedText, ShapingError,
    TailGlue,
};

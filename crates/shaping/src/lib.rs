// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Text shaping and line breaking (I-05, task T10): real glyph
//! advances via rustybuzz, line breaking per rule R-03 (opportunities,
//! greedy on the rightmost eligible one, the hyphen-division
//! threshold, the emergency cut) and line metrics per rule R-02 (hhea
//! per run, max per metric on the line, the twip step between lines).
//!
//! The crate is pure computation on already-resolved inputs: `ShapeRun`
//! carries the text, the face bytes (I-04 `load`) and the body size; it
//! knows nothing about OOXML, pages (T11) or PDF emission (T12).

mod lines;
mod metrics;
mod shape;
mod types;

pub use metrics::{boundary_advance_tw, line_advance_tw};
pub use shape::Shaper;
pub use types::{
    BreakKind, K_HYPHEN_DIVISION, Line, LineMetrics, LineRule, ShapeRun, ShapedText, ShapingError,
};

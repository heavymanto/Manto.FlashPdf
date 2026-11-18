// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! PDF writing: pages, text, embedded font subsets, document metadata
//! from `core.xml` (interface I-07, ratified 11 Nov 2026).
//!
//! The crate is a pure placer: the composition (CLI) has already
//! decided alignment, justification and spacing - `render` receives
//! final placed geometry in twips and glyph data, and turns it into
//! deterministic PDF bytes (no dates, no clocks, fixed object
//! numbering; ADR-0007: pdf-writer + subsetter).
//!
//! Emission dialect: every glyph carries its own absolute text
//! matrix (`Tm`), so the stream needs no kerning adjustments; fonts
//! embed as Type0/CID Identity-H subsets with a ToUnicode CMap that
//! is always present; the underline law of I-07 Q6 paints one stroke
//! per underlined run, outside the text objects. R-06: every number
//! is rounded to four decimals, half away from zero, before it
//! reaches the writer. No compression in T12 (declared gap).
//!
//! Implemented in T12.

mod merge;
mod numbers;
mod render;
mod types;
mod underline;

pub use merge::merge;
pub use render::render;
pub use types::{
    ActualTextSpan, Color, Metadata, PdfOutError, PlacedGlyph, PlacedRun, PostUnderline,
    RenderDocument, RenderFill, RenderFont, RenderImage, RenderImageXObject, RenderLine,
    RenderPage, RenderRule, RenderTable, RenderTableStroke, RenderTableVertical, RenderTextbox,
    UnderlineGeometry, WinBox,
};
pub use underline::underline_geometry;

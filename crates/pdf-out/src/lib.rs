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

mod font_box;
mod merge;
mod numbers;
mod pdf_form;
mod render;
mod revision;
mod types;
mod underline;

pub use merge::merge;
pub use pdf_form::validate_pdf_form;
pub use render::render;
pub use types::{
    ActualTextSpan, Color, DashCap, ImageCrop, MathGraft, Metadata, PdfOutError, PlacedGlyph,
    PlacedRun, PostUnderline, RenderChangeBar, RenderCheckBox, RenderDocument, RenderFill,
    RenderFont, RenderFrameStroke, RenderFreeform, RenderImage, RenderImagePixels,
    RenderImageXObject, RenderLine, RenderMath, RenderMathAtom, RenderMathBar, RenderPage,
    RenderPageFrame, RenderRule, RenderTable, RenderTableStroke, RenderTableVertical,
    RenderTextbox, RevisionMark, RevisionMarkKind, StrokeDash, SyntheticStyle, UnderlineGeometry,
    WinBox,
};
pub use underline::underline_geometry;

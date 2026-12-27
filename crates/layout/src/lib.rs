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

//! Document layout: from the broken lines to the pages (I-06,
//! task T11). `paginate` places the composed document - section
//! geometry (R-12 D1), paragraphs with resolved properties (R-04)
//! and broken lines with their R-02 metrics (I-05) - onto pages
//! applying the paragraph rhythm (R-04, the section 4.1 errata
//! boundary included) and the page-break laws (R-12): the fit
//! test, the suppressed `before` at a page top, widows and
//! orphans, keepNext/keepLines, hard and section breaks.
//!
//! Pure computation on already-composed input: no OOXML, no I/O,
//! no fonts - T12 renders the placed boxes.

mod document;
mod error;
mod page;
mod table;

pub use document::{
    AnchoredImage, BoxSides, Document, FramePosition, Freeform, HfVariantClamps, LineFlow,
    LineNoteRef, NoteFlow, Notes, ParagraphFlow, SAME_LINE, SectionFrame, Textbox, VmlLineBarrier,
    paginate,
};
pub use error::LayoutError;
pub use page::{Box, Page, PageCellLine, PageLine, PageRule, PageTable, PageTableRow};
pub use table::{
    CellBlock, CellParagraphFlow, FlowBlock, NestedGeometry, TableCellFlow, TableFlow,
    TableRowFlow, TopFloat,
};

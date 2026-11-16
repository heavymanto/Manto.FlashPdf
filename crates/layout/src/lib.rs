// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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
    AnchoredImage, Document, LineFlow, LineNoteRef, NoteFlow, Notes, ParagraphFlow, SectionFrame,
    Textbox, paginate,
};
pub use error::LayoutError;
pub use page::{Box, Page, PageCellLine, PageLine, PageRule, PageTable, PageTableRow};
pub use table::{
    CellBlock, CellParagraphFlow, FlowBlock, NestedGeometry, TableCellFlow, TableFlow, TableRowFlow,
};

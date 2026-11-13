// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The table flow types (I-06 amendment, task T17d): a composed table
//! as the paginator reads it - the T17c cell composition reshaped
//! into pure geometry. No glyphs, no fonts, no fills: those stay with
//! the engine until the T17e render. The cell line boxes are
//! table-relative (the T17c shape: column start + the cell margin),
//! so the flow carries no absolute position.

use docx_model::BorderBottom;
use shaping::LineRule;

use crate::document::LineFlow;

/// One block of the document flow (I-06 amendment, T17d): a
/// paragraph or a table, in document order. An empty `blocks` list
/// reads the paragraphs in vector order - the pre-T17d convention.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlowBlock {
    /// Index into `Document::paragraphs`.
    Paragraph(usize),
    /// Index into `Document::tables`.
    Table(usize),
}

/// One composed table in the layout input (I-06 amendment, T17d):
/// the declared grid, the border thickness the vertical laws read and
/// the cell paragraphs with their broken lines. A `vMerge` continue
/// cell carries no paragraphs (law L5, the T17c shape).
#[derive(Debug, Clone)]
pub struct TableFlow {
    /// Section the table belongs to (R-12 D1).
    pub section: usize,
    /// The border thickness in twips the vertical laws read (the
    /// ratified vocabulary: single sz=4 -> 10 tw on every side; a
    /// differentiated border set is a declared gap).
    pub border_tw: i32,
    /// The table's left edge relative to the section's text left
    /// (the production law L1: `tblInd` minus the 108 tw cell
    /// margin, so the border sits left of the text while the cell
    /// text aligns back to the column).
    pub left_offset_tw: i32,
    /// The declared column grid (`w:gridCol`), verbatim, in twips.
    pub grid: Vec<i32>,
    /// Rows, top to bottom.
    pub rows: Vec<TableRowFlow>,
}

/// One table row (I-06 amendment, T17d): its cells. The row height is
/// not carried - the paginator recomputes it from the placed lines
/// (the engine's `height_tw` stays with the T17c composition, a
/// declared duplication like `round_twips`).
#[derive(Debug, Clone)]
pub struct TableRowFlow {
    /// Cells, left to right.
    pub cells: Vec<TableCellFlow>,
}

/// One table cell (I-06 amendment, T17d): its composed paragraphs. A
/// `vMerge` continue cell has none.
#[derive(Debug, Clone)]
pub struct TableCellFlow {
    /// The cell's paragraphs, top to bottom.
    pub paragraphs: Vec<CellParagraphFlow>,
}

/// One cell paragraph (I-06 amendment, T17d): the resolved R-04
/// properties plus its broken lines - the cell twin of
/// `ParagraphFlow`, without the page-break and keep machinery (the
/// L4 split law has no widow or keep rules inside cells).
#[derive(Debug, Clone)]
pub struct CellParagraphFlow {
    /// Line spacing rule of the paragraph (R-02, resolved through the
    /// table style underlay).
    pub line_rule: LineRule,
    /// `w:spacing w:before` in twips (resolved, R-04).
    pub spacing_before_tw: i32,
    /// `w:spacing w:after` in twips (resolved, R-04).
    pub spacing_after_tw: i32,
    /// The paragraph bottom border (R-04 section 4.1 errata).
    pub border_bottom: Option<BorderBottom>,
    /// The broken lines, in order, with table-relative boxes. Never
    /// empty: the composition synthesizes one line for an empty
    /// paragraph (R-04 D3).
    pub lines: Vec<LineFlow>,
}

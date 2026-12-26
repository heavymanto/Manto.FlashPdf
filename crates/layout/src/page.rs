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

//! The pagination output (I-06): pages, placed lines and the
//! pBdr bottom rules.

use crate::document::{AnchoredImage, Freeform, Textbox};
use docx_model::Color;

/// A produced page (I-06): 0-based index, the section whose
/// geometry it follows and the placed lines, in reading order.
/// Pages only materialize with content - a document that ends on
/// a page break has no trailing empty page.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// Dense 0-based index: the n-th produced page has index n.
    pub index: usize,
    /// Section the page belongs to (R-12 D1).
    pub section: usize,
    /// The placed lines, top to bottom.
    pub lines: Vec<PageLine>,
    /// The pBdr bottom rules of the page (I-06 amendment,
    /// 12 Nov 2026): one per bordered paragraph that ends here,
    /// in reading order. Pure output: never concurs to the fit.
    pub rules: Vec<PageRule>,
    /// The paragraph fills of the page (law L-PARASHD, R-26), in
    /// reading order: the band `top_tw .. top_tw + thickness_tw`,
    /// painted under the text. Pure output, like the rules.
    pub fills: Vec<PageRule>,
    /// The placed table rows of the page (I-06 amendment, T17d),
    /// grouped per table in reading order. The strokes themselves
    /// are T17e render output: this carries only the geometry
    /// that founds them.
    pub tables: Vec<PageTable>,
    /// The footnote lines of the page (I-06 amendment, T21b,
    /// laws L1/L2): the notes the page's surviving references
    /// bring, laid as a bottom-anchored stack - the last line's
    /// content bottom sits on the effective area bottom. Pure
    /// output: the stack never re-enters the fit (the floor of
    /// the lacuna 1 law is computed at placement time, before).
    pub footnotes: Vec<PageLine>,
    /// The footnote separators (T21b laws L3/L4; the T31j
    /// amendment, ratifica differita): one per NOTING COLUMN - in a
    /// multi-column section each column that carries references
    /// anchors its own note stack at its own bottom with its own
    /// separator. Single-column pages carry at most one.
    pub footnote_separators: Vec<PageRule>,
    /// The endnote lines of the page (I-06 amendment, T21b, law
    /// L7): the endnote area in flow after the last body block,
    /// possibly split across pages.
    pub endnotes: Vec<PageLine>,
    /// The endnote separator (I-06 amendment, T21b, laws L3/L4):
    /// carried only by the page where the endnote area opens.
    pub endnote_separator: Option<PageRule>,
    /// Anchored (floating) images from `wp:anchor` + `wrapNone`
    /// (T22d): absolute position already resolved by the paginator.
    /// Pure output: never concurs to the fit.
    pub anchored_images: Vec<AnchoredImage>,
    /// VML textboxes on this page (T22e): absolute position,
    /// background fill, optional border stroke, and text content.
    pub textboxes: Vec<Textbox>,
    /// The painted VML freeforms on this page (G3, lotto 30, law
    /// L-VMFREEFORM): absolute position already resolved by the
    /// paginator (the textbox twin law). Pure output: never
    /// concurs to the fit.
    pub freeforms: Vec<Freeform>,
}

/// The rows of one table placed on a page (I-06 amendment, T17d):
/// the table index, the absolute left edge of its border and the
/// row fragments, top to bottom. A table split across pages opens
/// one entry per page.
#[derive(Debug, Clone, PartialEq)]
pub struct PageTable {
    /// Index into `Document::tables`.
    pub table: usize,
    /// Left edge of the table border in page coordinates:
    /// `text_left + left_offset_tw`.
    pub left_tw: i32,
    /// The row fragments placed on this page, top to bottom.
    pub rows: Vec<PageTableRow>,
    /// The right clip of a nested table fragment (I-06 amendment,
    /// T22b law LN2): everything the declared grid pushes beyond
    /// the host cell's right border edge is not rendered. `None`
    /// on a top-level table (the page is the only bound).
    pub clip_right_tw: Option<i32>,
}

/// One table row (or row fragment) placed on a page (I-06
/// amendment, T17d): its boundary, its height and its placed cell
/// lines.
#[derive(Debug, Clone, PartialEq)]
pub struct PageTableRow {
    /// Index into `TableFlow::rows`.
    pub row: usize,
    /// The top boundary b_k: the outer edge of the top stroke -
    /// the previous row's content bottom, the incoming anchor, or
    /// the page top.
    pub top_tw: i32,
    /// The fragment height: content bottom minus the boundary
    /// (`bt` plus the placed content).
    pub height_tw: i32,
    /// The placed cell lines, in placement order (cells left to
    /// right, lines top to bottom).
    pub lines: Vec<PageCellLine>,
    /// The row continues on a following page (L4: line-granular
    /// split).
    pub split: bool,
    /// The fragment follows the same table on a previous page
    /// (a re-opened row or a whole-moved row).
    pub continuation: bool,
}

/// One cell line placed on a page (I-06 amendment, T17d): the
/// reference into the cell's paragraphs, its baseline and its
/// rendering box in page coordinates.
#[derive(Debug, Clone, PartialEq)]
pub struct PageCellLine {
    /// Index of the cell in `TableRowFlow::cells`.
    pub cell: usize,
    /// Index of the paragraph in `TableCellFlow::paragraphs`.
    pub paragraph: usize,
    /// Index of the line in `CellParagraphFlow::lines`.
    pub line: usize,
    /// Baseline in twips, absolute in the page.
    pub baseline_tw: i32,
    /// The rendering box: `x0` from the table left plus the
    /// table-relative line box, `y` from the effective metrics
    /// around the baseline.
    pub box_tw: Box,
    /// L-VMERGE-PAGES (R-18): the row of `TableFlow::rows` that owns
    /// the line when it is not the fragment's own - the text of a
    /// merged cell beside a later row of its region.
    pub host_row: Option<usize>,
}

impl PageTableRow {
    /// The row of `TableFlow::rows` that owns one of the placed lines.
    #[must_use]
    pub fn owner(&self, line: &PageCellLine) -> usize {
        line.host_row.unwrap_or(self.row)
    }
}

/// One pBdr bottom rule on a page (I-06 amendment, 12 Nov 2026):
/// the ratified drawing law (probe `TMP\t12c\passo0\rule-law.txt`)
/// resolved to pure geometry, in page coordinates measured from
/// the page top like `baseline_tw`. The top edge is the baseline
/// of the last line of the bordered paragraph plus its effective
/// descent plus `w:space` (the ratified law reads "baseline minus
/// D_eff minus space" in PDF y-up coordinates); the thickness is
/// `w:sz / 8` points extending downward.
#[derive(Debug, Clone, PartialEq)]
pub struct PageRule {
    /// Left edge of the rule, in twips (the paragraph box).
    pub x0_tw: i32,
    /// Right edge of the rule, in twips.
    pub x1_tw: i32,
    /// Top edge of the stroke, in twips from the page top.
    pub top_tw: i32,
    /// Stroke thickness in twips (`w:sz / 8` points).
    pub thickness_tw: i32,
    /// Stroke color; `None` is the Word default (black).
    pub color: Option<Color>,
}

/// A line placed on a page (I-06): the reference to the composed
/// line, its baseline and its rendering box.
#[derive(Debug, Clone, PartialEq)]
pub struct PageLine {
    /// Index of the paragraph in `Document::paragraphs`.
    pub paragraph: usize,
    /// Index of the line in `ParagraphFlow::lines`.
    pub line: usize,
    /// Baseline in twips, absolute in the page (R-04 D4 /
    /// R-12 D2-D3).
    pub baseline_tw: i32,
    /// The rendering box: everything T12 needs to place the line
    /// without recomputing geometry.
    pub box_tw: Box,
}

/// A line box in twips (I-06): x from the R-05 thread of the
/// line, y from the R-02 metrics around the baseline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Box {
    /// Left edge of the line box in page coordinates.
    pub x0_tw: i32,
    /// Top edge: one ascent above the baseline.
    pub y0_tw: i32,
    /// Width of the line box (the R-05 thread the line was
    /// broken to).
    pub width_tw: i32,
    /// Vertical extent: ascent plus descent of the line.
    pub height_tw: i32,
}

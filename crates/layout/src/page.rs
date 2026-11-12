// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The pagination output (I-06): pages, placed lines and the
//! pBdr bottom rules.

use docx_model::Color;

/// A produced page (I-06): 0-based index, the section whose
/// geometry it follows and the placed lines, in reading order.
/// Pages only materialize with content - a document that ends on
/// a page break has no trailing empty page.
#[derive(Debug, Clone, PartialEq, Eq)]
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
}

/// One pBdr bottom rule on a page (I-06 amendment, 12 Nov 2026):
/// the ratified drawing law (probe `TMP\t12c\passo0\rule-law.txt`)
/// resolved to pure geometry, in page coordinates measured from
/// the page top like `baseline_tw`. The top edge is the baseline
/// of the last line of the bordered paragraph plus its effective
/// descent plus `w:space` (the ratified law reads "baseline minus
/// D_eff minus space" in PDF y-up coordinates); the thickness is
/// `w:sz / 8` points extending downward.
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, PartialEq, Eq)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

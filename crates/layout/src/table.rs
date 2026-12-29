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
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// The border thickness of the table's bottom band (T28j law
    /// L3, T28k unchanged): the `bottom` border - the exit pile
    /// reads it.
    pub border_bottom_tw: i32,
    /// The table's left edge relative to the section's text left
    /// (T28k law L7): `tblInd` minus the FIRST cell's left margin,
    /// computed by the engine's composition. A nested table reads
    /// its `NestedGeometry` instead - this field is not consulted.
    pub left_offset_tw: i32,
    /// The declared column grid (`w:gridCol`), verbatim, in twips.
    pub grid: Vec<i32>,
    /// Rows, top to bottom.
    pub rows: Vec<TableRowFlow>,
    /// The host geometry when this table is nested inside a cell
    /// (I-06 amendment, T22b): `None` on a top-level table.
    pub nested: Option<NestedGeometry>,
    /// The vertical offset of a NESTED FLOATING table (I-06
    /// amendment, T28h laws L1/L2): `Some(tblpY)` anchors the box
    /// top at the host row's content top plus the offset - the
    /// in-flow LN3 boundary does not apply. `None` on every other
    /// table (the placement branch reads it).
    pub floating_y_tw: Option<i32>,
    /// The TOP-LEVEL floating placement (I-06 amendment, T28x-f
    /// laws TF1/TF2): `Some` renders the table at the ordinary
    /// in-flow position plus the declared offsets, and the flow
    /// after it ignores its footprint (law TF3 - the trailing
    /// paragraphs anchor where they would without the table, the
    /// letter 013749590's five empty marks under its float).
    /// `None` on every in-flow and nested table. G3 L-PGFLOAT: the
    /// struct carries the anchor frames the offsets read.
    pub top_float: Option<TopFloat>,
    /// The top filetto the table's OPENING row consumes (G3 law
    /// L-ENTRY-BT, `TMP\g3\wt-entrybt\` - the `wt-vline-anchor`
    /// discovery refined by the p5/p6 probes): the row-0 cells'
    /// effective top max - a declared cell top pushes its own
    /// thickness (a `nil` declaration pushes nothing), an ABSENT
    /// cell top inherits the table's top side and pushes THAT. The
    /// table-side top border alone never consumes vertical room in
    /// LibreOffice (the p1 sweep: cells nil, top sz 0..32, the LO
    /// row and the following paragraph never move; the p6c razor:
    /// cells sz-8 under a table-side sz-32 push 1 pt in LO - the
    /// cells' own - while the aggregate read 4 pt). The content
    /// anchor, the declared box and the vAlign centering of the
    /// table's GENUINE opening read THIS term; the interior rows
    /// keep the boundary `border_top_tw` (the p2 sweep: the insideH
    /// anchor is identical in both engines), and the reopened
    /// fragments / resumed row-0 splits / repeated header copies
    /// keep the aggregate too (declared lacunae - unmeasured, zero
    /// census instances). The render is unchanged: the drawn
    /// filetto stays the aggregate. Fed by the engine from the
    /// row-0 cells' resolved tops; equals `border_top_tw` of row 0
    /// whenever a row-0 cell is absent or declares at least the
    /// table side (the whole certified corpus, the laundered
    /// campaign and the DOCK-ADV acts - the census
    /// `TMP\g3\wt-entrybt\census-run-raw.txt`).
    pub entry_bt_tw: i32,
}

/// The TOP-LEVEL floating offsets and their anchor frames (T28x-f
/// laws TF1/TF2; G3 law L-PGFLOAT): the declared `tblpX`/`tblpY`
/// plus which origin each axis reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TopFloat {
    /// The horizontal offset (`w:tblpX`, twips).
    pub x_tw: i32,
    /// The vertical offset (`w:tblpY`, twips).
    pub y_tw: i32,
    /// G3 L-PGFLOAT (`horzAnchor="page"`): the X offset reads the
    /// PAGE EDGE - the border lands at `tblpX + left_offset`
    /// instead of `column_left + left_offset + tblpX` (the
    /// L2-042/L2-052 goldens: the border box at `tblpX - cellMar`
    /// from the page edge, the first cell text at `tblpX`).
    pub x_page: bool,
    /// G3 L-PGFLOAT (`vertAnchor="page"`): the Y offset reads the
    /// PAGE TOP - the opening boundary anchors at `tblpY` (page
    /// absolute) instead of the in-flow boundary plus `tblpY` (the
    /// L2-042 golden portrait, tblpY 3421 -> first rule at 171.35
    /// pt; the L4-141 golden landscape, tblpY 1659 -> 83.0 pt).
    /// Continuation pages keep the ordinary area-top anchor.
    pub y_page: bool,
    /// The height of the page the float's section lives on, twips
    /// (G3 law L-ROWFIT-BOTTOM, `TMP\g3\rowfit-bottom\`): a
    /// page-anchored float's rows fit against the BODY AREA
    /// TRANSLATED to the `tblpY` anchor - `clamp(tblpY + body,
    /// area_bottom, page_height)` - so the limit both extends below
    /// the text bottom (into the bottom margin, the L2-042 golden
    /// keeping four rows past 770 pt) and caps at the page bottom
    /// (the capA/capB probes: never past the physical page). Fed by
    /// the engine from the section's `w:pgSz`; read only on the
    /// `y_page` GENUINE opening - a continuation fragment anchors
    /// at the plain area top and keeps the ordinary bottom. Zero keeps
    /// the table within the text (mode 15, law L-FLOATDEPTH).
    pub page_height_tw: i32,
    /// Additive I-06/I-07 amendment (L-FIX-173-C): the width the float
    /// takes when it INHERITS its successor's `tblW` (an absent
    /// `horzAnchor` floating table whose bar the golden draws at the
    /// next table's width). `None` keeps the table's own width.
    pub width_tw: Option<i32>,
    /// The room a table behind it keeps on its right (`w:rightFromText`,
    /// law L-FLOATTBL). `None`: such a table ignores the float.
    pub table_gap_tw: Option<i32>,
    /// The room the text keeps below it (`w:bottomFromText`, law
    /// L-FLOATEXIT).
    pub bottom_gap_tw: i32,
}

/// The host geometry of a nested table (I-06 amendment, T22b, laws
/// LN1/LN2): how the placement of a nested table reads against its
/// HOST's left border edge. A top-level table places against the
/// section's text left instead and carries none.
#[derive(Debug, Clone)]
pub struct NestedGeometry {
    /// The nested table's left border edge relative to the host's
    /// left border edge (LN1: the host cell's content-box left,
    /// `X_start + 108`, shifted by the nested table's own indent).
    pub left_rel_tw: i32,
    /// The render clip, relative to the host's left border edge
    /// (LN2: the host cell's right border edge, `X_end + bt`):
    /// everything the declared grid pushes beyond it is not
    /// rendered.
    pub clip_rel_tw: i32,
}

/// One table row (I-06 amendment, T17d): its cells. The row height is
/// not carried - the paginator recomputes it from the placed lines
/// (the engine's `height_tw` stays with the T17c composition, a
/// declared duplication like `round_twips`). T28c: the declared row
/// height (`w:trHeight`) and the header flag (`w:tblHeader`) travel
/// here for the vertical laws L1-L6.
#[derive(Debug, Clone)]
pub struct TableRowFlow {
    /// Cells, left to right.
    pub cells: Vec<TableCellFlow>,
    /// Declared row height (T28c laws L1-L4); `None` = content
    /// height only.
    pub tr_height: Option<docx_model::TrHeight>,
    /// Header-row flag (T28c laws L5/L6): the leading run from row 0
    /// repeats at the top of every continuation page.
    pub tbl_header: bool,
    /// `w:cantSplit` (L-ATSPLIT, G3 verbale section A, probe
    /// m4cantsp): the row never splits at a page boundary - it
    /// moves whole to the next page (the atomicity law condition
    /// 1; `exact` is condition 2, the no-line-fits progress rule
    /// is condition 3, the all-content-fits floor is condition 4).
    pub cant_split: bool,
    /// The row stays with the next one (law L-ROWCHAIN, R-23): the
    /// first paragraph of its first cell carries `w:keepNext`. The
    /// row never splits and sits on the page where the row behind it
    /// starts.
    pub keep_with_next: bool,
    /// The row's top filetto (T28k laws L3/L4): the max of the
    /// table side the row faces and the row's resolved cell tops -
    /// the box, the anchors and the fit all read it.
    pub border_top_tw: i32,
    /// G3 (law L-ENTRY-BT-BIS, `TMP\g3\wt-entrybtbis\` - the FLOAT-Y
    /// lotto 23 follow-up): the max over columns of the row's
    /// shared-edge conflicts ALONE - each side the cell's effective
    /// border (a declared side verbatim with `nil` suppressing to 0,
    /// an absent side inheriting the boundary side the row faces),
    /// `stronger` resolving the pair. The INTERIOR advance consumes
    /// this quantity: the style's insideH enters only through the
    /// per-column inheritance, never as the unconditional seed the
    /// aggregate `border_top_tw` carries (the L4-169 float: the
    /// cells declare sz2 under an insideH sz4 - LibreOffice consumes
    /// 5, the aggregate reads 10). Equals `border_top_tw` whenever
    /// every cell side is absent (the certified corpus, byte-immune)
    /// or the declared sides are at least as thick as the side (the
    /// synprobe thick parity). The row-0 value equals the table's
    /// `entry_bt_tw` (the resolved cell tops max) but the GENUINE
    /// opening keeps reading the table-level field (ENTRY-BT); the
    /// reopened fragments, the resumed splits and the header copies
    /// keep the aggregate (declared lacunae, the ENTRY-BT
    /// precedent).
    pub cells_top_tw: i32,
    /// G3 (law L-ENTRY-BT-BIS, second seat): the max over columns
    /// of the row's cells' OWN effective top borders - the
    /// conflict-less, seed-less twin of `own_border_top_tw` (a
    /// declared side verbatim with `nil` suppressing, an absent side
    /// inheriting the boundary side the row faces). The INTERIOR
    /// atLeast declared box's own term - `own + m_top + max(stack,
    /// H) + m_bot` - reads this quantity (the L4-169 residual after
    /// the anchor fix: the seeded own inflated every box below the
    /// first row by the side-minus-conflict gap; the synprobe
    /// atLeast matrix: the pitch is `own + H + delta-bt`, LO 28.60
    /// needs the cells' 5). Equals `own_border_top_tw` whenever
    /// every cell side is absent or at least as thick as the side
    /// (the corpus, byte-immune).
    pub cells_own_top_tw: i32,
    /// The row's OWN top filetto (L-EMPTYROW-H, G3): the same
    /// resolution WITHOUT the shared-edge conflict with the row
    /// above's bottoms (a `nil` own top is 0). The atLeast declared
    /// box reads THIS term - `own + m_top + max(stack, H) + m_bot` -
    /// while the content anchor and the natural pitch keep the
    /// boundary `border_top_tw` (the f01/f10 sonda word deltas).
    /// Equals `border_top_tw` on every symmetric fixture (the T28c
    /// reconciliation).
    pub own_border_top_tw: i32,
    /// The row's effective bottom band (T28s-bis stadio 2b): the
    /// max of the table side the row faces and the cells' direct
    /// `w:tcBorders` bottoms. The table-exit step of a following
    /// paragraph reserves THIS band for the departing table (the
    /// ancestors of a nested departure keep the table-level pile -
    /// declared, zero measured instances).
    pub border_bottom_tw: i32,
    /// G3 (law L-FLOAT-Y-ENTRY, `TMP\g3\wt-floaty\` - the ENTRY-BT
    /// lotto 22 unmasking on L4-169): the max of the row's cells'
    /// EFFECTIVE bottom borders alone - a declared side carries
    /// verbatim (`nil` suppresses to 0), an absent side inherits the
    /// boundary the row faces. The OPENING boundary of a top-level
    /// float departing from this row's table consumes this band
    /// (under `tblpY`); the aggregate `border_bottom_tw` above is
    /// seeded with the table side and would read 10 on the L4-169
    /// `nil`+`nil` mutation where LibreOffice reads 0. The measured
    /// matrix: cells sz2+sz4 -> 10, nil+sz4 -> 10, sz2+nil -> 5,
    /// nil+nil -> 0, absent+absent -> the inherited side, sz8+sz8
    /// -> 20 (`band-test.txt`, `pbabsent.py`).
    pub cells_bottom_tw: i32,
    /// The row's aggregated top margin (T28k law L6): the content
    /// anchor sits one margin below the filetto.
    pub margin_top_tw: i32,
    /// The row's aggregated bottom margin (T28k law L6): the row's
    /// content bottom includes it.
    pub margin_bottom_tw: i32,
    /// Whether the row contains a cell with NO text (every paragraph of
    /// the cell empty). Law L-EMPTYSPLIT (R-32): such a row moves whole
    /// while the first mark of that cell, with its own spacing, does not
    /// fit; a cell a vertical merge covers does not count.
    pub has_empty_cell: bool,
    /// L-TBLROW-112: the largest footprint (posOffsetV + extent, tw)
    /// of the row's margin-relative anchors placed in its cells. An
    /// `atLeast` row measures at least this (the anchor's box is
    /// carried by the row); `None` when the row holds none.
    pub anchor_footprint_tw: Option<i32>,
}

/// One table cell (I-06 amendment, T17d): its composed paragraphs. A
/// `vMerge` continue cell has none.
#[derive(Debug, Clone)]
pub struct TableCellFlow {
    /// The cell's paragraphs, top to bottom.
    pub paragraphs: Vec<CellParagraphFlow>,
    /// The cell's blocks in document order (I-06 amendment, T22b):
    /// paragraphs and nested tables, interleaved. Empty reads the
    /// paragraphs in vector order - the pre-T22b convention.
    pub blocks: Vec<CellBlock>,
    /// The cell's vertical alignment (I-06 amendment, T28f): how
    /// the content stack sits in the row's content box when the
    /// completed row is taller (laws VF1/VF2; a cell hosting a
    /// table never centers, VF3).
    pub v_align: docx_model::VAlign,
    /// C3c (G3, law L-VMERGE-VALIGN): the cell is a `vMerge`
    /// RESTART whose region continues below this row - the row-scope
    /// `apply_valign` must NOT shift it (the assembly re-centers the
    /// content on the whole region, the L2-054 measured law). False
    /// everywhere else: a continue cell has no content, a plain cell
    /// or a region-less restart keeps the T28f reading.
    pub vmerge_host: bool,
    /// L-VMERGE-PAGES (R-18): how many rows below this one the merged
    /// region of a `vmerge_host` covers. Zero keeps the cell's text
    /// inside its own row.
    pub vmerge_rows: usize,
    /// Whether the cell holds paragraph marks only (L-EMPTYSPLIT, R-32).
    pub blank: bool,
    /// Whether an empty paragraph opens the cell and others follow it
    /// (L-EMPTYHEAD, R-32).
    pub opens_blank: bool,
}

/// One block of a cell's content (I-06 amendment, T22b): a
/// paragraph or a nested table, in document order. A nested table
/// is interned into `Document::tables` like a top-level one and
/// never enters `Document::blocks` - the paginator reaches it only
/// through the host cell's walk.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CellBlock {
    /// Index into `TableCellFlow::paragraphs`.
    Paragraph(usize),
    /// Index into `Document::tables`.
    Table(usize),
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
    /// C3c (G3, law L-INKSTACK, `TMP\g3\verbale-c3c-l3072.md`): the
    /// vertAlign runs' raised ink poking ABOVE the line box top -
    /// the vAlign-center stack grows by it (the L3-072 dagger: a
    /// sz-less superscript inheriting a bigger size than the
    /// ambient; the probe measured the 2.66 pt exceed and the 1.6 pt
    /// centering shift). Zero on every ordinary paragraph (T12d: the
    /// line METRICS stay untouched - only the centering stack reads
    /// the exceed).
    pub ink_exceed_tw: i32,
    /// `w:widowControl` resolved: on unless explicitly turned off. Only
    /// the cells of a floating table read it (L-FLOATWIDOW, R-32).
    pub widow_control: bool,
    /// The broken lines, in order, with table-relative boxes. Never
    /// empty: the composition synthesizes one line for an empty
    /// paragraph (R-04 D3).
    pub lines: Vec<LineFlow>,
    /// L-NOTETBL (G3, family D5 of `TMP\g3\diag-d2\verbale.md`, the
    /// declared T21b lacuna closed): the footnote flows each line
    /// carries, index-aligned with `lines` (usually empty). The flow
    /// index points into `Notes::footnotes` - the same space the body
    /// `LineNoteRef`s use - so the note renders in the bottom-anchored
    /// area of the page whose placed cell line carries the reference.
    pub note_flows: Vec<Vec<usize>>,
    /// G3 (laws L-EXIT-bis + L-TBLROW-STACK-bis, I-06 amendment): the
    /// single this paragraph's `auto N > 240` TRAILING LEAD reads -
    /// `trunc((N - 240)/240 * this)` - the standard-metrics single
    /// (2355/2048 em, the Liberation-Serif signature) at the
    /// paragraph's STYLE-CHAIN size, fed by the engine from the
    /// styleless-run cascade against the paragraph's own `w:pStyle`
    /// chain (docDefaults + the style chain + the default character
    /// style; the L-DEF-11 fallback, ELEVEN points, the S seat's own
    /// measured constant, NOT the 10 pt render default of `ldef_size`,
    /// applies when no `w:sz` survives). The probe matrices: the lead
    /// is font-free (every declared font mutation is inert) and reads
    /// the CHAIN's size, never the runs' direct size and never a
    /// document-level default (the L4-082 regression: TableHeader
    /// sz24 cells over an 11 pt default read 276, not 253; the
    /// L2-051 regression: a sz-less cascade reads 253, not the 10 pt
    /// 230). The row-height seat, the vAlign stack, the table exit
    /// and the row slack all read THIS value.
    pub lead_single_tw: i32,
    /// L-CELL-CONTEXT: the paragraph's own `contextualSpacing` flag
    /// and its style id - the same-style AND gate of the boundary
    /// suppression (the cell twin of the body's T16a rule).
    pub contextual_spacing: bool,
    pub style_id: Option<String>,
}

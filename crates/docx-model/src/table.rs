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

//! Table vocabulary (I-02): the structure is parsed here (T17a,
//! campaign "50 uguali"); table *rendering* arrives with T17e and
//! is reported via `Feature::Table` in the meantime for everything
//! outside the measured vocabulary.

use crate::document::Block;
use crate::run::Color;
use mantoconvert_units::Twips;

/// A table: declared column grid and rows of cells (I-02).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Table {
    /// Declared column widths, in order.
    pub grid: Vec<Twips>,
    /// Rows, top to bottom.
    pub rows: Vec<TableRow>,
    /// The table style reference (`w:tblStyle`), verbatim:
    /// resolution belongs to `docx-styles` (I-03, T17b).
    pub style_id: Option<String>,
    /// Table-level formatting (R-08).
    pub props: TableProps,
}

/// One table row (I-02).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableRow {
    pub cells: Vec<TableCell>,
    /// Row height declaration (`w:trHeight`, T28c laws L1-L4);
    /// `None` = the row is content-height only.
    pub tr_height: Option<TrHeight>,
    /// Header-row flag (`w:tblHeader`, T28c laws L5/L6): the rows of
    /// the leading run that starts at row 0 repeat at the top of
    /// every continuation page of the table.
    pub tbl_header: bool,
    /// `w:cantSplit` (L-ATSPLIT, G3 verbale section A, probe
    /// m4cantsp): the row never splits at a page boundary - it
    /// moves whole. ST_OnOff like `tbl_header`.
    pub cant_split: bool,
}

/// A declared row height (`w:trHeight`, I-02 amendment T28c).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrHeight {
    /// Declared height in twips (`w:val`).
    pub val: Twips,
    /// How the value applies (`w:hRule`); absent means `AtLeast`
    /// (law L7).
    pub rule: HeightRule,
}

/// How a declared row height applies (T28c passo 0, laws L1-L3/L7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HeightRule {
    /// Minimum height of the row's content area: the content bottom
    /// is `b + bt + max(stack, H)` (law L1); below the stack it is a
    /// no-op (law L2). The ECMA-376 default when `w:hRule` is
    /// absent (law L7).
    #[default]
    AtLeast,
    /// Exact row box: the content bottom is `b + H` regardless of
    /// the content, which anchors naturally and may overflow below
    /// (law L3).
    Exact,
    /// The value is ignored, the height is content-driven
    /// (ECMA-376; declared gap, verbale lacuna 1).
    Auto,
}

/// One table cell (I-02 decision 3): nested blocks live in the
/// structure; the layout stage enforces the depth limit. T28k:
/// the cell-level borders (`w:tcBorders`, four sides) and margins
/// (`w:tcMar`, per side) join the vocabulary.
#[derive(Debug, Clone, PartialEq)]
pub struct TableCell {
    /// Horizontal merge: this cell spans N grid columns.
    pub grid_span: u32,
    /// Vertical merge state.
    pub v_merge: VMerge,
    /// Cell background (`w:shd` clear + hex fill, law L6); `None`
    /// = no shading.
    pub shd: Option<Color>,
    /// The `w:shd w:val="solid"` fill (G3, law L-SOLIDSHD): the
    /// color comes from `w:color` (auto or missing = black, resolved
    /// here) and `w:fill` does not participate; `None` = no solid
    /// band. The render paints it over the whole cell box.
    pub solid_shd: Option<Color>,
    /// G3 (law L-SHD-SET, matrix T18): the cell carries an explicit
    /// `w:shd` element - even `clear`/`fill="auto"`. A cell that
    /// declares its own background (transparent included) receives
    /// NO conditional fill from the table style: the explicit auto
    /// shd suppresses firstRow/lastRow/firstCol/lastCol and both
    /// bands (the L7-244 form - 5222 explicit auto cells over a
    /// banded style LO leaves unfilled).
    pub shd_declared: bool,
    /// Declared cell width (`w:tcW`): dxa or auto. The measured
    /// geometry honors the grid cumsum, not this value (law L1).
    pub width: TableWidth,
    /// Cell-level borders (`w:tcBorders`, T28k law L1): the four
    /// orthogonal sides, each independently optional; a declared
    /// `nil` is a value (it suppresses at resolution time).
    pub borders: CellBorderDecls,
    /// Cell-level margins (`w:tcMar`, T28k law L5): per side, the
    /// declared value replaces the table margin for this cell.
    pub cell_margins: CellMarginDecls,
    /// The cell's vertical alignment (`w:vAlign`, T28f law VF4):
    /// how the content stack sits in the row's content box.
    pub v_align: VAlign,
    /// C3c (G3, law L-BTLR, `TMP\g3\verbale-c3c-l5219.md`): the
    /// cell's text direction - `btLr` renders the text rotated 90
    /// degrees counterclockwise (the baseline bottom-to-top, the
    /// line advance left-to-right; the measured 158 G3 instances
    /// are all `btLr`; corpus and campaign carry zero). `None` is
    /// the normal `lrTb` flow.
    pub text_direction: Option<TextDirection>,
    /// L-SHORTROW (R-19): no cell of the file but the grid columns a row
    /// leaves out (`w:gridBefore`, `w:gridAfter`). It keeps the cells
    /// beside it in their columns; it has no content and draws nothing.
    pub absent: bool,
    /// Cell content: paragraphs and nested tables.
    pub content: Vec<Block>,
}

/// The cell's text direction (I-02, C3c law L-BTLR): only
/// `btLr` is in the measured subset - every other value keeps
/// the honest `Feature::Table` reason and reads as the normal
/// flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextDirection {
    /// `w:val="btLr"`: bottom-to-top, left-to-right - the rotated
    /// vertical text of the matrix headers.
    BottomToTop,
    /// `w:val="tbRl"`: top-to-bottom, the lines right to left - the
    /// upright cell turned clockwise (law L-TBRL, R-18).
    TopToBottom,
}

/// The per-side cell border declarations of a `w:tcBorders`
/// (I-02, T28k): the four orthogonal sides (the diagonal and
/// inside sides are outside the measured vocabulary).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CellBorderDecls {
    pub top: Option<Border>,
    pub bottom: Option<Border>,
    pub left: Option<Border>,
    pub right: Option<Border>,
}

/// Table-level formatting (I-02, R-08 shape; T28j: the direct
/// `w:tblInd` and `w:tblCellMar` of the DOCK-ADV documents join
/// the vocabulary; T28h: the nested floating `w:tblpPr`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableProps {
    /// Overall table width.
    pub width: TableWidth,
    /// Borders of the table and of its inner grid lines.
    pub borders: TableBorders,
    /// Direct table indent (`w:tblInd`, dxa, T28j law L4):
    /// `None` = not declared directly (the style chain rules).
    pub indent: Option<Twips>,
    /// Direct cell margins (`w:tblCellMar`, T28j law L5), per
    /// side: a declared side wins over the style chain, an absent
    /// side falls back to it.
    pub cell_margins: CellMarginDecls,
    /// The nested floating placement (`w:tblpPr`, T28h law L1):
    /// `None` = an ordinary in-flow table.
    pub floating: Option<FloatingTableProps>,
    /// The declared alignment (`w:tblPr/w:jc`, DOCX-NEW causa 12,
    /// law L-TBLJC): `None` = absent (or an unknown value, which
    /// keeps the honest reason). `start` parses as `Left` and
    /// `end` as `Right` (measured on the L2-18 golden).
    pub alignment: Option<TableAlignment>,
    /// The conditional-format selection flags (`w:tblLook`,
    /// DOCX-NEW2 causa C5a, laws L-BAND1..3): which `w:tblStylePr`
    /// blocks of the style apply - the first row, the last row,
    /// the first/last column, and whether the horizontal/vertical
    /// banding is disabled. The DEFAULT (no `w:tblLook` element) is
    /// the Word default `04A0` (G3, law L-SHD-SET, matrix T4):
    /// firstRow and firstColumn selected, h-band on, v-band off.
    pub look: TableLook,
}

/// The `w:tblLook` conditional-format flags (I-02, DOCX-NEW2 causa
/// C5a): the per-condition switches of the table style's
/// `w:tblStylePr` blocks. `no_h_band`/`no_v_band` are inverted
/// flags (`w:noHBand="1"` DISABLES the horizontal banding) kept
/// under their OOXML names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableLook {
    /// Format the first row (`w:firstRow`).
    pub first_row: bool,
    /// Format the last row (`w:lastRow`).
    pub last_row: bool,
    /// Format the first column (`w:firstColumn`).
    pub first_col: bool,
    /// Format the last column (`w:lastColumn`).
    pub last_col: bool,
    /// `w:noHBand`: the horizontal banding is DISABLED.
    pub no_h_band: bool,
    /// `w:noVBand`: the vertical banding is DISABLED. The default
    /// (no `w:tblLook`) is `true` - the v-band stays off.
    pub no_v_band: bool,
}

impl Default for TableLook {
    /// G3 (law L-SHD-SET, matrix T4): no `w:tblLook` element reads
    /// as Word's documented default `04A0` - firstRow and
    /// firstColumn selected, the v-band off, the H band ON - not as
    /// "nothing selected". LO paints the firstRow fill and the horz
    /// bands of a look-less table exactly like an explicit 04A0
    /// (measured headless on the 20-variant matrix; census: zero
    /// look-less tables reference a conditional style in the whole
    /// measured park, so the change is inert on frozen ink).
    fn default() -> Self {
        Self {
            first_row: true,
            last_row: false,
            first_col: true,
            last_col: false,
            no_h_band: false,
            no_v_band: true,
        }
    }
}

/// The table alignment of a `w:tblPr/w:jc` (I-02, DOCX-NEW causa
/// 12, law L-TBLJC): `left`/`start` keep the border at the flow
/// box's left edge, `center` shifts it by half the slack, `right`/
/// `end` flush the right edges (all measured on the L2-18 golden;
/// a nested table reads the host cell border-to-border as its
/// box, measured on the L4-92 carrier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableAlignment {
    /// `left` / `start`.
    Left,
    /// `center`.
    Center,
    /// `right` / `end`.
    Right,
}

/// The nested floating placement of a `w:tblpPr` (I-02, T28h):
/// the measured vocabulary of the DOCK-ADV documents. Page
/// anchors, an explicit `tblpX` and an active `textWrapping`
/// stay outside (the honest `Feature::Table`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FloatingTableProps {
    /// The vertical anchor frame (`w:vertAnchor`): `text`,
    /// `paragraph` and `margin` measure equivalent on the real
    /// documents (the host row's content top).
    pub vert_anchor: VertAnchor,
    /// The horizontal anchor frame (`w:horzAnchor`): `margin` =
    /// the host cell's left border edge.
    pub horz_anchor: HorzAnchor,
    /// The horizontal offset (`w:tblpX`): outside the vocabulary
    /// when declared, kept for the shape.
    pub tblp_x: Option<Twips>,
    /// The centring qualification (`w:tblpXSpec="center"`, L-TBLPXSPEC,
    /// ratifica differita): with no `tblpX`, the table centres on the
    /// text column. `None` for every other value.
    pub tblp_x_spec_center: bool,
    /// The side of the text column the table stands on
    /// (`w:tblpXSpec="left"` or `"right"`, law L-FLOATSIDE, R-21): it
    /// rules over `tblp_x`. `None` for every other value.
    pub tblp_x_spec_side: Option<FloatSide>,
    /// The vertical offset (`w:tblpY`, dxa): shifts the table
    /// DOWN from the anchor, linearly.
    pub tblp_y: Twips,
    /// The left text clearance (`w:leftFromText`).
    pub left_from_text: Option<Twips>,
    /// The right text clearance (`w:rightFromText`).
    pub right_from_text: Option<Twips>,
    /// The clearance below (`w:bottomFromText`, law L-FLOATEXIT, R-21).
    pub bottom_from_text: Option<Twips>,
    /// Additive I-06/I-07 amendment (L-FIX-173-C): `w:horzAnchor` was
    /// ABSENT - the float inherits its width from the next table's tblW.
    pub horz_anchor_absent: bool,
}

/// The side a floating table names (law L-FLOATSIDE, R-21).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FloatSide {
    Left,
    Right,
}

/// The vertical anchor frame of a floating table (T28h law L1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VertAnchor {
    /// Relative to the anchor text (the host row's content top).
    #[default]
    Text,
    /// Relative to the anchor paragraph (measured equivalent).
    Paragraph,
    /// Relative to the anchor margin (measured equivalent).
    Margin,
    /// Relative to the PAGE TOP (G3, law L-PGFLOAT, body top
    /// level only): the float's opening boundary anchors at
    /// `tblpY` from the top of the page - measured on the L2-042
    /// golden (portrait, tblpY 3421 -> first rule at 171.35 pt)
    /// and the L4-141 golden (landscape, tblpY 1659 -> first rule
    /// at 83.0 pt). A page anchor nested in a cell or in a part
    /// keeps the honest `Feature::Table`.
    Page,
}

/// The horizontal anchor frame of a floating table (T28h law L3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum HorzAnchor {
    /// The host cell's left border edge (the measured case).
    #[default]
    Margin,
    /// The anchor-text X base (DOCX-NEW causa 16, law L-PARTTBLFLOAT):
    /// a part `w:tblpPr` WITHOUT `w:horzAnchor` (the ECMA column
    /// default) floats with its CONTENT aligned to the anchor
    /// paragraph's text - the border at `text_left - first cellMar +
    /// tblpX` (the L3-27 probe v13: tblpX shifts the border
    /// linearly, v5/v6: a declared tblInd is inert).
    AnchorText,
    /// The PAGE EDGE (G3, law L-PGFLOAT, body top level only): the
    /// float's border X anchors at `tblpX` from the page's left
    /// edge - measured on the L2-042/L2-052 goldens (tblpX 829 ->
    /// border box at 829 - 108 tw, the first cell text at tblpX),
    /// keeping the L-TBLIND-UNIFIED cellMar subtraction of the
    /// legacy compatibility modes. Requires an explicit numeric
    /// `w:tblpX`: a `w:tblpXSpec` qualification (the L4-142
    /// centered floats) stays honest.
    Page,
}

/// The per-side cell-margin declarations of a `w:tblCellMar`
/// (I-02, T28j): each side is independently optional.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CellMarginDecls {
    pub top: Option<Twips>,
    pub bottom: Option<Twips>,
    pub left: Option<Twips>,
    pub right: Option<Twips>,
}

/// Table width mode (I-02 minor enum, decision 6; T28n: the
/// percentage joins the vocabulary).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TableWidth {
    /// Size to the content / the available width.
    #[default]
    Auto,
    /// Fixed width in twips.
    Fixed(Twips),
    /// Percentage width in 50ths of a percent (`w:type="pct"`,
    /// T28n laws W1-W3): the engine quantizes it down to whole
    /// percent and scales the grid to that share of the text
    /// column. A percentage on a NESTED table keeps the honest
    /// `Feature::Table` (the measured law is top-level only); a
    /// percentage `w:tcW` is inert under fixed layout (law W4: the
    /// grid distributes).
    Percent(u32),
}

/// Border set of a table (I-02): outer edges and inner grid lines.
/// Not `Copy`: `Border` carries `BorderStyle::Other(String)`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableBorders {
    pub top: Option<Border>,
    pub bottom: Option<Border>,
    pub left: Option<Border>,
    pub right: Option<Border>,
    /// Horizontal inner grid lines.
    pub inside_h: Option<Border>,
    /// Vertical inner grid lines.
    pub inside_v: Option<Border>,
}

/// One border line (I-02, R-08). Not `Copy`: the style can carry
/// an owned `Other(String)` value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Border {
    pub style: BorderStyle,
    /// Line width in eighths of a point (`w:sz`, 4 = 0.5 pt).
    pub size_eighths: u32,
    /// Border color; `None` = inherit/auto.
    pub color: Option<Color>,
}

/// Border styles (I-02 minor enum, decision 6): `Nil` is the
/// explicit "no border", `Other` preserves anything unknown.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum BorderStyle {
    /// No border (explicit).
    Nil,
    Single,
    Double,
    Dashed,
    Dotted,
    /// Anything outside the known vocabulary, raw value preserved.
    Other(String),
}

/// Vertical merge state of a cell (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VMerge {
    /// This cell is not part of a vertical merge.
    #[default]
    None,
    /// The cell where the merge restarts (merge master).
    Restart,
    /// The cell continues the merge of the one above.
    Continue,
}

/// The cell's vertical alignment (I-02 amendment, T28f law VF4):
/// how the cell's content stack sits inside the row's content box
/// when the row is taller than the stack. `Top` is the default.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VAlign {
    /// The stack anchors at the content top (the default).
    #[default]
    Top,
    /// The stack centers continuously:
    /// `floor((box - stack) / 2)` below the content top (VF1).
    Center,
    /// The stack attests at the content-box floor (VF2).
    Bottom,
}

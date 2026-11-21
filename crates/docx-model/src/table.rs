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
}

/// One table cell (I-02 decision 3): nested blocks live in the
/// structure; the layout stage enforces the depth limit.
#[derive(Debug, Clone, PartialEq)]
pub struct TableCell {
    /// Horizontal merge: this cell spans N grid columns.
    pub grid_span: u32,
    /// Vertical merge state.
    pub v_merge: VMerge,
    /// Cell background (`w:shd` clear + hex fill, law L6); `None`
    /// = no shading.
    pub shd: Option<Color>,
    /// Declared cell width (`w:tcW`): dxa or auto. The measured
    /// geometry honors the grid cumsum, not this value (law L1).
    pub width: TableWidth,
    /// Cell content: paragraphs and nested tables.
    pub content: Vec<Block>,
}

/// Table-level formatting (I-02, R-08 shape).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TableProps {
    /// Overall table width.
    pub width: TableWidth,
    /// Borders of the table and of its inner grid lines.
    pub borders: TableBorders,
}

/// Table width mode (I-02 minor enum, decision 6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TableWidth {
    /// Size to the content / the available width.
    #[default]
    Auto,
    /// Fixed width in twips.
    Fixed(Twips),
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

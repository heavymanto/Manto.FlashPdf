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

//! Image references in the model (I-02 decision 4): the bytes stay
//! in the package, the model carries the reference and the declared
//! dimensions only. `pdf-out` reads the part when it is used.

use crate::Textbox;
use mantoconvert_units::Emu;

/// Reference to an image part of the package (I-02).
#[derive(Debug, Clone, PartialEq)]
pub struct ImageRef {
    /// Canonical name of the media part (e.g.
    /// `word/media/image1.png`). Lazy: the bytes are not in the
    /// model.
    pub part: String,
    /// Declared size of the image.
    pub dimensions: Dimensions,
    /// How the image sits in the text. Inline is the MVP;
    /// [`WrapKind::Floating`] carries absolute position data for
    /// `wp:anchor` with `wrapNone` (T22d).
    pub wrap: WrapKind,
    /// T31q-A2 (the arXiv figure tables, synthetic probe with a
    /// five-point fit on the LO golden master): the `wp:inline`
    /// wrap distances, LEFT and RIGHT, in EMU. An ABSENT attribute
    /// carries the reference's default - 114300 EMU (9 pt) per
    /// side - so the image composes as a padded object (extent +
    /// distL + distR); explicit values parse verbatim (an explicit
    /// 0 keeps the plain T19 law). The vertical placement is
    /// unaffected (measured).
    pub dist_left: Emu,
    pub dist_right: Emu,
    /// L-SRCRECT (G3, law 4 of `TMP\g3\diag-c2\verbale.md`): the
    /// `a:srcRect` crop of the blip, the inline channel. The
    /// declared extent stays the VISIBLE region (the layout never
    /// widens - measured); the renderer draws the whole source in
    /// the enlarged frame `extent / (1 - crop%)` per axis, clipped
    /// to the extent. `None` when the blip carries no crop.
    pub src_rect: Option<SrcRect>,
    /// Whether the image is a member of a VML group: the group, not the
    /// image, is the object that stands in the line (L-IMGAFTER, R-30).
    pub group_member: bool,
}

/// The `a:srcRect` crop of one blip (I-02 amendment, L-SRCRECT,
/// G3 law 4 of `TMP\g3\diag-c2\verbale.md`): the per-side crop
/// fractions in ST_Percentage units (100000 = the whole side).
/// Signed: the park carries `-1` dust (LibreOffice keeps the same
/// algebra, a negative crop shrinks the frame inside the box).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SrcRect {
    /// Fraction cropped from the TOP.
    pub top: i32,
    /// Fraction cropped from the RIGHT.
    pub right: i32,
    /// Fraction cropped from the BOTTOM.
    pub bottom: i32,
    /// Fraction cropped from the LEFT.
    pub left: i32,
}

/// Declared size of an image, in EMU (I-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Dimensions {
    pub width: Emu,
    pub height: Emu,
}

/// Horizontal/vertical relative origin for an anchored image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RelativeFrom {
    #[default]
    Column,
    Page,
    Margin,
    Paragraph,
}

/// The wrap style of an anchored image (DOCX-NEW causa 5, law
/// L-HFANCHOR extension; N2-1 laws L-W1..L-W6 in
/// `TMP\docx-new2\verbale-n2-1.md`): the parse reads it as DATA -
/// the consumers decide. The body renders the wrapNone-only T22d
/// law plus the N2-1 beside-wrap and barrier laws; a header/footer
/// part renders ANY wrap as floating (the wrap never engages in an
/// anchor-only part; the wrap-around-text behavior is a declared
/// lacuna).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum AnchorWrap {
    /// `wp:wrapNone`.
    #[default]
    None,
    /// `wp:wrapSquare` (wrapText bothSides, the censused 54/59).
    Square,
    /// `wp:wrapTight`. `polygon: true` when a `wp:wrapPolygon`
    /// child is present - the full-rect polygon wraps like square
    /// on the image rect (L-W4); without the polygon LibreOffice
    /// never engages the wrap (the probe S3 text runs through the
    /// image), so the composition skips the wrap and renders.
    Tight { polygon: bool },
    /// `wp:wrapTopAndBottom` (L-W5): a full-width barrier - the
    /// lines intersecting the region are pushed below its bottom,
    /// including already-placed ones.
    TopAndBottom,
    /// Every other wrap element (through, a rare wrapText),
    /// carrying its raw name.
    Other(String),
}

/// Position offset or alignment for one axis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PosOrAlign {
    /// Explicit offset in twips from the relative origin.
    Offset(i32),
    /// Alignment keyword (center, right, bottom, inside, outside).
    Align(String),
}

impl Default for PosOrAlign {
    fn default() -> Self {
        PosOrAlign::Offset(0)
    }
}

/// The position of an anchored image on one axis (H or V).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AnchorAxis {
    /// Relative origin (column, page, margin, paragraph).
    pub relative_from: RelativeFrom,
    /// Offset in twips or alignment keyword.
    pub pos_or_align: PosOrAlign,
}

/// Complete position of a `wp:anchor` (T22d; the wrap kind joined
/// as data at DOCX-NEW causa 5).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AnchorPosition {
    /// Horizontal position.
    pub horizontal: AnchorAxis,
    /// Vertical position.
    pub vertical: AnchorAxis,
    /// The declared extent (cx, cy in EMU).
    pub extent_cx: i64,
    pub extent_cy: i64,
    /// Whether the anchor is behind the document text.
    pub behind_doc: bool,
    /// Whether overlap is allowed (wrapNone implies true).
    pub allow_overlap: bool,
    /// The wrap style (law L-HFANCHOR: data, the consumers decide).
    pub wrap: AnchorWrap,
    /// The four wrap distances declared on `wp:anchor` (EMU
    /// verbatim; N2-1 law L-W1 - the sample's square carries
    /// distL=114300 = 9 pt). The absent attribute is 0 (ECMA
    /// default; `effectExtent` is all-zero on every censused
    /// instance).
    pub dist_top: Emu,
    pub dist_bottom: Emu,
    pub dist_left: Emu,
    pub dist_right: Emu,
    /// L-SRCRECT (G3, law 4): the `a:srcRect` crop of the anchored
    /// blip, carried for the renderer. The crop NEVER affects the
    /// layout - the wrap region and the flow read the extent
    /// (measured: the caption under a cropped figure keeps its
    /// baseline under wrapThrough, wrapSquare and no wrap alike) -
    /// so the field rides the position data wholesale and the
    /// layout passes it through untouched.
    pub src_rect: Option<SrcRect>,
}

/// How an image sits in the text (I-02, extended at T22d).
#[derive(Debug, Clone, PartialEq, Default)]
pub enum WrapKind {
    /// Flows with the text (MVP).
    #[default]
    Inline,
    /// Anchored to the page with absolute position (T22d MVP:
    /// `wp:anchor` + `wp:wrapNone`). The position data is carried
    /// here so the composition/layout can place it without re-parsing.
    Floating(AnchorPosition),
    /// A VML textbox (`w:pict` with `v:shape` + `v:textbox` + `w:txbxContent`).
    /// The textbox contains its own paragraphs, positioned absolutely.
    Textbox(Textbox),
    /// Anchored but not `wp:anchor` at all (never produced by the
    /// parse - a run-level image without a drawing): reported as
    /// `Feature::AnchoredImage`, not rendered.
    Anchored,
}

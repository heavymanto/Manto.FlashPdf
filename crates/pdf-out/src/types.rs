// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Public types of the render contract (interface I-07, ratified
//! 11 Nov 2026): the document the composition hands to `render`, in
//! final placed form - geometry in twips, glyph data per run, font
//! programs with their Unicode map.

use std::collections::BTreeMap;
use std::sync::Arc;

use mantoconvert_units::Twips;

/// The input of `render` (I-07): pages, fonts and metadata. Pure
/// data - no I/O, no clocks, no locale. The composition has already
/// decided everything: alignment, justification, spacing. This crate
/// only places.
#[derive(Debug, Clone)]
pub struct RenderDocument {
    /// The pages, in order.
    pub pages: Vec<RenderPage>,
    /// The font programs, index-addressed by `PlacedRun::font`.
    pub fonts: Vec<RenderFont>,
    /// The Info dict fields (I-07 Q4: no XMP in T12).
    pub metadata: Metadata,
}

/// One output page (I-07): its size in twips, the placed lines
/// and the pBdr bottom rules.
#[derive(Debug, Clone)]
pub struct RenderPage {
    pub width_tw: Twips,
    pub height_tw: Twips,
    /// The placed lines, top to bottom.
    pub lines: Vec<RenderLine>,
    /// The pBdr bottom rules (I-07 amendment, 12 Nov 2026): one
    /// horizontal stroke each, painted after the text objects.
    pub rules: Vec<RenderRule>,
}

/// One pBdr bottom rule to draw (I-07 amendment, 12 Nov 2026):
/// the geometry arrives already resolved from the layout (I-06);
/// here it is pure drawing - the same path the underline law
/// uses, with the floor-safe color channel of T12b.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderRule {
    /// Left edge of the rule, in twips.
    pub x0_tw: Twips,
    /// Right edge of the rule, in twips.
    pub x1_tw: Twips,
    /// Top edge of the stroke, in twips from the page top.
    pub top_tw: Twips,
    /// Stroke thickness in twips (`w:sz / 8` points).
    pub thickness_tw: Twips,
    /// Stroke color; `None` is the Word default (black).
    pub color: Option<Color>,
}

/// One placed line (I-07): the baseline distance from the page top
/// in twips and the runs, left to right.
#[derive(Debug, Clone)]
pub struct RenderLine {
    pub baseline_tw: Twips,
    pub runs: Vec<PlacedRun>,
}

/// One placed run (I-07): face, body size, origin, color, underline
/// flag and the glyphs with their final advances.
#[derive(Debug, Clone)]
pub struct PlacedRun {
    /// Index into `RenderDocument::fonts`.
    pub font: usize,
    /// Body size in pt.
    pub size_pt: f64,
    /// X origin of the run in twips (from the page left).
    pub x_tw: Twips,
    /// Fill color.
    pub color: Color,
    /// Whether the run draws the underline law stroke.
    pub underline: bool,
    /// Baseline offset in twips (I-07 amendment, ratified 12 Nov
    /// 2026): positive raises the run above the line baseline
    /// (superscript), negative lowers it (subscript); zero stays on
    /// the baseline. The size and the glyphs arrive already reduced
    /// from the composition - the vertAlign law lives there.
    pub baseline_offset_tw: Twips,
    /// The glyphs, in order.
    pub glyphs: Vec<PlacedGlyph>,
}

/// One placed glyph (I-07): the (subset-remapped at render time)
/// glyph id and its advance in pt.
#[derive(Debug, Clone, Copy)]
pub struct PlacedGlyph {
    /// Glyph id in the face.
    pub id: u16,
    /// Horizontal advance in pt at the run size.
    pub advance_pt: f64,
}

/// A font program ready for embedding (I-07): the face bytes, the
/// post underline metrics (I-04 amendment) and the glyph-to-Unicode
/// map the composition built from the shaper clusters.
#[derive(Debug, Clone)]
pub struct RenderFont {
    /// PostScript-style name, used in the /BaseFont with the
    /// deterministic subset tag.
    pub name: String,
    /// The whole font file (sfnt or collection).
    pub bytes: Arc<[u8]>,
    /// Face index inside the file (0 for plain sfnt).
    pub face_index: u32,
    /// Units per em of the face.
    pub units_per_em: u16,
    /// Underline metrics of the post header (I-04 amendment).
    pub underline: PostUnderline,
    /// Glyph id -> Unicode string (one or more chars).
    pub to_unicode: BTreeMap<u16, String>,
    /// Glyph id -> advance width in the 1000-unit glyph space (I-07
    /// amendment, ratified 11 Nov 2026): font data, not placement
    /// data - the width the renderer declares in the CIDFont `/W`
    /// array so the text channel (word segmentation, copy and
    /// paste) sees the real metrics instead of the `/DW` default.
    /// Built by the composition from the natural shaped advance
    /// (size-independent); keyed by the original glyph id, like
    /// `to_unicode`, and translated to the subset ids at emission.
    pub widths: BTreeMap<u16, u16>,
}

/// The post header underline metrics, in font units (I-04
/// amendment): raw table fields, valid in every post version
/// including 3.0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PostUnderline {
    /// `underlinePosition`.
    pub position_units: i16,
    /// `underlineThickness`.
    pub thickness_units: i16,
}

/// Fill/stroke color, RGB in 0..=1.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Color {
    pub r: f64,
    pub g: f64,
    pub b: f64,
}

/// The Info dict fields (I-07 Q4): from `core.xml`, `dc:description`
/// not copied (parity with the reference behavior), producer fixed
/// by the product, no dates (binary determinism).
#[derive(Debug, Clone, Default)]
pub struct Metadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub producer: String,
}

/// The underline stroke geometry of the ratified law, in pt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UnderlineGeometry {
    /// Stroke thickness.
    pub thickness_pt: f64,
    /// Offset from the baseline (negative: below).
    pub offset_pt: f64,
}

/// Failures of `render` (I-07): an incoherent composition. Valid
/// inputs never fail and nothing ever panics.
#[non_exhaustive]
#[derive(Debug)]
pub enum PdfOutError {
    /// The document does not compose: a run without its font, a used
    /// glyph without a Unicode map or /W width entry, a face the
    /// subsetting rejects. The message names the cause.
    InvalidDocument(String),
}

impl std::fmt::Display for PdfOutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PdfOutError::InvalidDocument(message) => {
                write!(f, "the document does not compose: {message}")
            }
        }
    }
}

impl std::error::Error for PdfOutError {}

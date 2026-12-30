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
    /// The image XObjects, index-addressed by `RenderImage::image`
    /// (I-07 amendment, T19): interned by the composition, one
    /// object per distinct image.
    pub images: Vec<RenderImageXObject>,
    /// The Info dict fields (I-07 Q4: no XMP in T12).
    pub metadata: Metadata,
}

/// One output page (I-07): its size in twips, the placed lines,
/// the pBdr bottom rules, the tables (T17e amendment), the
/// anchored (floating) images (T22d), and the VML textboxes (T22e).
#[derive(Debug, Clone)]
pub struct RenderPage {
    pub width_tw: Twips,
    pub height_tw: Twips,
    /// The placed lines, top to bottom.
    pub lines: Vec<RenderLine>,
    /// The pBdr bottom rules (I-07 amendment, 12 Nov 2026): one
    /// horizontal stroke each, painted after the text objects.
    pub rules: Vec<RenderRule>,
    /// The tables of the page (I-07 amendment, T17e): fills and
    /// strokes with the geometry already resolved by the engine
    /// (the philosophy of the contract: `render` only paints).
    pub tables: Vec<RenderTable>,
    /// Anchored (floating) images from `wp:anchor` + `wrapNone`
    /// (T22d): absolute position already resolved by layout.
    pub anchored_images: Vec<RenderImage>,
    /// VML textboxes from `w:pict` (T22e): absolute position,
    /// background fill, border stroke, and text content.
    pub textboxes: Vec<RenderTextbox>,
    /// The painted VML freeforms (G3, lotto 30, law L-VMFREEFORM):
    /// the anchored polygons with absolute position already
    /// resolved by the layout - the fill is one even-odd statement
    /// per shape, the stroke one statement per subpath (the
    /// measured LibreOffice form).
    pub freeforms: Vec<RenderFreeform>,
    /// The change bars (DOCX-NEW causa 19, law L-CHANGE-BAR): one
    /// 0.1 pt black vertical stroke per changed paragraph, at the
    /// text left minus 0.25 cm, spanning the paragraph's placed
    /// lines (top edge of its first line to the bottom of its
    /// last).
    pub change_bars: Vec<RenderChangeBar>,
    /// The decorative page border frame (h24, law L-PGBORDERS):
    /// the `w:pgBorders` strokes, geometry already resolved by
    /// the engine. Painted after the text objects, like the pBdr
    /// rules.
    pub frame: Option<RenderPageFrame>,
}

/// One change bar (causa 19, L-CHANGE-BAR): the geometry arrives
/// resolved from the engine like every rule - here it is pure
/// drawing (0.1 pt, black).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderChangeBar {
    /// Left edge of the bar, in twips from the page left.
    pub x_tw: Twips,
    /// Top edge, in twips from the page top.
    pub top_tw: Twips,
    /// Bottom edge, in twips from the page top (below `top_tw`).
    pub bottom_tw: Twips,
}

/// The page border frame (I-07 amendment, h24 law L-PGBORDERS):
/// the strokes of `w:pgBorders` with the geometry already
/// resolved by the engine - here it is pure drawing, the same
/// post-text stroke path the pBdr rules use.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderPageFrame {
    /// The frame strokes in emission order: the sides first
    /// (top, bottom, left, right), then the shadow bands.
    pub strokes: Vec<RenderFrameStroke>,
}

/// One stroke of the page border frame (h24, law L-PGBORDERS):
/// an axis-aligned segment CENTERLINE in twips from the page
/// top-left (y grows downward), with its thickness. The shadow
/// bands are thick black strokes on the outer ring.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderFrameStroke {
    /// Centerline start x, in twips from the page left.
    pub x0_tw: Twips,
    /// Centerline start y, in twips from the page top.
    pub y0_tw: Twips,
    /// Centerline end x, in twips from the page left.
    pub x1_tw: Twips,
    /// Centerline end y, in twips from the page top.
    pub y1_tw: Twips,
    /// Stroke thickness in twips (`w:sz / 8` points).
    pub thickness_tw: Twips,
    /// Stroke color; `None` is the Word default (black).
    pub color: Option<Color>,
}

/// The dashes of a stroke (law L-DASH, R-29).
#[derive(Debug, Clone, PartialEq)]
pub struct StrokeDash {
    /// The inked pieces and the gaps by turns, in points.
    pub lengths_pt: Vec<f64>,
    /// How the pieces end.
    pub cap: DashCap,
}

/// The end of a dash.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DashCap {
    #[default]
    Flat,
    Round,
    Square,
}

/// A VML textbox ready for rendering (T22e): absolute position,
/// background fill, optional border stroke, and text content as
/// placed lines.
#[derive(Debug, Clone)]
pub struct RenderTextbox {
    /// Left edge of the textbox box, in twips from page left.
    pub x_tw: Twips,
    /// Top edge of the textbox box, in twips from page top (top-down).
    pub y_tw: Twips,
    /// Width of the textbox box in twips.
    pub width_tw: Twips,
    /// Height of the textbox box in twips.
    pub height_tw: Twips,
    /// Background fill color; `None` means transparent.
    pub fill: Option<Color>,
    /// Border stroke color; `None` means no border.
    pub stroke: Option<Color>,
    /// Border stroke width in twips.
    pub stroke_width_tw: Twips,
    /// The dashes of the stroke; `None` is a solid one. An open subpath
    /// of a dashed freeform stays open.
    pub dash: Option<StrokeDash>,
    /// The radius of the round corners, in twips; 0 is a plain rect.
    pub corner_radius_tw: Twips,
    /// The text lines inside the textbox, already positioned
    /// relative to the textbox box (x_tw, y_tw are relative to
    /// the textbox top-left).
    pub lines: Vec<RenderLine>,
}

/// One painted VML freeform to draw (G3, lotto 30, law
/// L-VMFREEFORM): the anchored polygon the layout resolved - here
/// it is pure drawing in the measured LibreOffice form: the fill
/// is ONE even-odd `f*` statement per shape (every subpath
/// concatenated, each closed with `h`), the stroke is ONE `S` per
/// subpath wrapped in its own `q <w> w 0 J 1 j` state (butt cap,
/// round join, the quantized strokeweight).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderFreeform {
    /// Left edge of the shape box, in twips from the page left.
    pub x_tw: Twips,
    /// Top edge of the shape box, in twips from the page top
    /// (top-down).
    pub y_tw: Twips,
    /// Width of the shape box in twips.
    pub width_tw: Twips,
    /// Height of the shape box in twips.
    pub height_tw: Twips,
    /// The subpaths, points as (x, y) offsets from the box
    /// top-left in twips, in path order.
    pub subpaths: Vec<Vec<(Twips, Twips)>>,
    /// Whether each subpath closed with `x` (the stroke closepath
    /// rides every subpath regardless - the measured law).
    pub subpaths_closed: Vec<bool>,
    /// The fill color; `None` means no fill (dropped or unfilled).
    pub fill: Option<Color>,
    /// The stroke color; `None` means no stroke.
    pub stroke: Option<Color>,
    /// The stroke width in twips (the quantized strokeweight).
    pub stroke_width_tw: Twips,
    /// The dashes of the stroke; `None` is a solid one. An open subpath
    /// of a dashed freeform stays open.
    pub dash: Option<StrokeDash>,
    /// Whether the shape paints BEHIND the document text (a
    /// negative z-index - the two L5-170 top-level shapes; the
    /// placement itself is the declared lacuna of the verbale
    /// §5.2).
    pub behind_text: bool,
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

/// One table to paint on a page (I-07 amendment, T17e): the cell
/// fills and the border strokes, with the geometry already
/// resolved by the engine in integer twips from the page top -
/// `render` only paints, exactly like the rules above.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderTable {
    /// The `w:shd` cell fills, in cell order.
    pub fills: Vec<RenderFill>,
    /// The horizontal border strokes, top to bottom.
    pub horizontals: Vec<RenderTableStroke>,
    /// The vertical border strokes, left to right.
    pub verticals: Vec<RenderTableVertical>,
}

/// One cell fill (I-07 amendment, T17e): the exact rectangle in
/// twips from the page top (`y0` above `y1`); the border bands are
/// part of the band. The reference shrinks right/bottom by 1 tw:
/// we emit exact (a declared lacuna).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderFill {
    /// Left edge, in twips.
    pub x0_tw: Twips,
    /// Top edge, in twips from the page top.
    pub y0_tw: Twips,
    /// Right edge, in twips.
    pub x1_tw: Twips,
    /// Bottom edge, in twips from the page top.
    pub y1_tw: Twips,
    /// The `w:shd` fill color (never `None`: the parser vocabulary
    /// requires a fill).
    pub color: Color,
}

/// One horizontal table stroke (I-07 amendment, T17e): the band
/// `[top, top + thickness]` sits at the row boundary, the
/// centerline at `top + thickness / 2` from the page top.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderTableStroke {
    /// Left end of the stroke, in twips.
    pub x0_tw: Twips,
    /// Right end of the stroke, in twips.
    pub x1_tw: Twips,
    /// Top edge of the stroke band, in twips from the page top.
    pub top_tw: Twips,
    /// Stroke thickness in twips (the border `bt`).
    pub thickness_tw: Twips,
    /// Stroke color; `None` is the Word default (black).
    pub color: Option<Color>,
}

/// One vertical table stroke (I-07 amendment, T17e): the path
/// spans `[y0, y1]` in twips from the page top, painted at `x`.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderTableVertical {
    /// The x of the path, in twips.
    pub x_tw: Twips,
    /// Top end of the path, in twips from the page top.
    pub y0_tw: Twips,
    /// Bottom end of the path, in twips from the page top.
    pub y1_tw: Twips,
    /// Stroke thickness in twips (the border `bt`).
    pub thickness_tw: Twips,
    /// Stroke color; `None` is the Word default (black).
    pub color: Option<Color>,
}

/// One placed line (I-07): the baseline distance from the page top
/// in twips, the runs left to right and the placed images (I-07
/// amendment, T19).
#[derive(Debug, Clone)]
pub struct RenderLine {
    pub baseline_tw: Twips,
    pub runs: Vec<PlacedRun>,
    /// The images of the line (I-07 amendment, T19): an image is an
    /// unbreakable inline box that composes its own line, so the
    /// production walk never mixes runs and images - but the
    /// contract allows both.
    pub images: Vec<RenderImage>,
    /// The math zones of the line (I-07 amendment, T27b, R-16): a
    /// zone is an unbreakable inline box that composes its own line,
    /// exactly like an image, so the production walk never mixes
    /// runs and zones. The atoms carry pen positions relative to the
    /// zone's ink origin; the placement shifts them onto the page.
    /// The renderer draws them at T27c - until then the zone is
    /// composition-only and the honest `Feature::Math` reason
    /// stands.
    pub math: Vec<RenderMath>,
    /// C3c (G3, law L-BTLR, stages 3-4, `TMP\g3\verbale-c3c-l5219.md`):
    /// the line renders ROTATED 90 degrees counterclockwise (the
    /// `btLr` cell - the L5-219 matrix headers). The assembly bakes
    /// the anchor corrections into the coordinates (the run x
    /// already carries the ascent, the baseline the descent), so the
    /// emission only swaps the matrix (`[0 1 -1 0]`, the pen
    /// advancing UP) - the measured LibreOffice form, one Tm per
    /// glyph.
    pub rotated: bool,
    /// Whether a `rotated` line turns clockwise instead, the pen going
    /// down (the `tbRl` cell, law L-TBRL, R-18). Without `rotated` it
    /// says nothing.
    pub downward: bool,
    /// The checkbox squares of the line (I-07 amendment, G3, law
    /// L-FORMCHECK): one per legacy `w:checkBox` field that flowed
    /// into this line - an unbreakable atom of the control font's
    /// lineHeight with the square inset 25 tw inside. The renderer
    /// draws them on the stroke channel (the measured reference:
    /// `168.25 391.239 11.3 11.3 re S`, `0 0 0 RG`, `w 0.1`).
    pub checkboxes: Vec<RenderCheckBox>,
}

/// One checkbox square of a placed line (I-07 amendment, G3, law
/// L-FORMCHECK): the drawn box in absolute page coordinates, like
/// [`PlacedRun::x_tw`], with the vertical geometry relative to the
/// line baseline like the math atoms. Unchecked draws the square
/// alone; checked adds the corner-to-corner X (inset 1 tw).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderCheckBox {
    /// Left edge of the square, in twips, from the page left.
    pub x_tw: Twips,
    /// The square side in twips (lineHeight of the control font
    /// minus 50 tw).
    pub side_tw: Twips,
    /// The square TOP above the line baseline, in twips (positive
    /// up; the render flips it through the page height).
    pub top_tw: Twips,
    /// Whether the checked X rides the square.
    pub checked: bool,
}

/// One composed math zone (I-07 amendment, T27b, R-16): the atoms
/// with pen positions and baselines, the fraction bars and the
/// unmapped characters, all in the zone's box coordinates - the pens
/// normalized to the ink origin, `width_tw` the ink span. The pen
/// law (R-16 L7): merged same-run letters/digits walk the advance,
/// every other boundary closes the ink-to-ink gap G anchored through
/// the side bearing.
#[derive(Debug, Clone)]
pub struct RenderMath {
    /// The glyphs of the zone, in document order.
    pub atoms: Vec<RenderMathAtom>,
    /// The fraction bars (R-16 L3 with the L4 errata).
    pub bars: Vec<RenderMathBar>,
    /// The characters the L1 map does not cover or the face does not
    /// map: transparent to the pen law, one entry each.
    pub unmapped: Vec<char>,
    /// The ink span of the zone in twips (the box width).
    pub width_tw: Twips,
    /// The inline graft (I-07 amendment, T29c): a zone flowing
    /// inside a text line carries its pen data - `None` on every
    /// line-owning zone (the T27b display form, placed by the
    /// `w:jc` law).
    pub graft: Option<MathGraft>,
}

/// The inline placement data of one math zone (I-07 amendment,
/// T29c): the engine composes the zone into a text line and shifts
/// the atoms to their final origin relative to the line's box left
/// (the +2 twips text-origin bias included); the placement skips
/// the zone's width at the glyph index the zone follows, so the
/// text after it continues past the zone.
#[derive(Debug, Clone)]
pub struct MathGraft {
    /// The line-glyph index the zone sits after.
    pub after: usize,
    /// The zone origin in twips, relative to the line's box left
    /// (the atoms and bars already shifted by the engine).
    pub origin_rel_tw: i32,
    /// The zone width in twips - the pen skip of the text after it.
    pub width_tw: i32,
}

/// One math atom (I-07 amendment, T27b): a single glyph placed on
/// the zone's grid.
#[derive(Debug, Clone)]
pub struct RenderMathAtom {
    /// Index into `RenderDocument::fonts` (the L1 map face).
    pub font: usize,
    /// Body size in pt (R-16 L2: 12.00 fixed, scripts 0.60 x parent).
    /// The HORIZONTAL scale of the glyph (T31d): a stretched
    /// delimiter keeps the parent size here.
    pub size_pt: f64,
    /// The VERTICAL scale in pt (T31d, the grown-delimiter law L2):
    /// equals `size_pt` on every plain atom; a stretched delimiter
    /// covers the content vertically at this size while its x
    /// geometry stays at `size_pt`.
    pub y_size_pt: f64,
    /// The HORIZONTAL scale in pt (DOCX-NEW causa 17, I-07
    /// amendment): equals `size_pt` on every atom except the
    /// horizontally-scaled math glyphs - the radical sign renders at
    /// its scale with the golden's own squash (`Tm 0.8125 0 0 1`,
    /// the synthetic probe), the group character stretches to cover
    /// its group. The Tm's x element is `x_size_pt / size_pt`.
    pub x_size_pt: f64,
    /// The glyph id in the face (the cmap's own).
    pub glyph: u16,
    /// The source character - the ToUnicode entry of the glyph.
    pub text: char,
    /// Pen x in twips, from the zone's ink origin.
    pub x_tw: Twips,
    /// Baseline offset in pt, down-positive from the line baseline:
    /// the numerator and superscripts sit above (negative), the
    /// denominator and subscripts below (positive).
    pub baseline_pt: f64,
    /// The glyph leans like a simulated italic (R-16, L-MATHOBJECT): the
    /// italic math face lacks it and an upright face stands in.
    pub slanted: bool,
}

/// One fraction bar (I-07 amendment, T27b, R-16 L3): a horizontal
/// rule above the zone's main baseline.
#[derive(Debug, Clone)]
pub struct RenderMathBar {
    /// The bar start in twips, from the zone's ink origin (the slot:
    /// the ink end of the previous atom plus G, L4 errata).
    pub x0_tw: Twips,
    /// The bar end in twips (`max(num ink, den ink) + G`, L4).
    pub x1_tw: Twips,
    /// The top of the bar in pt, down-positive from the line
    /// baseline (the bar bottom sits `0.2533 em` above the main
    /// baseline, the thickness is `0.05 em`).
    pub top_pt: f64,
    /// The bar thickness in pt.
    pub thickness_pt: f64,
}

/// One placed image (I-07 amendment, T19): the XObject index and
/// the drawn box in twips. The image bottom sits on the line
/// baseline; `w:jc` applies normally through the x origin.
/// T22d extension: if `floating` is true, the image is a `wp:anchor`
/// with `wrapNone` and `x_tw`, `y_tw` are absolute page coordinates
/// (top-down from page top). The `behind_doc` flag controls Z-order.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderImage {
    /// Index into `RenderDocument::images`.
    pub image: usize,
    /// Left edge of the drawn box, in twips (from page left).
    /// For floating images: absolute page coordinate.
    pub x_tw: Twips,
    /// Drawn width in twips (`wp:extent` cx, EMU / 635).
    pub width_tw: Twips,
    /// Drawn height in twips (`wp:extent` cy, EMU / 635).
    pub height_tw: Twips,
    /// Top edge of the drawn box, in twips (from page top, top-down).
    /// Only used when `floating = true`.
    pub y_tw: Twips,
    /// Whether this is a floating (anchored) image from `wp:anchor`
    /// with `wrapNone` (T22d). Inline images have `floating = false`.
    pub floating: bool,
    /// Whether the anchor is behind the document text (Z-order).
    /// Only meaningful when `floating = true`.
    pub behind_doc: bool,
    /// L-SRCRECT (G3, law 4 of `TMP\g3\diag-c2\verbale.md`): how
    /// far the DRAWN image extends beyond its visible box on each
    /// side, in twips. `None` is the plain T19 law - the drawn box
    /// IS the visible box. With a crop the box fields stay the
    /// VISIBLE region (the declared `wp:extent`: the layout, the
    /// flow and the wrap never see the crop - measured, the caption
    /// under a cropped figure keeps its baseline under every wrap)
    /// and the renderer draws the whole source in the enlarged
    /// frame `extent / (1 - crop%)` per axis, clipped to the box
    /// (`re W* n`, the LibreOffice emission).
    pub crop: Option<ImageCrop>,
}

/// The frame extensions of one cropped image (I-07 amendment,
/// L-SRCRECT): how far the drawn image extends beyond the visible
/// box on each of the four sides, in twips. Per axis
/// `full = extent / (1 - crop%)`, every extension is the cropped
/// fraction of the full size and the last side absorbs the twip
/// rounding; a negative crop (the park carries `-1` dust) keeps the
/// same algebra, shrinking the frame inside the box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImageCrop {
    /// Extension to the LEFT of the visible box.
    pub left_tw: Twips,
    /// Extension ABOVE the visible box.
    pub top_tw: Twips,
    /// Extension to the RIGHT of the visible box.
    pub right_tw: Twips,
    /// Extension BELOW the visible box.
    pub bottom_tw: Twips,
}

/// One interned PNG ready for embedding (I-07 amendment, T19): the
/// pixel dimensions and the pixel payload. The T19 passthrough law:
/// the PNG's own deflate stream is copied verbatim as a
/// `/FlateDecode` stream with the PNG predictors declared in
/// `/DecodeParms` - zero re-encoding, pixel-identical output (the
/// reference re-encodes instead: declared difference). The T28e
/// amendment: an RGBA PNG carries its decoded planes raw, and the
/// emission compresses them itself.
#[derive(Debug, Clone, PartialEq)]
pub struct RenderImageXObject {
    /// Pixel width from IHDR.
    pub width_px: u32,
    /// Pixel height from IHDR.
    pub height_px: u32,
    /// The pixel payload, in one of the two embedding vocabularies.
    pub pixels: RenderImagePixels,
}

/// The pixel payload of one interned PNG (I-07 amendment, T28e):
/// either the T19 passthrough stream or the decoded split planes.
#[derive(Debug, Clone, PartialEq)]
pub enum RenderImagePixels {
    /// The IDAT chunks concatenated, verbatim (an RGB PNG, color
    /// type 2): the renderer consumes it with the PNG predictors.
    PassthroughIdat(Vec<u8>),
    /// The decoded planes of an RGBA PNG (color type 6, T28e): the
    /// raw RGB rows (row-major, no filter bytes) and the alpha
    /// plane, both UNCOMPRESSED - the FlateDecode compression is an
    /// emission concern of `pdf-out`. `alpha` is `None` when the
    /// alpha is uniformly 255 (fully opaque: no SMask at all).
    SplitPlanes {
        /// The RGB rows, `width * height * 3` bytes.
        rgb: Vec<u8>,
        /// The alpha plane, `width * height` bytes, or `None` when
        /// opaque.
        alpha: Option<Vec<u8>>,
    },
    /// The raw bytes of an embedded PDF image (T31h, law L1,
    /// ratifica differita): a single-page vector figure (the
    /// charts of the ADV1 papers). The engine validates them with
    /// `validate_pdf_form` (law L2) and the renderer imports the
    /// first page as a Form XObject (law L3) - the decoded content
    /// concatenated, the `/Resources` deep-copied with the
    /// references remapped, the BBox the page MediaBox. The
    /// `width_px`/`height_px` fields of the XObject are unused
    /// (zero): the form's own geometry comes from the BBox.
    Pdf(Vec<u8>),
    /// The whole JPEG file, verbatim (DOCX-NEW causa 2, law
    /// L-JPEG, ratifica differita): baseline or progressive, 1 or 3
    /// components - carried as a `/DCTDecode` stream, no decoding,
    /// no re-encoding (PDF carries JPEG natively).
    Dct {
        /// The JPEG file bytes, verbatim.
        data: Vec<u8>,
        /// The SOF component count: 1 = DeviceGray, 3 = DeviceRGB
        /// (4 = CMYK stays an honest rejection upstream).
        components: u8,
    },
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
    /// The highlight fill of the run (I-07 amendment, T23, ratifica
    /// differita): the resolved `w:highlight` palette color. The law
    /// (probe `TMP\t23\passo0\probe-highlight-2.txt`): one filled
    /// rectangle behind the glyphs, spanning the run extent (pen
    /// start to pen end) and the OS/2 win box of the run's face at
    /// the run's effective size on its effective baseline; `None`
    /// leaves the run unhighlighted (the vocabulary is opt-in per
    /// run, like the underline flag).
    pub highlight: Option<Color>,
    /// Baseline offset in twips (I-07 amendment, ratified 12 Nov
    /// 2026): positive raises the run above the line baseline
    /// (superscript), negative lowers it (subscript); zero stays on
    /// the baseline. The size and the glyphs arrive already reduced
    /// from the composition - the vertAlign law lives there.
    pub baseline_offset_tw: Twips,
    /// The horizontal factor of the glyph shapes, the `w:w` text scale
    /// (law L-WSTRETCH, R-24): 1.0 draws them as the face does. The
    /// advances arrive already scaled.
    pub text_scale: f64,
    /// The glyphs, in order.
    pub glyphs: Vec<PlacedGlyph>,
    /// The ActualText spans of the run (I-07 amendment, T22g,
    /// ratifica differita): a `ccmp` decomposition group - base
    /// plus combining marks sharing one cluster - renders inside a
    /// `/Span<</ActualText<...>>> BDC ... EMC` carrying the cluster
    /// text and carries NO ToUnicode entry, the mirror of the golden
    /// master (its CMaps leave the mark cid unmapped; poppler
    /// extracts the NFC cluster from the span). Indices address
    /// `glyphs`; empty on every run without decompositions.
    pub spans: Vec<ActualTextSpan>,
    /// The tracked-change mark (DOCX-NEW causa 19): the strike or
    /// underline the revision draws over the run extent, in the
    /// author palette color (the fill color of the glyphs is the
    /// same - the engine resolves both). `None` on ordinary runs.
    pub revision: Option<RevisionMark>,
}

/// The tracked-change mark of a placed run (I-07 amendment, causa
/// 19): which strokes to draw and in which color.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RevisionMark {
    /// The stroke pattern.
    pub kind: RevisionMarkKind,
    /// The mark color (the author palette entry, or the pure green
    /// of the moves).
    pub color: Color,
}

/// The tracked-change stroke patterns (causa 19): a deletion strikes
/// above the baseline, an insertion underlines below, and the two
/// halves of a move draw DOUBLE lines (the moved text renders at
/// both source and destination, law L-MOVES).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RevisionMarkKind {
    /// `w:del`: one line above the baseline.
    Strike,
    /// `w:ins`: one line below (the T12 post-law offset).
    Underline,
    /// `w:moveFrom`: two lines above (0.5 pt).
    DoubleStrike,
    /// `w:moveTo`: two lines below (0.5 pt).
    DoubleUnderline,
}

/// One ActualText span of a placed run (I-07 amendment, T22g): the
/// glyph index range `[start, end)` of a decomposition group and the
/// Unicode text the extraction channel must read for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActualTextSpan {
    /// First glyph index of the group (its base).
    pub start: usize,
    /// One past the last glyph index (the group's last mark).
    pub end: usize,
    /// The covered cluster text (NFC as the source document has it).
    pub text: String,
}

/// One placed glyph (I-07): the (subset-remapped at render time)
/// glyph id and its advance in pt.
#[derive(Debug, Clone, Copy)]
pub struct PlacedGlyph {
    /// Glyph id in the face.
    pub id: u16,
    /// Horizontal advance in pt at the run size.
    pub advance_pt: f64,
    /// Placement x offset in pt (I-07 amendment, T22g, ratifica
    /// differita): a zero-advance combining mark renders at the pen
    /// plus this offset without moving the pen; zero on every
    /// advancing glyph.
    pub x_offset_pt: f64,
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
    /// The OS/2 win box of the face (I-07 amendment, T23): the
    /// vertical extent of the highlight rectangle, in font units.
    /// Composition data like the underline pair - the render law
    /// reads it from here, never from the embedded bytes.
    pub win: WinBox,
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
    /// The styles the renderer simulates (law L-SYNTHSTYLE, R-10).
    pub synthetic: SyntheticStyle,
}

/// The styles a run asks for and its face lacks (law L-SYNTHSTYLE, R-10):
/// a bold is a stroke around the glyphs, an italic a slant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SyntheticStyle {
    pub bold: bool,
    pub italic: bool,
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

/// The OS/2 win box of a face, in font units (I-07 amendment, T23):
/// `usWinAscent`/`usWinDescent`, both positive. The vertical extent
/// of the highlight rectangle - the same metrics the poppler word
/// bbox channel reads (errata R-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct WinBox {
    /// `usWinAscent`.
    pub ascent_units: i16,
    /// `usWinDescent`.
    pub descent_units: i16,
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
    /// An embedded PDF image does not import (T31h, law L3): the
    /// bytes passed the engine-side validation but the render-time
    /// import failed. The message names the cause.
    InvalidPdfForm(String),
}

impl std::fmt::Display for PdfOutError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PdfOutError::InvalidDocument(message) => {
                write!(f, "the document does not compose: {message}")
            }
            PdfOutError::InvalidPdfForm(message) => {
                write!(f, "an embedded PDF image does not import: {message}")
            }
        }
    }
}

impl std::error::Error for PdfOutError {}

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

//! The `w:jc` placement law (task T12 in the CLI, engine crate
//! since T13, I-08 Q5): the final origin and advances of a line's
//! glyphs inside its R-05 box. Pure math over the box, the line
//! width and the glyph advances - the walk that produces the
//! inputs lives in [`crate::compose`].

use std::ops::Range;

use docx_model::Alignment;
use mantoconvert_units::Twips;
use pdf_out::{
    ActualTextSpan, ImageCrop, PlacedGlyph, PlacedRun, RenderCheckBox, RenderImage, RenderMath,
};
use shaping::LineMetrics;

/// `round_twips` (R-02 par. 4.3, R-06): nearest twip, half away
/// from zero. Declared duplication of `shaping`/`layout`: the
/// crates pin the rule independently (T11a precedent).
fn round_twips(points: f64) -> i32 {
    (points * 20.0).round() as i32
}

/// The frame extensions of one `a:srcRect` crop (L-SRCRECT, G3 law
/// 4 of `TMP\g3\diag-c2\verbale.md`; measured black-box on the
/// L2-038 carrier, exact to a tenth on the verbale's four
/// variants): the DECLARED extent is the visible region, the full
/// frame is `extent / (1 - crop%)` per axis and every extension is
/// the cropped fraction of the full size - the visible region sits
/// exactly on the extent box, the cropped bands extend beyond it
/// (the renderer clips them away). The LAST side absorbs the twip
/// rounding; a zero crop and a degenerate one (a side pair covering
/// the whole axis, the frame would be infinite) return `None` - the
/// plain T19 law, an honest render of the whole source.
pub(crate) fn crop_extents(
    src: docx_model::SrcRect,
    width_tw: i32,
    height_tw: i32,
) -> Option<ImageCrop> {
    if (src.left == 0 && src.right == 0 && src.top == 0 && src.bottom == 0)
        || width_tw <= 0
        || height_tw <= 0
    {
        return None;
    }
    let x = f64::from(src.left + src.right) / 100_000.0;
    let y = f64::from(src.top + src.bottom) / 100_000.0;
    if x >= 1.0 || y >= 1.0 {
        return None;
    }
    let full_w = f64::from(width_tw) / (1.0 - x);
    let full_h = f64::from(height_tw) / (1.0 - y);
    if full_w.abs() > 2_000_000_000.0 || full_h.abs() > 2_000_000_000.0 {
        return None;
    }
    let full_w = full_w.round() as i32;
    let full_h = full_h.round() as i32;
    let left = (f64::from(full_w) * f64::from(src.left) / 100_000.0).round() as i32;
    let top = (f64::from(full_h) * f64::from(src.top) / 100_000.0).round() as i32;
    Some(ImageCrop {
        left_tw: Twips::new(left),
        top_tw: Twips::new(top),
        right_tw: Twips::new(full_w - width_tw - left),
        bottom_tw: Twips::new(full_h - height_tw - top),
    })
}

/// A run of the line being placed: everything `PlacedRun` carries
/// except the origin and the glyphs. The `font` index addresses the
/// render document's font table.
#[derive(Debug, Clone)]
pub struct LineRun {
    /// Index into `RenderDocument::fonts`.
    pub font: usize,
    /// Body size in pt.
    pub size_pt: f64,
    /// Fill color (u8 RGB resolved to the unit range).
    pub color: pdf_out::Color,
    /// Whether the run draws the underline stroke (I-07 carries a
    /// single flag: the Word underline variety is a declared
    /// simplification).
    pub underline: bool,
    /// The highlight fill of the run (I-07 amendment, T23, ratifica
    /// differita): the resolved `w:highlight` palette color in the
    /// unit range; `None` leaves the run unhighlighted.
    pub highlight: Option<pdf_out::Color>,
    /// Baseline offset in twips (I-07 amendment, T12d): positive
    /// raises the run (superscript), negative lowers it (subscript).
    /// Zero for every plain run.
    pub baseline_offset_tw: i32,
    /// Units per em of the run's face (I-08 amendment, T22g, ratifica
    /// differita): the denominator of the unit -> twip conversion of
    /// the placement law.
    pub units_per_em: u16,
    /// Character tracking in twips (T22g): `w:spacing` as the
    /// integer the law adds to the pen of every advancing glyph.
    pub tracking_tw: i32,
    /// The tracked-change mark (DOCX-NEW causa 19): the strike or
    /// underline the revision draws, in the author palette color;
    /// the fill color of the run is the same. `None` on ordinary
    /// runs.
    pub revision: Option<pdf_out::RevisionMark>,
    /// The `w:w` text scale factor (G3, laws L-WSCALE and L-WAVG): LibreOffice
    /// quantizes the NATURAL advance with the emission law and
    /// scales the result (the Tm matrix sx) - the factor multiplies
    /// the placed advances and the pen of this run, never the law's
    /// inputs. 1.0 = no scale.
    pub scale: f64,
    /// The horizontal factor of the glyph shapes under `w:w` (law
    /// L-WSTRETCH, R-24), close to `scale` but not equal; 1.0 = none.
    pub glyph_scale: f64,
    /// L-ZEROINK (G3, `TMP\g3\diag-geom\verbale.md` LEGGE 2): the
    /// run's entire text is ASCII spaces - it draws no ink. The run
    /// still shapes and advances the pen (the breaks and the
    /// following run origins read its spaces) but its glyphs never
    /// join a placed run, never note the font maps and never enter
    /// the label race: LibreOffice emits no text op for them and
    /// keeps their face out of the page resources when nothing else
    /// uses it. `false` on every synthesized run (markers, tab
    /// leaders, line numbers).
    pub zero_ink: bool,
}

/// One glyph of the line being placed.
#[derive(Debug, Clone, Copy)]
pub struct LineGlyph {
    /// Glyph id in the face.
    pub id: u16,
    /// Natural horizontal advance in pt at the run size.
    pub advance_pt: f64,
    /// Index into the line's run table.
    pub run: usize,
    /// Whether the glyph covers plain spaces (U+0020): the justify
    /// stretch target. NBSP is kept but never stretched.
    pub stretchable: bool,
    /// Natural advance in font units (I-08 amendment, T22g): the
    /// raw shaper position - the integer-pen and /W laws consume it.
    pub advance_units: i32,
    /// GPOS placement x offset in pt (T22g): nonzero only on
    /// zero-advance combining marks.
    pub x_offset_pt: f64,
    /// The automatic space after the glyph, in twips (I-08 amendment, law
    /// L-SCRIPTGAP, R-03), zero at the end of a line, plus what gives the
    /// last glyph of a stretch its width back under a negative tracking
    /// (law L-TRACKEND, R-03).
    pub gap_tw: i32,
    /// Whether the glyph is Chinese, Japanese or Korean text, which a
    /// justified line widens (law L-EASTJUSTIFY, R-03).
    pub east_asian: bool,
}

/// The numbering marker of a paragraph's first line (T16c): the
/// shaped level text ("1.") placed in the hanging zone, at
/// `x_offset_tw` from the box left (negative: the marker leads the
/// text). A fixed prefix - never stretched, never shifted by the
/// `w:jc` law (declared decision, ratifica differita).
#[derive(Debug, Clone)]
pub struct MarkerRun {
    /// The marker's run data (font, size, color).
    pub run: LineRun,
    /// The shaped marker glyphs, in order (the `run` field of each
    /// is unused: the marker carries one run).
    pub glyphs: Vec<LineGlyph>,
    /// The ActualText spans of the marker (T22g): indices address
    /// `glyphs`, like the placed run's. A level text can carry
    /// precomposed letters (a custom `lvlText` is free text), so the
    /// marker walks the decomposition law like every line.
    pub actual: Vec<LineActualSpan>,
    /// The shaped marker's own line metrics (T28v, ratifica
    /// differita): the marker is a real run on the line it leads,
    /// so these join the R-02 metrics of that line (field-wise max).
    pub marker_metrics: LineMetrics,
    /// X offset from the box left, in twips: `-hanging` of the
    /// level (golden law L1, `TMP\t16\passo0\word-level-report.txt`)
    /// or `+firstLine` of a firstLine level (DOCX-NEW causa 13,
    /// golden L2-16) - relative to the THREAD left on arrival, the
    /// caller rebases it onto the receiving line's box (the
    /// synthetic numbering first box carries the tab pen).
    pub x_offset_tw: i32,
    /// The advance of one space in the marker's face and size
    /// (DOCX-NEW causa 13, law L-NUMTAB): the `w:suff space`
    /// separator glues exactly one space past the marker's pen end
    /// (golden L5-60). Zero for the other separators.
    pub space_tw: i32,
    /// The picture drawn in place of the glyphs, with its width (law
    /// L-PICBULLET, R-05).
    pub picture: Option<(usize, i32)>,
}

/// The height of a picture bullet and the room at each of its sides (law
/// L-PICBULLET, R-05): 278 hundredths of a millimetre and 10 twips.
pub(crate) const PICTURE_BULLET_TW: i32 = 158;
pub(crate) const PICTURE_ROOM_TW: i32 = 10;

/// One tab anchor (T18c): the x offset, in twips relative to the
/// line box, where the glyph span starting at `glyph_index` sits -
/// the leader run at the pen, the right-aligned post at the stop.
/// [`MarkerRun`] precedent: an anchored span is never stretched by
/// the justify law and never shifted by `w:jc` - the tab law owns
/// its x.
#[derive(Debug, Clone, Copy)]
pub struct LineAnchor {
    /// Index into `ComposedLine::glyphs` where the anchored span
    /// starts (always a run boundary: leader and post are runs of
    /// their own).
    pub glyph_index: usize,
    /// X offset from the line box left, in twips.
    pub x_offset_tw: i32,
}

/// One image span of the line being placed (T19): the interned
/// XObject index plus the drawn box, in twips. The image always
/// sits alone on its line (mixed text+image is a declared lacuna),
/// so the span list never competes with the glyphs. T30e: an image
/// of a TAB flow carries its anchor - the left offset from the
/// line box where the stop placed it (the letter's signature); the
/// placement honors it instead of the `w:jc` law.
#[derive(Debug, Clone)]
pub struct LineImage {
    /// Index into `RenderDocument::images`.
    pub image: usize,
    /// Drawn width in twips (the `wp:extent` law: `round(EMU/635)`).
    pub width_tw: i32,
    /// Drawn height in twips.
    pub height_tw: i32,
    /// T30e: the tab-flow anchor - the left offset from the line
    /// box left, in twips. `None` on every ordinary image line (the
    /// `w:jc` law owns the placement).
    pub x_offset_tw: Option<i32>,
    /// L-IMGFLOW (R-30): the offset is a place in the row of texts and
    /// images, which the alignment moves as a whole; a tab keeps its stop.
    /// The number of glyphs before the image (law L-IMGJUST).
    pub in_row: Option<usize>,
    /// T31q-A2 (the arXiv figure tables): the `wp:inline` wrap
    /// distances in twips - an ABSENT attribute carries the
    /// reference's default 9 pt (180 tw) per side. The image
    /// composes as a padded object (extent + distL + distR): the
    /// `w:jc` placement centers the padded box with the image at
    /// `+dist_left` inside, and a padded object wider than the line
    /// box clamps at `box_left + dist_left`. Zero when the
    /// attributes were explicit (the plain T19 law).
    pub dist_left_tw: i32,
    pub dist_right_tw: i32,
    /// L-SRCRECT (G3, law 4): the frame extensions of the blip's
    /// `a:srcRect` crop, computed by [`crop_extents`] on the
    /// extent; `None` is the plain T19 image. The crop never
    /// touches the line metrics or the placement (the extent is the
    /// layout box, measured); the placement copies it onto the
    /// render image.
    pub crop: Option<ImageCrop>,
}

/// One ActualText span of a composed line (T22g, ratifica
/// differita): the glyph range `[start, end)` of a `ccmp`
/// decomposition group - a base plus its combining marks sharing
/// one cluster - and the cluster text. The group carries no
/// ToUnicode entry: the render wraps it in a `/Span<</ActualText>>`
/// carrying the text, the mirror of the golden master (probe
/// `TMP\t22\fix3\loprobe.py`: the reference CMaps leave the mark
/// cid unmapped and poppler extracts the NFC cluster from the
/// span).
#[derive(Debug, Clone)]
pub struct LineActualSpan {
    /// First glyph index of the group (its base).
    pub start: usize,
    /// One past the last glyph index (the group's last mark).
    pub end: usize,
    /// The covered cluster text (as the source document has it).
    pub text: String,
}

/// One label use of a composed line (T22g fix4, ratifica differita):
/// the glyph index a ToUnicode label can attach to - a naked glyph
/// covers itself, a decomposition group covers its base - and the
/// text of that use. The label race ([`crate::labels`]) walks the
/// uses in painting order to decide which naked uses mismatch their
/// face's first-use label and re-anchor (the LO emission law,
/// `TMP\t22\fix3\order.txt`).
#[derive(Debug, Clone)]
pub struct LineUse {
    /// Index into `ComposedLine::glyphs`: the naked glyph itself, or
    /// the BASE of a decomposition group.
    pub index: usize,
    /// The text of the use: the naked glyph's cluster, or the
    /// group's whole cluster text.
    pub text: String,
}

/// One composed line ready for placement: the run and glyph data of
/// a broken line plus what the `w:jc` law needs. Built by the
/// composition walk; placed by [`place_line`].
#[derive(Debug, Clone)]
pub struct ComposedLine {
    /// Resolved paragraph alignment (`w:jc`).
    pub alignment: Alignment,
    /// Whether the line closes its paragraph (R-03 `ParagraphEnd`):
    /// the justify exemption. A line closed by a space, a hyphen
    /// division or an emergency cut is still stretched.
    pub last_line: bool,
    /// L-COMPR-LAST (G3 math laws, verbale
    /// `TMP\g3\diag-math\verbale.md` legge 1) + MODE-15 (errata
    /// T28x-e): the line only fits through the justified-compression
    /// budget - the break accepted it overfull within the budget of
    /// its own spaces (a T30d `ParagraphEndCompressed` close, a
    /// graft merge accepted through the merged budget, or a
    /// mid-paragraph space admission). The placement squeezes such a
    /// line by the NEGATIVE e-rule instead of exempting it: the
    /// golden master compresses the spaces to the filo (the L6-240
    /// title probes), never lets the ink pend past the margin.
    pub compressed: bool,
    /// The numbering marker of the paragraph's first line (T16c):
    /// `None` on every other line and on every paragraph whose
    /// level does not count in decimal.
    pub marker: Option<MarkerRun>,
    /// The tab anchors of the line (T18c): the leader and post
    /// spans the tab law pins to the pen and the stop. Empty on
    /// every line without an honored tab.
    pub anchors: Vec<LineAnchor>,
    /// The runs present in the line, indexed by `LineGlyph::run`.
    pub runs: Vec<LineRun>,
    /// The glyphs of the line, in order (the breaking space is not
    /// part of the range, I-05).
    pub glyphs: Vec<LineGlyph>,
    /// The ActualText spans of the line (T22g, ratifica differita):
    /// the glyph ranges of the `ccmp` decomposition groups. Indices
    /// address `glyphs`; the placement translates them into the
    /// placed runs' local indices.
    pub actual: Vec<LineActualSpan>,
    /// The label uses of the line (T22g fix4, ratifica differita):
    /// every naked glyph and every decomposition group, in order.
    /// The label race walks them in painting order to find the
    /// naked uses that mismatch their face's first-use label - the
    /// extra re-anchor set of [`place_line_reanchors`].
    pub uses: Vec<LineUse>,
    /// The image spans of the line (T19): empty on every text line.
    pub images: Vec<LineImage>,
    /// The math zones of the line (T27b, R-16 Q2): the composed
    /// boxes with pens normalized to the ink origin - the placement
    /// shifts them onto the page like the image spans. Empty on
    /// every line without a zone (a zone always sits alone, like an
    /// image).
    pub math: Vec<RenderMath>,
    /// The checkbox squares of the line (G3, law L-FORMCHECK): one
    /// mark per checkbox atom that flowed into the line, carrying
    /// the square geometry relative to the atom's pen and the line
    /// baseline. Empty on every line without a legacy form checkbox.
    pub checkboxes: Vec<CheckBoxMark>,
    /// Effective line width in pt: internal spaces included,
    /// breaking space excluded (I-05 `Line::width_pt`).
    pub width_pt: f64,
    /// Centring width (G3 L-CENTRE): the line without its trailing
    /// space glyphs. `None` = centre on `width_pt`.
    pub centre_pt: Option<f64>,
}

/// One checkbox square of a composed line (G3, law L-FORMCHECK,
/// `TMP\g3\formcheck\verbale.md`): the square of a legacy `w:checkBox`
/// atom, in line coordinates - the horizontal measured from the
/// ATOM'S PEN (the placement adds the line origin), the vertical from
/// the line baseline. The law: the atom advances the control font's
/// lineHeight W (hhea asc+gap+desc at the run size, whole twips), the
/// square is W minus 50 tw per side, inset 25 tw from the atom's pen
/// and from the box top `round(ascent x 20) - 25` above the baseline.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CheckBoxMark {
    /// The line-glyph index of the checkbox atom (its synthetic NBSP).
    pub glyph_index: usize,
    /// The square's left edge from the atom's pen, in twips (the
    /// 25-tw inset).
    pub dx_tw: i32,
    /// The square's top above the line baseline, in twips (positive
    /// up).
    pub top_tw: i32,
    /// The square side in twips.
    pub side_tw: i32,
    /// Whether the checked X rides the square.
    pub checked: bool,
}

/// Places one line in its box (the T22g law, ratifica differita):
/// the golden master keeps an integer pen per run and emits every
/// glyph advance through the per-mille law on the integer pen step.
///
/// - the line origin is the box left plus 2 twips (the measured
///   calibration) and the `w:jc` shift (center splits the slack,
///   right takes it all, rounded to the twip);
/// - per run the pen walks in exact twip rationals:
///   `contrib = (units*2*t + tracking_tw*upem) / upem` with
///   `t = round(S*10)`; the integer step is `A + w` (`A` the floor
///   of the contrib, `w` the carry of the accumulated fraction);
/// - the emitted advance is the per-mille law V1f on the integer
///   step `tl = A + w + stretch` (see [`law_advance`]) - but a base
///   followed by a mark emits its plain `W` advance;
/// - a zero-advance mark does not move the pen: it renders at the
///   pen plus its x offset and closes the placed-run span; the next
///   glyph re-anchors at `run_origin + floor(pen) + stretch`;
/// - the run origin telescopes: `origin_next = line_origin +
///   floor(pen) + stretch`;
/// - justification (not the last line, gaps present) stretches by
///   the integer e-rule (see [`justify_stretch`]);
/// - the numbering marker keeps natural advances at
///   `box_left + 2 + x_offset_tw`;
/// - lines with tab anchors keep the legacy T12/T18c placement (the
///   whole line is exempt from this law, ENG-12).
///
/// Glyphs group into `PlacedRun`s by contiguous run span; the
/// advances stay f64 pt (R-06: rounding happens at PDF emission),
/// only the origins round to twips.
pub fn place_line(line: &ComposedLine, box_left_tw: i32, box_width_tw: i32) -> Vec<PlacedRun> {
    place_line_reanchors(line, box_left_tw, box_width_tw, &[])
}

/// Places one line with the extra re-anchor set (T22g fix4, ratifica
/// differita): the glyph indices of the naked uses that mismatch
/// their face's first-use label. A set member that is not a cluster
/// base closes the open span before it AND after it - a
/// single-glyph placed run - and the following glyph re-anchors at
/// `run_origin + floor(pen) + stretch`, the same anchor the mark
/// closures use on the CONTINUING pen (the carry never restarts
/// inside a run). The mirror of the golden master's naked
/// `/Span ActualText` emission (`TMP\t22\fix3\footer_ops.txt`).
///
/// An empty set is the plain T22g law: [`place_line`].
pub fn place_line_reanchors(
    line: &ComposedLine,
    box_left_tw: i32,
    box_width_tw: i32,
    extra: &[usize],
) -> Vec<PlacedRun> {
    // G3 SCRIPT-COMPLESSI (law L-BIDI): the RTL-base line lays its
    // blocks right-to-left with the Latin segments going left and
    // the parens of the bordered Latin blocks mirroring. The
    // all-Latin lines (the whole certificate) take the fast path
    // and place untouched.
    let reordered;
    let remapped;
    let (line, extra): (&ComposedLine, &[usize]) = match crate::bidi::visual(line) {
        Some(visual) => {
            let extra_mapped: Vec<usize> = extra
                .iter()
                .map(|index| visual.index.get(*index).copied().unwrap_or(*index))
                .collect();
            remapped = extra_mapped;
            reordered = visual.line;
            (&reordered, remapped.as_slice())
        }
        None => (line, extra),
    };
    if !line.anchors.is_empty() {
        return place_line_legacy(line, box_left_tw, box_width_tw, extra);
    }
    place_line_law(line, box_left_tw, box_width_tw, extra)
}

/// A zero-advance combining mark (T22g): the GPOS-anchored glyph
/// that renders at the pen without moving it.
fn is_mark(glyph: &LineGlyph) -> bool {
    glyph.advance_units == 0 && glyph.x_offset_pt != 0.0
}

/// Translates the line's ActualText spans into the local indices of
/// one placed run covering the line glyphs `[first, end)` (T22g). A
/// decomposition group never crosses a placed-run boundary: the
/// placement law closes the run span before the group's base and
/// after the group's last mark, the legacy law splits at run
/// boundaries only.
fn local_spans(line: &ComposedLine, covered: Range<usize>, extra: &[usize]) -> Vec<ActualTextSpan> {
    let Range { start: first, end } = covered;
    let mut spans: Vec<ActualTextSpan> = line
        .actual
        .iter()
        .filter(|span| span.start >= first && span.end <= end)
        .map(|span| ActualTextSpan {
            start: span.start - first,
            end: span.end - first,
            text: span.text.clone(),
        })
        .collect();
    // L-HYPHEN2010 (G3 lotto 27): a NAKED U+2010 use extracts
    // VERBATIM through its own single-glyph ActualText span. The
    // golden master's mechanism is not a CMap entry - its ToUnicode
    // maps the shared hyphen gid to U+002D exactly like the
    // first-write-wins note here does, and the reference wraps the
    // glyph's show op in `/Span<</ActualText<FEFF2010>>> BDC ... Tj
    // EMC` (all four L4-145 channel sites, probe
    // `TMP\g3\hyph2010\step0b_actualtext.py`). The per-use cluster
    // text lives in `ComposedLine::uses` (T22g fix4), so the span is
    // synthesized at this translation point - the only place where
    // the use index and the placed run's local range meet. A use
    // covered by a decomposition group never duplicates it: the
    // group owns the extraction. The gid's ToUnicode note stays
    // untouched (the golden's own CMap keeps '-'); a document whose
    // first hyphen-family note is the U+2010 cluster is a declared
    // lacuna (zero instances in the park, census
    // `TMP\g3\hdranchor-bis\census2010.txt`).
    // L-SHAREDGLYPH (R-10): so does every use the label race set apart,
    // whose glyph a different character of the font already names.
    for u in &line.uses {
        let shared = extra.contains(&u.index) && !u.text.chars().all(is_invisible);
        let own_text = u.text == "\u{2010}" || shared;
        if !own_text || u.index < first || u.index + 1 > end {
            continue;
        }
        if line
            .actual
            .iter()
            .any(|span| span.start <= u.index && u.index < span.end)
        {
            continue;
        }
        spans.push(ActualTextSpan {
            start: u.index - first,
            end: u.index + 1 - first,
            text: u.text.clone(),
        });
    }
    spans.sort_by_key(|span| span.start);
    spans
}

/// The characters without ink or width: the zero width ones, the joiners
/// and the marks of direction.
fn is_invisible(character: char) -> bool {
    matches!(
        character,
        '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}'
    )
}

/// `t = round-half-away(S * 10)` on the EXACT value of the size
/// double (T22g): the law multiplies the size the shaper consumed,
/// not its decimal print. The practical sizes (half points, tenths
/// of the vertAlign law) make the product an integer; the exact
/// decomposition keeps the rounding honest for every other double.
fn t_multiplier(size_pt: f64) -> i64 {
    let bits = size_pt.to_bits();
    let sign: i64 = if bits >> 63 == 0 { 1 } else { -1 };
    let biased = ((bits >> 52) & 0x7ff) as i64;
    let mantissa = (bits & 0x000f_ffff_ffff_ffff) as i128;
    let (m, e) = if biased == 0 {
        (mantissa, -1074i64)
    } else {
        (mantissa | 0x0010_0000_0000_0000, biased - 1075)
    };
    // S * 10 = m * 5 * 2^(e+1), rounded half away from zero. Sizes
    // below 2^-60 round to zero; absurd magnitudes saturate.
    let n = m * 5;
    let shift = e + 1;
    if shift <= -60 {
        return 0;
    }
    if shift >= 64 {
        return sign.saturating_mul(i64::MAX);
    }
    let value = if shift >= 0 {
        n << shift
    } else {
        let d = 1i128 << -shift;
        let q = n / d;
        let r = n % d;
        q + i128::from(2 * r >= d)
    };
    sign * i64::try_from(value).unwrap_or(i64::MAX)
}

/// The natural advance of a line's stretchable spaces, in pt
/// (L-COMPR-LAST): the budget base of the graft merge - the merged
/// line may exceed its box by `K_JUSTIFY_COMPRESSION` of this sum.
pub fn stretchable_advance_sum_pt(line: &ComposedLine) -> f64 {
    line.glyphs
        .iter()
        .filter(|glyph| glyph.stretchable)
        .map(|glyph| glyph.advance_pt)
        .sum()
}

/// The per-mille advance law (T22g fix3, unified on all the
/// black-box evidence: sci-01 title/subtitle 152/152 in
/// `law-validate.txt` AND the com-10 untracked body 8167/0 in
/// `com10-verify.txt`): on the integer pen step `t_layout` (natural
/// floor `a` plus the carry and the stretch), with `w_pm` the
/// glyph's per-mille width, `x = 50/S*t_layout - w_pm` rounded half
/// away from zero to `r`, the emitted adjustment rides on the step
/// when the rounded excess reaches one per-mille (`r >= 1` ->
/// `r - 1`, the tracked emission), else it is the plain round
/// (`r <= 0` -> `r`, the deficit side). This replaces the V1f
/// carry-dependent clamp, which falsified the tracked titles (gate
/// raster-L3 red). The V1f order (the quotient first, the
/// subtraction after, both in f64) is the only verified one - do
/// not reorder; the exact zeros of the law-neutral glyphs are safe
/// (x ~ +-1e-13 rounds to r = 0 either way).
fn law_advance(size_pt: f64, w_pm: i64, t_layout: i64) -> i64 {
    let x = 50.0 / size_pt * t_layout as f64 - w_pm as f64;
    let r = x.round() as i64;
    let adj = if r >= 1 { r - 1 } else { r };
    w_pm + adj
}

/// What a glyph adds to the pen after its own width: the tracking of its
/// run and its own `gap_tw`.
fn glyph_tracking(glyph: &LineGlyph, tracking_tw: i32) -> i32 {
    tracking_tw + glyph.gap_tw
}

/// The whole twips `natural_tw` of a run take under its text scale; its
/// tracking and its stretch join after the scale (law L-WTRACK, R-24).
fn scaled_tw(natural_tw: i64, run: &LineRun) -> i64 {
    if run.scale == 1.0 {
        natural_tw
    } else {
        (natural_tw as f64 * run.scale).round() as i64
    }
}

/// The natural width of the glyphs before `before`, floored per run.
fn natural_pen_tw(line: &ComposedLine, before: usize) -> i32 {
    let mut sums: Vec<(i64, i64)> = vec![(0, 0); line.runs.len()];
    for glyph in &line.glyphs[..before.min(line.glyphs.len())] {
        let run = &line.runs[glyph.run];
        let sum = &mut sums[glyph.run];
        sum.0 += i64::from(glyph.advance_units) * 2 * t_multiplier(run.size_pt);
        sum.1 += i64::from(glyph_tracking(glyph, run.tracking_tw));
    }
    let widths = sums.iter().zip(&line.runs).map(|(&(units, tracked), run)| {
        scaled_tw(units.div_euclid(i64::from(run.units_per_em)), run) + tracked
    });
    widths.sum::<i64>() as i32
}

/// The per-glyph justify stretch of one line (T22g, verbale section
/// 9): the integer e-rule. `e = floor((box_width + 1 - N)/ng)` with
/// `N` the sum over runs of the floored natural pen over the
/// content glyphs; each gap (the letter before a space run, the
/// last space of the run) splits it as
/// `e_l = floor(e/2 + phi after the letter)`, `e_s = e - e_l`. The
/// last glyph of the line is never stretched.
fn justify_stretch(line: &ComposedLine, box_width_tw: i32) -> Vec<i32> {
    let glyphs = &line.glyphs;
    let mut stretch = vec![0i32; glyphs.len()];
    // L-COMPR-LAST: the compressed line bypasses the last-line
    // exemption - it renders SQUEEZED (the negative e-rule below),
    // never natural (the old engine let the T30d close pend past
    // the margin, the p7a probe: 552.63 against a 549 filo).
    let distributed = line.alignment == Alignment::Distribute;
    if !(distributed || line.alignment == Alignment::Justify)
        || (line.last_line && !line.compressed && !distributed)
        || glyphs.is_empty()
    {
        return stretch;
    }

    // T29c v2: the inline zones are not glyphs - the stretch budget
    // is the box minus their widths (the text fills the box AROUND
    // the zones, the LibreOffice law).
    let zone_width_tw: i32 = line
        .math
        .iter()
        .filter_map(|zone| zone.graft.as_ref().map(|graft| graft.width_tw))
        .sum();
    // L-JTAB (G3, the esr06 author blocks): the tab anchors
    // partition the line into segments and each anchor's TAB JUMP
    // leaves the budget too - the anchored post stretches against
    // its own room ([anchor, box right]). The jump is the anchor
    // offset minus the natural pen at the anchor; the anchors sit
    // at run boundaries (T18c), so the pen is the sum of the
    // completed runs' floored natural widths.
    // L-IMGJUST (R-30): in a row of texts and images the room the last
    // image ends with, less the text before it, is no space to share.
    let row_end = line
        .images
        .iter()
        .filter_map(|image| Some((image.in_row?, image.x_offset_tw? + image.width_tw)))
        .max();
    let jumps_tw: i32 = if let Some((before, end_tw)) = row_end {
        end_tw - natural_pen_tw(line, before)
    } else if line.anchors.is_empty() {
        0
    } else {
        let mut jumps = 0i32;
        let mut pen_total: i64 = 0;
        let mut cur_run: Option<usize> = None;
        let mut pen_num: i64 = 0;
        let mut pen_den: i64 = 1;
        let mut tracked: i64 = 0;
        for (i, glyph) in line.glyphs.iter().enumerate() {
            if cur_run != Some(glyph.run) {
                if let Some(run) = cur_run {
                    pen_total += scaled_tw(pen_num.div_euclid(pen_den), &line.runs[run]) + tracked;
                }
                cur_run = Some(glyph.run);
                pen_den = i64::from(line.runs[glyph.run].units_per_em);
                pen_num = 0;
                tracked = 0;
            }
            for anchor in &line.anchors {
                if anchor.glyph_index == i {
                    jumps += anchor.x_offset_tw - pen_total as i32;
                }
            }
            let run = &line.runs[glyph.run];
            let t = t_multiplier(run.size_pt);
            pen_num += i64::from(glyph.advance_units) * 2 * t;
            tracked += i64::from(glyph_tracking(glyph, run.tracking_tw));
        }
        jumps
    };
    let box_width_tw = box_width_tw - zone_width_tw - jumps_tw;

    // The content range: everything but a trailing stretchable
    // glyph (its stretch could not move any ink).
    // An image closes the line like a letter, and parts the spaces at its
    // sides (L-IMGJUST).
    let beside_image = |index: usize| {
        let mut images = line.images.iter();
        images.any(|image| image.in_row == Some(index))
    };
    let closed = beside_image(glyphs.len());
    let content = glyphs.len() - usize::from(!closed && glyphs[glyphs.len() - 1].stretchable);
    // L-SPACINGEND (R-03): the spacing behind the last letter goes past
    // the margin.
    let last = content.checked_sub(1).filter(|_| !closed);
    let box_width_tw =
        box_width_tw + last.map_or(0, |at| line.runs[glyphs[at].run].tracking_tw.max(0));

    // The gaps: a run of stretchable glyphs inside the content,
    // with a non-mark letter before it.
    let mut gaps: Vec<(Option<usize>, usize)> = Vec::new();
    let mut m = 0usize;
    while m < content {
        if glyphs[m].stretchable {
            let mut j = m;
            while j < content && glyphs[j].stretchable && (j == m || !beside_image(j)) {
                j += 1;
            }
            if beside_image(m) {
                gaps.push((None, j - 1));
            } else if j < content || closed {
                let mut li = m as isize - 1;
                while li >= 0 && is_mark(&glyphs[li as usize]) {
                    li -= 1;
                }
                if li >= 0 {
                    gaps.push((Some(li as usize), j - 1));
                }
            }
            m = j;
        } else {
            m += 1;
        }
    }
    // L-EASTJUSTIFY (R-03, `sonda361.py`): every East Asian glyph takes a
    // share too, and so does the glyph before one, a space between them
    // aside. The space keeps its own.
    let mut shares: Vec<usize> = Vec::new();
    if !line.compressed {
        shares.extend((0..content.saturating_sub(1)).filter(|&i| {
            let next = glyphs[i + 1..content].iter().find(|g| !g.stretchable);
            !glyphs[i].stretchable
                && !is_mark(&glyphs[i + 1])
                && (glyphs[i].east_asian || next.is_some_and(|next| next.east_asian))
        }));
    }
    if gaps.is_empty() && shares.is_empty() {
        return stretch;
    }

    // N: per-run floor sums over the content glyphs (the exact
    // rationals share the run's upem denominator, so the sum stays
    // integral in the numerator).
    let mut run_sums: Vec<Option<(i64, i64, i64)>> = vec![None; line.runs.len()];
    for glyph in &glyphs[..content] {
        let run = &line.runs[glyph.run];
        let upem = i64::from(run.units_per_em);
        let t = t_multiplier(run.size_pt);
        let entry = run_sums[glyph.run].get_or_insert((0, upem, 0));
        entry.0 += i64::from(glyph.advance_units) * 2 * t;
        entry.2 += i64::from(glyph_tracking(glyph, run.tracking_tw));
    }
    let n_total: i64 = run_sums
        .iter()
        .zip(&line.runs)
        .filter_map(|(sums, run)| sums.map(|sums| (sums, run)))
        .map(|((num, den, tracked), run)| scaled_tw(num.div_euclid(den), run) + tracked)
        .sum();
    let ng = (gaps.len() + shares.len()) as i64;
    // L-COMPR-LAST + MODE-15: the compressed line's e goes NEGATIVE -
    // the squeeze to the need (the floor budget already gated the
    // break, so the arithmetic cannot cross it); every other
    // justified line keeps the T22g clamp (the ragged exemption
    // below).
    let e = if line.compressed {
        (i64::from(box_width_tw) + 1 - n_total).div_euclid(ng)
    } else {
        (i64::from(box_width_tw) + 1 - n_total)
            .div_euclid(ng)
            .max(0)
    };
    // MODE-15 (errata T28x-e, the P-H probe `p_glyphsqueeze.py`): a
    // SQUEEZED line never compresses the `...` glyphs - their
    // adjustment sum measures 0.000 while the spaces, letters and
    // periods compress. A gap whose letter is an ellipsis keeps it
    // natural: the whole e rides on the gap's space. The stretch
    // side (e >= 0) is untouched - the T22g law the corpus pins.
    let ellipsis_gap = |li: usize| {
        e < 0
            && line
                .uses
                .iter()
                .any(|used| used.index == li && used.text.contains('\u{2026}'))
    };

    // The phi after every glyph (the run-continued pen; marks add
    // nothing), kept as numerators over the run's upem.
    let mut phi_after = vec![0i64; glyphs.len()];
    let mut cur_run: Option<usize> = None;
    let mut pen_num: i64 = 0;
    let mut pen_den: i64 = 1;
    for (i, glyph) in glyphs.iter().enumerate() {
        if cur_run != Some(glyph.run) {
            cur_run = Some(glyph.run);
            pen_num = 0;
            pen_den = i64::from(line.runs[glyph.run].units_per_em);
        }
        if !is_mark(glyph) {
            let run = &line.runs[glyph.run];
            let t = t_multiplier(run.size_pt);
            pen_num += i64::from(glyph.advance_units) * 2 * t
                + i64::from(glyph_tracking(glyph, run.tracking_tw)) * pen_den;
        }
        phi_after[i] = pen_num.rem_euclid(pen_den);
    }

    for &(li, si) in &gaps {
        let Some(li) = li else {
            stretch[si] = e as i32;
            continue;
        };
        // e_l = floor(e/2 + phi) with phi = phi_num/upem:
        // floor((e*upem + 2*phi_num) / (2*upem)). The ellipsis
        // letter of a squeezed gap takes 0 (MODE-15): the space
        // carries the whole e.
        let upem = i64::from(line.runs[glyphs[li].run].units_per_em);
        let e_l = if ellipsis_gap(li) {
            0
        } else {
            (e * upem + 2 * phi_after[li]).div_euclid(2 * upem)
        };
        stretch[li] = e_l as i32;
        stretch[si] = (e - e_l) as i32;
    }
    if !shares.is_empty() {
        // Each stretch of one run takes the whole twips of its shares; what
        // they leave over the glyphs stands at its end.
        let slack = (i64::from(box_width_tw) + 1 - n_total).max(0);
        let mut slots = vec![0i64; content];
        for &i in shares.iter().chain(gaps.iter().map(|(_, si)| si)) {
            slots[i] += 1;
        }
        for &i in &shares {
            stretch[i] += e as i32;
        }
        let mut taken = 0i64;
        for i in 0..content - 1 {
            taken += slots[i];
            if glyphs[i].run != glyphs[i + 1].run {
                stretch[i] += (taken * slack / ng - taken * e) as i32;
                taken = 0;
            }
        }
    }
    // The last glyph is never stretched.
    if !closed {
        let last = stretch.len() - 1;
        stretch[last] = 0;
    }
    stretch
}

/// Emits one placed run out of the open span (T22g fix3): takes the
/// accumulated glyphs, closes the span at `origin`.
fn push_span(
    placed: &mut Vec<PlacedRun>,
    line: &ComposedLine,
    run: &LineRun,
    origin: i32,
    covered: Range<usize>,
    extra: &[usize],
    span_glyphs: &mut Vec<PlacedGlyph>,
) {
    placed.push(PlacedRun {
        font: run.font,
        size_pt: run.size_pt,
        x_tw: Twips::new(origin),
        color: run.color,
        underline: run.underline,
        highlight: run.highlight,
        baseline_offset_tw: Twips::new(run.baseline_offset_tw),
        glyphs: std::mem::take(span_glyphs),
        spans: local_spans(line, covered, extra),
        revision: run.revision,
        text_scale: run.glyph_scale,
    });
}

/// The width a line has for its alignment (law L-ENDHANG, R-05): the blanks
/// that end it hang. A line that took a zone or an image after its text
/// keeps the whole width.
fn end_width_pt(line: &ComposedLine) -> f64 {
    if line.math.is_empty() && line.images.is_empty() {
        line.centre_pt.unwrap_or(line.width_pt)
    } else {
        line.width_pt
    }
}

/// The T22g walk (see [`place_line_reanchors`]).
fn place_line_law(
    line: &ComposedLine,
    box_left_tw: i32,
    box_width_tw: i32,
    extra: &[usize],
) -> Vec<PlacedRun> {
    let mut placed = Vec::new();
    let box_width_pt = f64::from(box_width_tw) / 20.0;
    let centre_slack_pt = box_width_pt - line.centre_pt.unwrap_or(line.width_pt);
    let shift_pt = match line.alignment {
        Alignment::Center => centre_slack_pt / 2.0,
        Alignment::Right => box_width_pt - end_width_pt(line),
        _ => 0.0,
    };
    // The numbering marker (T16c): a fixed prefix of the first line
    // - never stretched, sitting in the hanging zone before the text
    // origin. It follows the `w:jc` shift of the text (L-MARKERALIGN:
    // marker = text origin - hanging for center and right too), and
    // it renders even when the line carries no glyph of its own (an
    // empty numbered paragraph: the marker is real text, declared
    // decision).
    if let Some(marker) = &line.marker
        && !marker.glyphs.is_empty()
    {
        let glyphs = marker
            .glyphs
            .iter()
            .map(|glyph| PlacedGlyph {
                id: glyph.id,
                advance_pt: glyph.advance_pt,
                x_offset_pt: 0.0,
            })
            .collect();
        // The marker glyphs map one-to-one onto the placed run, so
        // its spans translate unchanged.
        let spans = marker
            .actual
            .iter()
            .map(|span| ActualTextSpan {
                start: span.start,
                end: span.end,
                text: span.text.clone(),
            })
            .collect();
        placed.push(PlacedRun {
            font: marker.run.font,
            size_pt: marker.run.size_pt,
            x_tw: Twips::new(box_left_tw + 2 + round_twips(shift_pt) + marker.x_offset_tw),
            color: marker.run.color,
            underline: marker.run.underline,
            highlight: marker.run.highlight,
            baseline_offset_tw: Twips::new(marker.run.baseline_offset_tw),
            glyphs,
            spans,
            revision: marker.run.revision,
            text_scale: marker.run.glyph_scale,
        });
    }
    if line.glyphs.is_empty() {
        return placed;
    }

    // The biased origin: the measured +2 twips calibration.
    let line_origin = box_left_tw + 2 + round_twips(shift_pt);

    let stretch = justify_stretch(line, box_width_tw);
    let glyphs = &line.glyphs;

    // T29c: the inline math zones of this line - the pen skips each
    // zone's width at the glyph index it follows (the graft
    // boundaries always sit at run starts: the grafted text joins
    // as fresh run entries).
    let grafts: Vec<(usize, i32)> = line
        .math
        .iter()
        .filter_map(|zone| {
            zone.graft
                .as_ref()
                .map(|graft| (graft.after, graft.width_tw))
        })
        .collect();

    // The walk: per run, spans split at marks and re-anchor at every
    // cluster base. The pen is an exact rational `pen_num / upem`;
    // the run origin telescopes.
    let mut origin_cursor = line_origin;
    let mut i = 0usize;
    while i < glyphs.len() {
        for (after, width_tw) in &grafts {
            if *after == i {
                origin_cursor += *width_tw;
            }
        }
        let run_index = glyphs[i].run;
        let run = &line.runs[run_index];
        let upem = i64::from(run.units_per_em);
        let size = run.size_pt;
        let t = t_multiplier(size);
        let run_origin = origin_cursor;
        let mut pen_num: i64 = 0;
        // The tracking and the justify stretch, both outside the scale.
        let mut stretch_run: i64 = 0;
        let mut span_origin: Option<i32> = None;
        let mut span_glyphs: Vec<PlacedGlyph> = Vec::new();

        while i < glyphs.len() && glyphs[i].run == run_index {
            let glyph = &glyphs[i];
            if run.zero_ink {
                // L-ZEROINK (G3): the spaces-only run advances the
                // pen - its law contribution and its justify stretch
                // included, the following run's origin telescopes
                // over them - but never emits: no span opens, no
                // glyph joins a placed run (the reference draws no
                // text op for the lone spaces).
                let tracking = i64::from(glyph_tracking(glyph, run.tracking_tw));
                pen_num += i64::from(glyph.advance_units) * 2 * t;
                stretch_run += tracking + i64::from(stretch[i]);
                i += 1;
                continue;
            }
            // L-GROUPANCHOR: the glyphs of one cluster stay in one placed
            // run, anchored at its start and closed at its end.
            let group = line
                .actual
                .iter()
                .find(|span| span.start <= i && i < span.end);
            let within = group.is_some_and(|span| i > span.start);
            let followed_by_mark = match group {
                Some(span) => i + 1 < span.end,
                None => glyphs
                    .get(i + 1)
                    .is_some_and(|next| next.run == run_index && is_mark(next)),
            };
            // A cluster base or a naked label mismatch re-anchors
            // (fix3/fix4): the open span closes BEFORE it and the
            // new span opens at the integer pen - the emitted
            // advances never carry the pen across a cluster boundary
            // or a mismatching `/Span ActualText` use (the reference
            // emits a fresh Tm at both).
            if (followed_by_mark || extra.contains(&i))
                && !within
                && !span_glyphs.is_empty()
                && let Some(origin) = span_origin.take()
            {
                let first = i - span_glyphs.len();
                push_span(
                    &mut placed,
                    line,
                    run,
                    origin,
                    first..i,
                    extra,
                    &mut span_glyphs,
                );
            }
            if span_origin.is_none() {
                let pen_tw = scaled_tw(pen_num.div_euclid(upem), run) + stretch_run;
                span_origin = Some(run_origin + pen_tw as i32);
            }
            if is_mark(glyph) {
                span_glyphs.push(PlacedGlyph {
                    id: glyph.id,
                    advance_pt: 0.0,
                    x_offset_pt: glyph.x_offset_pt,
                });
                // A mark run closes the span after its LAST mark.
                let closes = match group {
                    Some(span) => i + 1 == span.end,
                    None => glyphs
                        .get(i + 1)
                        .is_none_or(|next| next.run != run_index || !is_mark(next)),
                };
                if closes && let Some(origin) = span_origin.take() {
                    let first = i + 1 - span_glyphs.len();
                    push_span(
                        &mut placed,
                        line,
                        run,
                        origin,
                        first..i + 1,
                        extra,
                        &mut span_glyphs,
                    );
                }
                i += 1;
                continue;
            }
            let tracking = i64::from(glyph_tracking(glyph, run.tracking_tw));
            let contrib_num = i64::from(glyph.advance_units) * 2 * t;
            let a = contrib_num.div_euclid(upem);
            let alpha = contrib_num.rem_euclid(upem);
            let phi = pen_num.rem_euclid(upem);
            let carry = i64::from(phi + alpha >= upem);
            pen_num += contrib_num;
            let st = tracking + i64::from(stretch[i]);
            stretch_run += st;
            let scaled = run.scale != 1.0;
            let tl = a + carry + if scaled { 0 } else { st };
            let w_pm = (i64::from(glyph.advance_units) * 1000).div_euclid(upem);
            let d = law_advance(size, w_pm, tl);
            // A base followed by a mark keeps its plain W advance
            // (the mark carries the anchoring as its offset).
            let advance_pt = if followed_by_mark {
                w_pm as f64 * size / 1000.0
            } else {
                d as f64 * size / 1000.0
            };
            // G3 (law L-WSCALE): the `w:w` text scale - LibreOffice
            // multiplies the law-quantized natural advance (the Tm
            // matrix sx), the law's inputs stay natural and the
            // tracking and the stretch join after it (L-WTRACK).
            let advance_pt = if scaled {
                advance_pt * run.scale + st as f64 / 20.0
            } else {
                advance_pt
            };
            span_glyphs.push(PlacedGlyph {
                id: glyph.id,
                advance_pt,
                x_offset_pt: 0.0,
            });
            // A naked label mismatch re-anchors after itself too
            // (fix4): the use renders as a single-glyph span and the
            // following glyph re-anchors at the floor of the
            // continuing pen. A cluster base never takes this path -
            // its mark closes the span instead.
            if (extra.contains(&i) || within)
                && !followed_by_mark
                && let Some(origin) = span_origin.take()
            {
                let first = i + 1 - span_glyphs.len();
                push_span(
                    &mut placed,
                    line,
                    run,
                    origin,
                    first..i + 1,
                    extra,
                    &mut span_glyphs,
                );
            }
            i += 1;
        }
        if let Some(origin) = span_origin.take() {
            let first = i - span_glyphs.len();
            push_span(
                &mut placed,
                line,
                run,
                origin,
                first..i,
                extra,
                &mut span_glyphs,
            );
        }
        // G3 (law L-WSCALE): the run's pen scales with the same
        // factor as its placed advances (the matrix moves the whole
        // run uniformly) - the next run's origin follows.
        let pen_tw = scaled_tw(pen_num.div_euclid(upem), run) + stretch_run;
        origin_cursor = run_origin + pen_tw as i32;
    }
    placed
}

/// The T12/T18c law, kept verbatim for anchored lines (exempt from
/// the T22g placement walk, ENG-12): left lines start at the box left,
/// centered lines split the slack, right lines take it all, justified
/// lines stretch every space glyph - unless the line closes the
/// paragraph (exemption) or carries no space. The T18c tab anchors
/// override the origin of their spans (the leader at the pen, the
/// post at the stop); L-JTAB (G3): the justify stretch is the T22g
/// integer e-rule vector with the tab jumps subtracted from its
/// budget (the anchored post stretches to the margin, the esr06
/// author lines). The numbering marker keeps its pre-T22g origin (the
/// marker+anchor combination never occurs in the corpus; declared
/// decision).
fn place_line_legacy(
    line: &ComposedLine,
    box_left_tw: i32,
    box_width_tw: i32,
    extra: &[usize],
) -> Vec<PlacedRun> {
    let mut placed = Vec::new();
    if let Some(marker) = &line.marker
        && !marker.glyphs.is_empty()
    {
        let glyphs = marker
            .glyphs
            .iter()
            .map(|glyph| PlacedGlyph {
                id: glyph.id,
                advance_pt: glyph.advance_pt,
                x_offset_pt: 0.0,
            })
            .collect();
        let spans = marker
            .actual
            .iter()
            .map(|span| ActualTextSpan {
                start: span.start,
                end: span.end,
                text: span.text.clone(),
            })
            .collect();
        placed.push(PlacedRun {
            font: marker.run.font,
            size_pt: marker.run.size_pt,
            x_tw: Twips::new(box_left_tw + marker.x_offset_tw),
            color: marker.run.color,
            underline: marker.run.underline,
            highlight: marker.run.highlight,
            baseline_offset_tw: Twips::new(marker.run.baseline_offset_tw),
            glyphs,
            spans,
            revision: marker.run.revision,
            text_scale: marker.run.glyph_scale,
        });
    }
    if line.glyphs.is_empty() {
        return placed;
    }
    let slack_pt = f64::from(box_width_tw) / 20.0 - end_width_pt(line);

    // L-JTAB (G3): the anchored line participates in the T22g
    // integer e-rule - the per-glyph stretch vector (with the tab
    // jumps subtracted from its budget inside `justify_stretch`)
    // replaces the legacy float split. Non-justified and last lines
    // keep the all-zero vector: byte-identical placement.
    let stretch = justify_stretch(line, box_width_tw);

    // The origin shift of the whole line (justify acts from the
    // left, like the reference).
    let shift_pt = match line.alignment {
        Alignment::Center => slack_pt / 2.0,
        Alignment::Right => slack_pt,
        _ => 0.0,
    };
    let line_x_tw = box_left_tw + round_twips(shift_pt);

    // L-IMGJUST: the text after an image follows the stretch before it.
    let in_row = line.images.iter().any(|image| image.in_row.is_some());
    let row_stretch_tw = |index: usize| -> i32 {
        if in_row {
            stretch[..index].iter().sum()
        } else {
            0
        }
    };

    let mut cursor_pt = 0.0f64;
    let mut index = 0usize;
    while index < line.glyphs.len() {
        // One contiguous span of one run.
        let run_index = line.glyphs[index].run;
        let run = &line.runs[run_index];
        // T18c: a span starting at an anchor jumps the cursor to
        // the box-relative offset - the leader at the pen, the post
        // at the stop. The anchored span sits at the offset without
        // the `w:jc` shift (its stretch rides the e-rule vector
        // below, the L-JTAB law); the cursor resumes after it so a
        // later span flows on from the anchored ink.
        let anchor = line
            .anchors
            .iter()
            .find(|anchor| anchor.glyph_index == index);
        let anchor = anchor.map(|anchor| anchor.x_offset_tw + row_stretch_tw(index));
        if let Some(offset_tw) = anchor {
            cursor_pt = f64::from(offset_tw) / 20.0;
        }
        // G3 (law L-HFTAB, the jc clause): an anchored span reads
        // the SHIFTED line origin too - a `w:jc` center/right line
        // moves its tab posts with the whole line (sonda4
        // v01/v03/v06, the L4-076 footer). `line_x_tw` equals
        // `box_left_tw` whenever the shift is zero (left and
        // justified lines - the frozen T18c shape, byte-identical),
        // and the post's later runs stay contiguous: they flow from
        // the cursor the anchor set.
        let span_x_tw = if let Some(offset_tw) = anchor {
            line_x_tw + offset_tw
        } else {
            line_x_tw + round_twips(cursor_pt)
        };
        let mut glyphs = Vec::new();
        while index < line.glyphs.len() && line.glyphs[index].run == run_index {
            let glyph = &line.glyphs[index];
            // L-JTAB: the e-rule vector stretches every glyph of the
            // line - the anchored post included, letters and spaces
            // (the gap split gives the letter before a space its own
            // half; the esr06 law: the justified tab line reaches
            // the margin).
            let advance_pt = glyph.advance_pt + f64::from(stretch[index]) / 20.0;
            // L-ZEROINK (G3): the spaces-only run advances the
            // cursor but its glyphs never join a placed run.
            if !run.zero_ink {
                glyphs.push(PlacedGlyph {
                    id: glyph.id,
                    advance_pt,
                    // T22g: a decomposition mark of a tab line keeps its
                    // GPOS offset here too (the legacy law predates the
                    // marks; with `ccmp` on, tab lines can carry them).
                    x_offset_pt: glyph.x_offset_pt,
                });
            }
            cursor_pt += advance_pt;
            index += 1;
        }
        // L-ZEROINK: a run whose every glyph stayed out of the
        // placement (the spaces-only run of an anchored line) emits
        // nothing - the cursor already moved past its spaces.
        if glyphs.is_empty() {
            continue;
        }
        let first = index - glyphs.len();
        placed.push(PlacedRun {
            font: run.font,
            size_pt: run.size_pt,
            x_tw: Twips::new(span_x_tw),
            color: run.color,
            underline: run.underline,
            highlight: run.highlight,
            baseline_offset_tw: Twips::new(run.baseline_offset_tw),
            glyphs,
            spans: local_spans(line, first..index, extra),
            revision: run.revision,
            text_scale: run.glyph_scale,
        });
    }
    placed
}

/// Places the math zones of one line in its box (T27b, R-16): the
/// `w:jc` law of the glyphs and the images applied to the zone's
/// ink box - left lines start at the box left, centered lines split
/// the slack (rounded to the twip), right lines take it all. The
/// atoms' pens are normalized to the zone's ink origin, so the
/// placement adds the box origin to every pen and bar. Empty on
/// every line without a zone.
pub fn place_math(line: &ComposedLine, box_left_tw: i32, box_width_tw: i32) -> Vec<RenderMath> {
    // T29c v2: an inline zone's origin rides the justify stretch of
    // the text before it (the same per-glyph vector the placement
    // walks).
    let stretch = justify_stretch(line, box_width_tw);
    line.math
        .iter()
        .map(|zone| {
            // T29c: an inline zone's atoms were already shifted to
            // their origin at graft time (the +2 twips text-origin
            // bias and the preceding ink included) - the placement
            // adds the box left alone. The `w:jc` law owns the
            // line-owning display zones.
            let origin_tw = match &zone.graft {
                Some(graft) => {
                    let before = stretch
                        .iter()
                        .take(graft.after.min(stretch.len()))
                        .sum::<i32>();
                    box_left_tw + before
                }
                None => {
                    let slack_tw = box_width_tw - zone.width_tw.get();
                    let shift_tw = match line.alignment {
                        Alignment::Center => round_twips(f64::from(slack_tw) / 40.0),
                        Alignment::Right => slack_tw,
                        _ => 0,
                    };
                    box_left_tw + shift_tw
                }
            };
            let mut zone = zone.clone();
            for atom in &mut zone.atoms {
                atom.x_tw = Twips::new(atom.x_tw.get() + origin_tw);
            }
            for bar in &mut zone.bars {
                bar.x0_tw = Twips::new(bar.x0_tw.get() + origin_tw);
                bar.x1_tw = Twips::new(bar.x1_tw.get() + origin_tw);
            }
            zone
        })
        .collect()
}

/// Places the checkbox squares of one line in its box (G3, law
/// L-FORMCHECK): the square's x rides the same line origin the glyph
/// placement computes (the +2-twips bias and the `w:jc` shift on
/// anchor-free lines, the plain shift on the anchored legacy path)
/// plus the float pen at the atom's glyph and the justify stretch
/// before it - the graft pattern of the inline math zones (T29c).
/// The vertical geometry is baseline-relative and passes through
/// unchanged. Empty on every line without a checkbox.
pub fn place_checkboxes(
    line: &ComposedLine,
    box_left_tw: i32,
    box_width_tw: i32,
) -> Vec<RenderCheckBox> {
    if line.checkboxes.is_empty() {
        return Vec::new();
    }
    let box_width_pt = f64::from(box_width_tw) / 20.0;
    let slack_pt = box_width_pt - line.width_pt;
    let shift_pt = match line.alignment {
        Alignment::Center => slack_pt / 2.0,
        Alignment::Right => slack_pt,
        _ => 0.0,
    };
    // The +2-twips text-origin bias of the T22g law; an anchored
    // (tab) line keeps the legacy origin.
    let line_origin = if line.anchors.is_empty() {
        box_left_tw + 2 + round_twips(shift_pt)
    } else {
        box_left_tw + round_twips(shift_pt)
    };
    let stretch = justify_stretch(line, box_width_tw);
    line.checkboxes
        .iter()
        .map(|mark| {
            // The float pen at the atom: the advances of the glyphs
            // before it (the override made the atom's own advance W).
            // L-TABCHECK (R-31): they restart at the last tab stop.
            let anchor = line
                .anchors
                .iter()
                .filter(|anchor| anchor.glyph_index <= mark.glyph_index)
                .max_by_key(|anchor| anchor.glyph_index);
            let from = anchor.map_or(0, |anchor| anchor.glyph_index);
            let pen_pt: f64 = anchor.map_or(0.0, |anchor| f64::from(anchor.x_offset_tw) / 20.0)
                + line.glyphs[from..mark.glyph_index]
                    .iter()
                    .map(|glyph| glyph.advance_pt)
                    .sum::<f64>();
            let stretch_before: i32 = stretch.iter().take(mark.glyph_index).skip(from).sum();
            let x_tw = line_origin + round_twips(pen_pt) + stretch_before + mark.dx_tw;
            RenderCheckBox {
                x_tw: Twips::new(x_tw),
                side_tw: Twips::new(mark.side_tw),
                top_tw: Twips::new(mark.top_tw),
                checked: mark.checked,
            }
        })
        .collect()
}

/// Places the image spans of one line in its box (T19, the `w:jc`
/// law of the glyphs applied to the image box): left lines start at
/// the box left, centered lines split the slack (rounded to the
/// twip, like the glyph origin), right lines take it all. The image
/// bottom sits on the line's baseline - the renderer owns that half
/// of the law. Empty on every text line.
///
/// T31q-A2 (the arXiv figure tables): an image with a nonzero wrap
/// distance composes as a PADDED OBJECT - extent + distL + distR -
/// and the `w:jc` law centers that box with the image at
/// `+dist_left` inside; a padded object wider than the line box
/// CLAMPS at `box_left + dist_left` (the measured overflow case:
/// the 4200-tw figure panels in the 4459-tw cell). A tab-flow image
/// (`x_offset_tw`) keeps its stop anchor verbatim.
pub fn place_images(line: &ComposedLine, box_left_tw: i32, box_width_tw: i32) -> Vec<RenderImage> {
    // L-IMGROW (R-30): the images in the flow stand side by side.
    let padded = |image: &LineImage| image.width_tw + image.dist_left_tw + image.dist_right_tw;
    let row_tw: i32 = line
        .images
        .iter()
        .filter(|image| image.x_offset_tw.is_none())
        .map(padded)
        .sum();
    // L-IMGFLOW (R-30): in a row with a text the image follows the shift of
    // the line; a tab keeps its stop.
    let slack_pt = (f64::from(box_width_tw) / 20.0 - line.width_pt).max(0.0);
    let shift_pt = match line.alignment {
        Alignment::Center => slack_pt / 2.0,
        Alignment::Right => slack_pt,
        _ => 0.0,
    };
    let stretch = if line.images.iter().any(|image| image.in_row.is_some()) {
        justify_stretch(line, box_width_tw)
    } else {
        Vec::new()
    };
    let mut pen_tw = 0;
    let label = line.marker.as_ref().and_then(|label| {
        let (image, width_tw) = label.picture?;
        let x_tw = box_left_tw + round_twips(shift_pt) + label.x_offset_tw + PICTURE_ROOM_TW;
        Some(RenderImage {
            image,
            x_tw: Twips::new(x_tw),
            y_tw: Twips::new(0),
            width_tw: Twips::new(width_tw),
            height_tw: Twips::new(PICTURE_BULLET_TW),
            floating: false,
            behind_doc: false,
            crop: None,
        })
    });
    line.images
        .iter()
        .map(|image| {
            let x_tw = match image.x_offset_tw {
                Some(offset) if image.in_row.is_some() => {
                    let before = image.in_row.unwrap_or(0).min(stretch.len());
                    let stretch_tw: i32 = stretch[..before].iter().sum();
                    box_left_tw + offset + round_twips(shift_pt) + stretch_tw
                }
                Some(offset) => box_left_tw + offset,
                None => {
                    let slack_tw = (box_width_tw - row_tw).max(0);
                    let shift_tw = match line.alignment {
                        Alignment::Center => round_twips(f64::from(slack_tw) / 40.0),
                        Alignment::Right => slack_tw,
                        _ => 0,
                    };
                    let dist_tw = match line.alignment {
                        Alignment::Left | Alignment::Justify | Alignment::Distribute => 0,
                        _ => image.dist_left_tw,
                    };
                    let x_tw = box_left_tw + shift_tw + pen_tw + dist_tw;
                    pen_tw += padded(image);
                    x_tw
                }
            };
            RenderImage {
                image: image.image,
                x_tw: Twips::new(x_tw),
                y_tw: Twips::new(0), // inline images don't use y_tw (baseline positioning)
                width_tw: Twips::new(image.width_tw),
                height_tw: Twips::new(image.height_tw),
                floating: false,
                behind_doc: false,
                // L-SRCRECT: the crop rides the placed image; the
                // padded-object law above reads the extent only.
                crop: image.crop,
            }
        })
        .chain(label)
        .collect()
}

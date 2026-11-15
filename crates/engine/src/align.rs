// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The `w:jc` placement law (task T12 in the CLI, engine crate
//! since T13, I-08 Q5): the final origin and advances of a line's
//! glyphs inside its R-05 box. Pure math over the box, the line
//! width and the glyph advances - the walk that produces the
//! inputs lives in [`crate::compose`].

use docx_model::Alignment;
use mantoconvert_units::Twips;
use pdf_out::{PlacedGlyph, PlacedRun, RenderImage};

/// `round_twips` (R-02 par. 4.3, R-06): nearest twip, half away
/// from zero. Declared duplication of `shaping`/`layout`: the
/// crates pin the rule independently (T11a precedent).
fn round_twips(points: f64) -> i32 {
    (points * 20.0).round() as i32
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
    /// Baseline offset in twips (I-07 amendment, T12d): positive
    /// raises the run (superscript), negative lowers it (subscript).
    /// Zero for every plain run.
    pub baseline_offset_tw: i32,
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
    /// X offset from the box left, in twips: `-hanging` of the
    /// level (golden law L1, `TMP\t16\passo0\word-level-report.txt`).
    pub x_offset_tw: i32,
}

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
/// so the span list never competes with the glyphs.
#[derive(Debug, Clone)]
pub struct LineImage {
    /// Index into `RenderDocument::images`.
    pub image: usize,
    /// Drawn width in twips (the `wp:extent` law: `round(EMU/635)`).
    pub width_tw: i32,
    /// Drawn height in twips.
    pub height_tw: i32,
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
    /// The image spans of the line (T19): empty on every text line.
    pub images: Vec<LineImage>,
    /// Effective line width in pt: internal spaces included,
    /// breaking space excluded (I-05 `Line::width_pt`).
    pub width_pt: f64,
}

/// Places one line in its box (the ratified T12 law): left lines
/// start at the box left, centered lines split the slack, right
/// lines take it all, justified lines stretch every space glyph
/// equally - unless the line closes the paragraph (exemption) or
/// carries no space (nothing to stretch: the line stays natural,
/// like the reference). The T18c tab anchors override the origin of
/// their spans (the leader at the pen, the post at the stop). Glyphs
/// group into `PlacedRun`s by contiguous run span; the advances stay
/// f64 pt (R-06: rounding happens at PDF emission), only the
/// origins round to twips.
pub fn place_line(line: &ComposedLine, box_left_tw: i32, box_width_tw: i32) -> Vec<PlacedRun> {
    let mut placed = Vec::new();
    // The numbering marker (T16c): a fixed prefix of the first line
    // - never stretched, never shifted by `w:jc`, sitting in the
    // hanging zone before the box. It renders even when the line
    // carries no glyph of its own (an empty numbered paragraph:
    // the marker is real text, declared decision).
    if let Some(marker) = &line.marker
        && !marker.glyphs.is_empty()
    {
        let glyphs = marker
            .glyphs
            .iter()
            .map(|glyph| PlacedGlyph {
                id: glyph.id,
                advance_pt: glyph.advance_pt,
            })
            .collect();
        placed.push(PlacedRun {
            font: marker.run.font,
            size_pt: marker.run.size_pt,
            x_tw: Twips::new(box_left_tw + marker.x_offset_tw),
            color: marker.run.color,
            underline: marker.run.underline,
            baseline_offset_tw: Twips::new(marker.run.baseline_offset_tw),
            glyphs,
        });
    }
    if line.glyphs.is_empty() {
        return placed;
    }
    let box_width_pt = f64::from(box_width_tw) / 20.0;
    let slack_pt = box_width_pt - line.width_pt;

    // The justify stretch: only when there is room, the paragraph
    // is not closing on this line, and a space can carry the extra.
    let stretch_count = line.glyphs.iter().filter(|glyph| glyph.stretchable).count();
    let justified = line.alignment == Alignment::Justify
        && !line.last_line
        && slack_pt > 0.0
        && stretch_count > 0;
    let extra_pt = if justified {
        slack_pt / stretch_count as f64
    } else {
        0.0
    };

    // The origin shift of the whole line (justify acts from the
    // left, like the reference).
    let shift_pt = match line.alignment {
        Alignment::Center => slack_pt / 2.0,
        Alignment::Right => slack_pt,
        _ => 0.0,
    };
    let line_x_tw = box_left_tw + round_twips(shift_pt);

    let mut cursor_pt = 0.0f64;
    let mut index = 0usize;
    while index < line.glyphs.len() {
        // One contiguous span of one run.
        let run_index = line.glyphs[index].run;
        // T18c: a span starting at an anchor jumps the cursor to
        // the box-relative offset - the leader at the pen, the post
        // at the stop. The anchored span sits at the offset without
        // the `w:jc` shift and never stretches (the MarkerRun
        // precedent); the cursor resumes after it so a later span
        // flows on from the anchored ink.
        let anchor = line
            .anchors
            .iter()
            .find(|anchor| anchor.glyph_index == index);
        if let Some(anchor) = anchor {
            cursor_pt = f64::from(anchor.x_offset_tw) / 20.0;
        }
        let anchored = anchor.is_some();
        let span_x_tw = if let Some(anchor) = anchor {
            box_left_tw + anchor.x_offset_tw
        } else {
            line_x_tw + round_twips(cursor_pt)
        };
        let mut glyphs = Vec::new();
        while index < line.glyphs.len() && line.glyphs[index].run == run_index {
            let glyph = &line.glyphs[index];
            let advance_pt = if glyph.stretchable && !anchored {
                glyph.advance_pt + extra_pt
            } else {
                glyph.advance_pt
            };
            glyphs.push(PlacedGlyph {
                id: glyph.id,
                advance_pt,
            });
            cursor_pt += advance_pt;
            index += 1;
        }
        let run = &line.runs[run_index];
        placed.push(PlacedRun {
            font: run.font,
            size_pt: run.size_pt,
            x_tw: Twips::new(span_x_tw),
            color: run.color,
            underline: run.underline,
            baseline_offset_tw: Twips::new(run.baseline_offset_tw),
            glyphs,
        });
    }
    placed
}

/// Places the image spans of one line in its box (T19, the `w:jc`
/// law of the glyphs applied to the image box): left lines start at
/// the box left, centered lines split the slack (rounded to the
/// twip, like the glyph origin), right lines take it all. The image
/// bottom sits on the line's baseline - the renderer owns that half
/// of the law. Empty on every text line.
pub fn place_images(line: &ComposedLine, box_left_tw: i32, box_width_tw: i32) -> Vec<RenderImage> {
    line.images
        .iter()
        .map(|image| {
            let slack_tw = box_width_tw - image.width_tw;
            let shift_tw = match line.alignment {
                Alignment::Center => round_twips(f64::from(slack_tw) / 40.0),
                Alignment::Right => slack_tw,
                _ => 0,
            };
            RenderImage {
                image: image.image,
                x_tw: Twips::new(box_left_tw + shift_tw),
                y_tw: Twips::new(0), // inline images don't use y_tw (baseline positioning)
                width_tw: Twips::new(image.width_tw),
                height_tw: Twips::new(image.height_tw),
                floating: false,
                behind_doc: false,
            }
        })
        .collect()
}

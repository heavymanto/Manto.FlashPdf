// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The vector figure canvas (law L-FIGURE): a font-agnostic list of
//! fills, strokes, texts and bitmaps that renders to a one-page PDF,
//! which the document embeds through the PDF figure channel (T31h,
//! `RenderImagePixels::Pdf`). The metafiles (`crate::emf`) draw on it.
//!
//! The paint order of the page is bitmaps, then shapes, then text:
//! inside each class the call order is kept.

use docx_model::LineDash;
use fonts::{FontOrigin, FontStore};
use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFreeform, RenderImage,
    RenderImageXObject, RenderLine, RenderPage,
};
use shaping::{ShapeRun, ShapedText, Shaper};

use crate::EngineError;
use crate::compose::{FontTable, drop_unreferenced_fonts};
use crate::script;

/// The page is drawn this many times larger than the figure, so the
/// twip grid of the page model stays far below the visible.
const SCALE: f64 = 4.0;

/// Coordinates clamp here (points): a hostile record cannot overflow
/// the twip integers.
const LIMIT_PT: f64 = 200_000.0;

pub(crate) type Point = (f64, f64);

/// One polyline of a shape, in figure points (y grows downward).
#[derive(Debug, Clone, Default)]
pub(crate) struct Subpath {
    pub(crate) points: Vec<Point>,
    pub(crate) closed: bool,
}

/// Which edge of the text the anchor names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HAnchor {
    Left,
    Center,
    Right,
}

/// Which height of the text the anchor names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VAnchor {
    Top,
    Baseline,
    Bottom,
}

/// The font size of a figure text.
#[derive(Debug, Clone, Copy)]
pub(crate) enum TextSize {
    /// The em, in points.
    Em(f64),
    /// The whole win box (ascent plus descent), in points.
    Cell(f64),
}

#[derive(Debug, Clone)]
pub(crate) struct Text {
    pub(crate) value: String,
    pub(crate) at: Point,
    pub(crate) h: HAnchor,
    pub(crate) v: VAnchor,
    pub(crate) size: TextSize,
    pub(crate) family: String,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    pub(crate) underline: bool,
    pub(crate) color: Color,
    /// The text reads upward (90 degrees counterclockwise).
    pub(crate) upward: bool,
    /// The box painted behind the text, if any.
    pub(crate) background: Option<Color>,
    /// The declared advance of every character, in points.
    pub(crate) advances: Option<Vec<f64>>,
}

#[derive(Debug, Clone)]
enum Op {
    Fill(Vec<Subpath>, Color),
    Stroke(Vec<Subpath>, Color, f64, Option<LineDash>),
    Text(Text),
}

/// A figure under construction, `width` x `height` points.
#[derive(Debug, Clone, Default)]
pub(crate) struct Figure {
    width: f64,
    height: f64,
    ops: Vec<Op>,
    bitmaps: Vec<(Point, Point, RenderImageXObject)>,
}

fn tw(points: f64) -> Twips {
    let clamped = points.clamp(-LIMIT_PT, LIMIT_PT);
    Twips::new((clamped * SCALE * 20.0).round() as i32)
}

impl Figure {
    pub(crate) fn new(width: f64, height: f64) -> Self {
        Self {
            width,
            height,
            ..Self::default()
        }
    }

    /// Hands over what is drawn so far and starts a blank layer.
    pub(crate) fn take(&mut self) -> Figure {
        let blank = Figure::new(self.width, self.height);
        std::mem::replace(self, blank)
    }

    /// Paints a layer over this one.
    pub(crate) fn append(&mut self, mut layer: Figure) {
        self.ops.append(&mut layer.ops);
        self.bitmaps.append(&mut layer.bitmaps);
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.ops.is_empty() && self.bitmaps.is_empty()
    }

    pub(crate) fn fill(&mut self, paths: Vec<Subpath>, color: Color) {
        let paths: Vec<Subpath> = paths.into_iter().filter(|p| p.points.len() > 2).collect();
        if !paths.is_empty() {
            self.ops.push(Op::Fill(paths, color));
        }
    }

    pub(crate) fn stroke(&mut self, paths: Vec<Subpath>, color: Color, width: f64) {
        self.stroke_dashed(paths, color, width, None);
    }

    /// Strokes the paths with dashes, if any (law L-DASH, R-29).
    pub(crate) fn stroke_dashed(
        &mut self,
        paths: Vec<Subpath>,
        color: Color,
        width: f64,
        dash: Option<LineDash>,
    ) {
        let paths: Vec<Subpath> = paths.into_iter().filter(|p| p.points.len() > 1).collect();
        if !paths.is_empty() {
            self.ops.push(Op::Stroke(paths, color, width, dash));
        }
    }

    pub(crate) fn text(&mut self, text: Text) {
        if !text.value.trim().is_empty() {
            self.ops.push(Op::Text(text));
        }
    }

    /// A bitmap over the box between two corners.
    pub(crate) fn bitmap(&mut self, from: Point, to: Point, image: RenderImageXObject) {
        self.bitmaps.push((from, to, image));
    }

    /// Renders the figure to the bytes of a one-page PDF.
    pub(crate) fn render(
        &self,
        store: &FontStore,
        shaper: &Shaper,
    ) -> Result<Vec<u8>, EngineError> {
        let mut table = FontTable::new();
        let mut freeforms = Vec::new();
        let mut lines = Vec::new();
        for op in &self.ops {
            match op {
                Op::Fill(paths, color) => {
                    freeforms.push(freeform(paths, Some(*color), None, None));
                }
                Op::Stroke(paths, color, width, dash) => {
                    let stroke = Some((*color, *width));
                    freeforms.push(freeform(paths, None, stroke, dash.as_ref()));
                }
                Op::Text(text) => {
                    if let Some((line, background)) = place(text, &mut table, store, shaper)? {
                        freeforms.extend(background);
                        lines.push(line);
                    }
                }
            }
        }
        let mut images = Vec::new();
        let mut anchored_images = Vec::new();
        for ((x0, y0), (x1, y1), image) in &self.bitmaps {
            anchored_images.push(RenderImage {
                image: images.len(),
                x_tw: tw(x0.min(*x1)),
                y_tw: tw(y0.min(*y1)),
                width_tw: tw((x1 - x0).abs()),
                height_tw: tw((y1 - y0).abs()),
                floating: true,
                behind_doc: true,
                crop: None,
            });
            images.push(image.clone());
        }
        let mut pages = vec![RenderPage {
            width_tw: tw(self.width),
            height_tw: tw(self.height),
            lines,
            rules: Vec::new(),
            tables: Vec::new(),
            anchored_images,
            textboxes: Vec::new(),
            freeforms,
            change_bars: Vec::new(),
            frame: None,
        }];
        let fonts = drop_unreferenced_fonts(&mut pages, table.finish());
        Ok(pdf_out::render(&RenderDocument {
            pages,
            fonts,
            images,
            metadata: Metadata::default(),
        })?)
    }
}

/// One page shape. The page model closes every stroked subpath, so an
/// open polyline walks back over itself: the closing edge then lies on
/// its first segment and adds no ink. A dashed one stays open.
fn freeform(
    paths: &[Subpath],
    fill: Option<Color>,
    stroke: Option<(Color, f64)>,
    dash: Option<&LineDash>,
) -> RenderFreeform {
    let (subpaths, subpaths_closed): (Vec<Vec<(Twips, Twips)>>, Vec<bool>) = paths
        .iter()
        .map(|path| {
            let mut points: Vec<(Twips, Twips)> =
                path.points.iter().map(|&(x, y)| (tw(x), tw(y))).collect();
            points.dedup();
            if stroke.is_some() && dash.is_none() && !path.closed && points.len() > 2 {
                let back: Vec<_> = points[1..points.len() - 1].iter().rev().copied().collect();
                points.extend(back);
            }
            (points, path.closed || dash.is_none())
        })
        .filter(|(points, _)| points.len() > 1)
        .unzip();
    let width_tw = stroke.map_or(Twips::new(0), |(_, width)| tw(width));
    RenderFreeform {
        x_tw: Twips::new(0),
        y_tw: Twips::new(0),
        width_tw: Twips::new(0),
        height_tw: Twips::new(0),
        subpaths_closed,
        subpaths,
        fill,
        stroke: stroke.map(|(color, _)| color),
        stroke_width_tw: width_tw,
        dash: crate::compose::stroke_dash(dash, width_tw.get()),
        behind_text: true,
    }
}

/// Shapes one plain run: no kerning, no tracking.
pub(crate) fn shape_line(
    shaper: &Shaper,
    text: &str,
    face: fonts::FontFace,
    size_pt: f64,
) -> Result<ShapedText, EngineError> {
    Ok(shaper.shape(&[ShapeRun {
        text: text.to_string(),
        face,
        size_pt,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }])?)
}

/// The first family of the symbol ladder with every sign of a text of which
/// `face` has none (law L-WMF, R-17).
fn borrowed(
    text: &Text,
    face: &fonts::FontFace,
    table: &mut FontTable,
    store: &FontStore,
) -> Result<Option<(fonts::FontFace, usize)>, EngineError> {
    let signs = || text.value.chars().filter(|sign| !sign.is_whitespace());
    if signs().next().is_none()
        || signs().any(|sign| !script::is_borrowable(sign) || script::carries(face, sign))
    {
        return Ok(None);
    }
    for family in script::SYMBOL_FALLBACK_LADDER {
        if matches!(store.resolve(family).origin, FontOrigin::LastResort) {
            continue;
        }
        let (other, font) = table.select(store, family, text.bold, text.italic)?;
        if signs().all(|sign| other.glyph_ink(sign).is_some()) {
            return Ok(Some((other, font)));
        }
    }
    Ok(None)
}

/// Shapes one text and seats it on its anchor; the second value is the
/// opaque box behind it.
fn place(
    text: &Text,
    table: &mut FontTable,
    store: &FontStore,
    shaper: &Shaper,
) -> Result<Option<(RenderLine, Option<RenderFreeform>)>, EngineError> {
    let (face, font) = table.select(store, &text.family, text.bold, text.italic)?;
    let metrics = table.face_metrics(font);
    let (face, font) = borrowed(text, &face, table, store)?.unwrap_or((face, font));
    let units_per_em = table.face_metrics(font).units_per_em;
    let upem = f64::from(metrics.units_per_em.max(1));
    let ascent = f64::from(metrics.os2_win.ascent) / upem;
    let descent = f64::from(metrics.os2_win.descent) / upem;
    let size = match text.size {
        TextSize::Em(size) => size,
        TextSize::Cell(cell) if ascent + descent > 0.0 => cell / (ascent + descent),
        TextSize::Cell(cell) => cell,
    };
    if !(size > 0.01 && size < 10_000.0) {
        return Ok(None);
    }
    let shaped = shape_line(shaper, &text.value, face, size * SCALE)?;
    let count = shaped.glyph_count();
    let natural: f64 = (0..count).map(|i| shaped.glyph(i).advance_pt).sum();
    // One glyph per character: the declared advances apply as they
    // are. A ligature or a mark falls back to a uniform stretch.
    let declared = text.advances.as_ref().filter(|list| !list.is_empty());
    let exact = declared.filter(|list| list.len() == count);
    let stretch = match declared {
        Some(list) if natural > 0.0 => list.iter().sum::<f64>() * SCALE / natural,
        _ => 1.0,
    };
    let mut glyphs = Vec::with_capacity(count);
    let mut width = 0.0;
    for index in 0..count {
        let glyph = shaped.glyph(index);
        let advance_pt = exact.map_or(glyph.advance_pt * stretch, |list| list[index] * SCALE);
        width += advance_pt;
        table.note(
            font,
            glyph.id as u16,
            glyph.cluster,
            glyph.advance_units,
            units_per_em,
        );
        glyphs.push(PlacedGlyph {
            id: glyph.id as u16,
            advance_pt,
            x_offset_pt: glyph.x_offset_pt,
        });
    }
    let width = width / SCALE;
    let along = match text.h {
        HAnchor::Left => 0.0,
        HAnchor::Center => -width / 2.0,
        HAnchor::Right => -width,
    };
    let down = match text.v {
        VAnchor::Top => ascent * size,
        VAnchor::Baseline => 0.0,
        VAnchor::Bottom => -descent * size,
    };
    // The text frame: `along` runs with the reading direction, `down`
    // away from the text top.
    let seat = |along: f64, down: f64| {
        if text.upward {
            (text.at.0 + down, text.at.1 - along)
        } else {
            (text.at.0 + along, text.at.1 + down)
        }
    };
    let (x, y) = seat(along, down);
    let background = text.background.map(|color| {
        let (top, bottom) = (down - ascent * size, down + descent * size);
        let points = vec![
            seat(along, top),
            seat(along + width, top),
            seat(along + width, bottom),
            seat(along, bottom),
        ];
        freeform(
            &[Subpath {
                points,
                closed: true,
            }],
            Some(color),
            None,
            None,
        )
    });
    Ok(Some((
        RenderLine {
            baseline_tw: tw(y),
            runs: vec![PlacedRun {
                font,
                size_pt: size * SCALE,
                x_tw: tw(x),
                color: text.color,
                underline: text.underline,
                highlight: None,
                baseline_offset_tw: Twips::new(0),
                glyphs,
                spans: Vec::new(),
                revision: None,
                text_scale: 1.0,
            }],
            images: Vec::new(),
            math: Vec::new(),
            rotated: text.upward,
            downward: false,
            checkboxes: Vec::new(),
        },
        background,
    )))
}

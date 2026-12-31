// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-WORDART (R-49): the text of a WordArt or of a watermark becomes the
//! outlines of its glyphs, fitted to the box, bent by the preset and turned
//! with the box. The shapes then follow the way of the painted freeforms.

use docx_model::{
    Alignment, AnchorWrap, Block, BreakKind, Color, Document, Feature, Paragraph, Run, RunContent,
    TextWarp, Textbox, VmlFreeform,
};
use docx_styles::Styles;
use fonts::{FontFace, FontStore, FontStyle};

use crate::FallbackReason;

type Point = (f64, f64);

/// The outlines of one color, in the points of the text with y downwards.
struct Ink {
    color: Option<Color>,
    contours: Vec<Vec<Point>>,
}

/// The text of a WordArt before it bends.
struct Lettering {
    inks: Vec<Ink>,
    /// The widest advance of a line and the height of the letters.
    advance: f64,
    size: f64,
    /// From the ascent of the first line to the descent of the last.
    height: f64,
    lines: usize,
    alignment: Alignment,
}

/// Turns every WordArt of the document into painted shapes. The ones that
/// cannot turn leave a reason: a box keeps its plain text.
pub(crate) fn draw(
    document: &mut Document,
    styles: &Styles,
    store: &FontStore,
) -> Vec<FallbackReason> {
    let mut reasons = Vec::new();
    crate::run_walk::each_run(document, &mut |run| {
        let is_art = |content: &RunContent| match content {
            RunContent::Textbox(shape) => shape.position.text_warp.is_some(),
            RunContent::WordArt(_) => true,
            _ => false,
        };
        if !run.content.iter().any(is_art) {
            return;
        }
        for content in std::mem::take(&mut run.content) {
            match content {
                RunContent::Textbox(mut shape) if shape.position.text_warp.is_some() => {
                    let warp = shape.position.text_warp.take().unwrap_or_default();
                    match outlines(&shape, &warp, styles, store, None) {
                        Some(drawn) => {
                            let position = &mut shape.position;
                            let stands = position.wrap != AnchorWrap::None
                                || shape.fill.is_some()
                                || shape.stroke.is_some();
                            position.fits_text = false;
                            shape.paragraphs.clear();
                            shape.blocks.clear();
                            if stands {
                                run.content.push(RunContent::Textbox(shape));
                            }
                            run.content.extend(drawn);
                        }
                        None => {
                            reasons.push(reason("a:prstTxWarp", &warp.preset));
                            run.content.push(RunContent::Textbox(shape));
                        }
                    }
                }
                RunContent::WordArt(shape) => {
                    let warp = shape.position.text_warp.clone().unwrap_or_default();
                    let paint = (shape.fill, shape.stroke, shape.stroke_width_tw);
                    match outlines(&shape, &warp, styles, store, Some(paint)) {
                        Some(drawn) => run.content.extend(drawn),
                        None => reasons.push(reason("v:textpath", "string")),
                    }
                }
                content => run.content.push(content),
            }
        }
    });
    reasons
}

fn reason(feature: &str, location: &str) -> FallbackReason {
    FallbackReason {
        feature: Feature::Other(feature.to_string()),
        location: location.to_string(),
    }
}

/// The painted shapes of one WordArt; `None` when its preset, its content
/// or its box is outside the law. `paint` is the one of a VML shape: the
/// other texts keep the colors of their runs.
fn outlines(
    shape: &Textbox,
    warp: &TextWarp,
    styles: &Styles,
    store: &FontStore,
    paint: Option<(Option<Color>, Option<Color>, i32)>,
) -> Option<Vec<RunContent>> {
    let mut position = shape.position.clone();
    if position.inline || position.width_tw <= 0 || position.height_tw <= 0 {
        return None;
    }
    let mut text = lettering(shape, styles, store)?;
    if paint.is_some() && position.fits_text && text.advance > 0.0 {
        // Without a trim the text path keeps the shape of its line.
        let height = f64::from(position.width_tw) * text.height / text.advance;
        position.height_tw = height.round().clamp(1.0, 200_000.0) as i32;
    }
    let (width, height) = (f64::from(position.width_tw), f64::from(position.height_tw));
    let bend = Bend::new(warp, &text, (width, height))?;
    let turn = (position.rotation_60000 as f64 / 60_000.0).to_radians();
    let (sin, cos) = turn.sin_cos();
    for contour in text.inks.iter_mut().flat_map(|ink| &mut ink.contours) {
        *contour = bend.contour(contour);
        for point in contour {
            let (x, y) = (point.0 - width / 2.0, point.1 - height / 2.0);
            *point = (
                x * cos - y * sin + width / 2.0,
                x * sin + y * cos + height / 2.0,
            );
        }
    }
    let drawn = text.inks.into_iter().map(|ink| {
        let black = Color { r: 0, g: 0, b: 0 };
        let (fill, stroke, stroke_width_tw) =
            paint.unwrap_or((Some(ink.color.unwrap_or(black)), None, 0));
        RunContent::VmlFreeform(VmlFreeform {
            subpaths_closed: vec![true; ink.contours.len()],
            subpaths: ink.contours,
            fill,
            stroke,
            stroke_width_tw,
            coord_origin: (0.0, 0.0),
            coord_size: (width, height),
            position: position.clone(),
            group: None,
        })
    });
    Some(drawn.collect())
}

/// Sets the lines one em apart, without spacing, kerning or wrap.
fn lettering(shape: &Textbox, styles: &Styles, store: &FontStore) -> Option<Lettering> {
    let mut hosts: Vec<&Paragraph> = Vec::new();
    for block in &shape.blocks {
        let Block::Paragraph(paragraph) = block else {
            return None;
        };
        hosts.push(paragraph);
    }
    if hosts.is_empty() {
        hosts.extend(&shape.paragraphs);
    }
    // The last line has the baseline at 0 once all of them are down.
    let mut lines: Vec<(Vec<Ink>, f64)> = Vec::new();
    let (mut size, mut baseline, mut line_height) = (0.0_f64, 0.0, 0.0_f64);
    let mut alignment = Alignment::Center;
    for host in hosts {
        alignment = styles.resolve_paragraph(host).alignment.unwrap_or_default();
        let mut line = Line::default();
        for run in &host.runs {
            line.add(host, run, styles, store)?;
        }
        if line.pieces.is_empty() {
            continue;
        }
        size = size.max(line.size);
        line_height = line_height.max(line.height);
        if !lines.is_empty() {
            baseline += line.size;
        }
        for ink in &mut line.pieces {
            for point in ink.contours.iter_mut().flatten() {
                point.1 += baseline;
            }
        }
        lines.push((line.pieces, line.pen));
    }
    let advance = lines.iter().map(|(_, pen)| *pen).fold(0.0, f64::max);
    let count = lines.len();
    let mut inks: Vec<Ink> = Vec::new();
    for (pieces, pen) in lines {
        let shift = share(alignment) * (advance - pen);
        for mut ink in pieces {
            for point in ink.contours.iter_mut().flatten() {
                point.0 += shift;
            }
            match inks.iter_mut().find(|known| known.color == ink.color) {
                Some(known) => known.contours.append(&mut ink.contours),
                None => inks.push(ink),
            }
        }
    }
    inks.retain(|ink| !ink.contours.is_empty());
    (!inks.is_empty()).then_some(Lettering {
        inks,
        advance,
        size,
        height: line_height + baseline,
        lines: count,
        alignment,
    })
}

/// The part of the free room that stands before an aligned line.
fn share(alignment: Alignment) -> f64 {
    match alignment {
        Alignment::Center => 0.5,
        Alignment::Right => 1.0,
        _ => 0.0,
    }
}

/// One line while its runs add up.
#[derive(Default)]
struct Line {
    pieces: Vec<Ink>,
    pen: f64,
    size: f64,
    height: f64,
}

impl Line {
    fn add(
        &mut self,
        host: &Paragraph,
        run: &Run,
        styles: &Styles,
        store: &FontStore,
    ) -> Option<()> {
        let props = styles.resolve_run(host, run);
        let size = props
            .font_size
            .map_or(10.0, |size| f64::from(size.get()) / 2.0);
        let mut face = None;
        let mut contours = Vec::new();
        for content in &run.content {
            let text = match content {
                RunContent::Text(text) => text,
                RunContent::Break(BreakKind::Line) if run.content.len() == 1 => continue,
                RunContent::SdtEdge { .. } => continue,
                _ => return None,
            };
            let text = match props.caps {
                Some(true) => text.to_uppercase(),
                _ => text.clone(),
            };
            for character in text.chars() {
                // The shaped scripts need more than one outline a letter.
                if ('\u{590}'..'\u{1100}').contains(&character) {
                    return None;
                }
                let face = match &face {
                    Some(face) => face,
                    None => {
                        let (loaded, line_em) = load(store, &props)?;
                        self.height = self.height.max(line_em * size);
                        face.insert(loaded)
                    }
                };
                let glyph = face.glyph_contours(character)?;
                contours.extend(glyph.contours.into_iter().map(|contour| {
                    let points = contour.into_iter();
                    points
                        .map(|(x, y)| (self.pen + x * size, -y * size))
                        .collect()
                }));
                self.pen += glyph.advance_em * size;
                self.size = self.size.max(size);
            }
        }
        if self.size > 0.0 {
            self.pieces.push(Ink {
                color: props.color,
                contours,
            });
        }
        Some(())
    }
}

/// The face of a run and the height of its line, in ems.
pub(crate) fn load(store: &FontStore, props: &docx_model::RunProps) -> Option<(FontFace, f64)> {
    let family = props.font_family.as_deref().unwrap_or_default();
    let family = match crate::named_font::plain_name(family) {
        Some(name) if crate::compose::is_present(store, name) => name,
        _ => family,
    };
    let style = FontStyle {
        bold: props.bold.unwrap_or(false),
        italic: props.italic.unwrap_or(false),
    };
    let selected = store.select(family, style);
    let (metrics, line) = (&selected.metrics, &selected.metrics.hhea);
    let line_em = f64::from(i32::from(line.ascender) - i32::from(line.descender))
        / f64::from(metrics.units_per_em.max(1));
    Some((store.load(&selected).ok()?, line_em))
}

/// How a preset maps the text on its box.
enum Bend {
    /// The ink fills the band between two curves; `depth` is the share of
    /// the height they take.
    Band {
        curve: fn(f64) -> f64,
        /// Whether the lower curve mirrors the upper one.
        mirrored: bool,
        depth: f64,
        ink: [f64; 4],
        room: Point,
    },
    /// The letters stand along the upper half of the ellipse of the box.
    Arch {
        /// The points of the ellipse with their distance from its start.
        path: Vec<(f64, Point)>,
        start: f64,
        scale: f64,
        /// From the middle of the letters to their baseline.
        below: f64,
    },
}

impl Bend {
    fn new(warp: &TextWarp, text: &Lettering, room: Point) -> Option<Self> {
        let depth =
            |default: i32| f64::from(warp.adjust.unwrap_or(default).clamp(0, 20_000)) / 100_000.0;
        let (curve, mirrored, depth): (fn(f64) -> f64, bool, f64) = match warp.preset.as_str() {
            "textPlain" => (|_| 0.0, false, 0.0),
            "textInflate" => (|u| (1.0 - 2.0 * u).powi(2), true, depth(18_750)),
            "textWave1" => (
                |u| 1.0 - 10.0 * u * (1.0 - u) * (1.0 - 2.0 * u),
                false,
                depth(12_500),
            ),
            "textArchUp" if text.lines == 1 => return Some(Self::arch(text, room)),
            _ => return None,
        };
        let mut ink = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
        for &(x, y) in text.inks.iter().flat_map(|ink| &ink.contours).flatten() {
            ink = [ink[0].min(x), ink[1].max(x), ink[2].min(y), ink[3].max(y)];
        }
        (ink[1] > ink[0] && ink[3] > ink[2]).then_some(Self::Band {
            curve,
            mirrored,
            depth,
            ink,
            room,
        })
    }

    fn arch(text: &Lettering, (width, height): Point) -> Self {
        const STEPS: u32 = 720;
        let mut path: Vec<(f64, Point)> = Vec::new();
        for step in 0..=STEPS {
            let (sin, cos) = (std::f64::consts::PI * f64::from(step) / f64::from(STEPS)).sin_cos();
            let point = (width / 2.0 * (1.0 - cos), height / 2.0 * (1.0 - sin));
            let along = path.last().map_or(0.0, |(along, last)| {
                along + (point.0 - last.0).hypot(point.1 - last.1)
            });
            path.push((along, point));
        }
        let length = path.last().map_or(0.0, |(along, _)| *along);
        // The text of a box counts in points, the box in twips.
        let scale = (length / text.advance.max(f64::MIN_POSITIVE)).min(20.0);
        Self::Arch {
            start: share(text.alignment) * (length - scale * text.advance),
            scale,
            below: 0.4 * text.size,
            path,
        }
    }

    fn contour(&self, contour: &[Point]) -> Vec<Point> {
        match self {
            Self::Band {
                curve,
                mirrored,
                depth,
                ink,
                room,
            } => {
                let place = |(x, y): Point| {
                    let u = (x - ink[0]) / (ink[1] - ink[0]);
                    let v = (y - ink[2]) / (ink[3] - ink[2]);
                    let top = depth * curve(u);
                    let bottom = if *mirrored {
                        1.0 - top
                    } else {
                        1.0 - 2.0 * depth + top
                    };
                    (u * room.0, (top + v * (bottom - top)) * room.1)
                };
                let mut out = Vec::with_capacity(contour.len());
                for (index, &from) in contour.iter().enumerate() {
                    let to = contour[(index + 1) % contour.len()];
                    // A straight edge bends where the curves do.
                    let share = (to.0 - from.0).abs() / (ink[1] - ink[0]);
                    let steps = if *depth > 0.0 {
                        (share * 60.0).ceil().clamp(1.0, 60.0) as u32
                    } else {
                        1
                    };
                    for step in 0..steps {
                        let t = f64::from(step) / f64::from(steps);
                        out.push(place((
                            from.0 + t * (to.0 - from.0),
                            from.1 + t * (to.1 - from.1),
                        )));
                    }
                }
                out
            }
            Self::Arch {
                path,
                start,
                scale,
                below,
            } => {
                let points = contour.iter();
                points
                    .map(|&(x, y)| {
                        let along = start + x * scale;
                        let next = path
                            .partition_point(|(known, _)| *known < along)
                            .clamp(1, path.len() - 1);
                        let ((from, a), (to, b)) = (path[next - 1], path[next]);
                        let step = (to - from).max(f64::MIN_POSITIVE);
                        let t = (along - from) / step;
                        let (dx, dy) = ((b.0 - a.0) / step, (b.1 - a.1) / step);
                        let down = (y + below) * scale;
                        (
                            a.0 + t * (b.0 - a.0) - dy * down,
                            a.1 + t * (b.1 - a.1) + dx * down,
                        )
                    })
                    .collect()
            }
        }
    }
}

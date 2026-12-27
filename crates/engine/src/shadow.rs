// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-SHADOW (R-29): the soft shadow of a drawn outline, as one image whose
//! mask is the outline spread by the blur.

use layout::Freeform;
use mantoconvert_units::Twips;
use pdf_out::{RenderImage, RenderImagePixels, RenderImageXObject};

/// Pixels per twip of a shadow.
const DENSITY: f64 = 4.1 / 20.0;

/// The most pixels a shadow takes; a larger one gets coarser.
const MAX_PIXELS: f64 = 250_000.0;

/// The rows one pixel is sampled on.
const SAMPLES: usize = 4;

/// The image of a freeform that is a shadow and its place on the page;
/// `None` when it is none, or lies nowhere near a page.
pub(crate) fn paint(
    freeform: &Freeform,
    image: usize,
) -> Option<(RenderImage, RenderImageXObject)> {
    let shadow = freeform.shadow.as_ref()?;
    let half = f64::from(freeform.stroke_width_tw) / 2.0;
    let blur = shadow.blur_emu as f64 / 635.0;
    let turn = (f64::from(shadow.direction_60000) / 60_000.0).to_radians();
    let distance = shadow.distance_emu as f64 / 635.0;
    let shift = (distance * turn.cos(), distance * turn.sin());
    let outlines = outlines(freeform, half);

    let mut low = (f64::MAX, f64::MAX);
    let mut high = (f64::MIN, f64::MIN);
    for (subpath, closed) in freeform.subpaths.iter().zip(&freeform.subpaths_closed) {
        let pad = blur + if *closed { 0.0 } else { half };
        for &(x, y) in subpath {
            let (x, y) = (f64::from(x), f64::from(y));
            low = (low.0.min(x - pad), low.1.min(y - pad));
            high = (high.0.max(x + pad), high.1.max(y + pad));
        }
    }
    let size = (high.0 - low.0, high.1 - low.1);
    let far = f64::from(MAX_PAGE_TW);
    let reasonable = |value: f64| value.is_finite() && value.abs() <= far;
    if !(size.0 > 0.0
        && size.1 > 0.0
        && [size.0, size.1, shift.0, shift.1].map(reasonable) == [true; 4])
    {
        return None;
    }

    let scale = DENSITY.min((MAX_PIXELS / (size.0 * size.1)).sqrt());
    let pixels = |length: f64| (length * scale).ceil().max(1.0) as usize;
    let (width, height) = (pixels(size.0), pixels(size.1));
    let steps = (width as f64 / size.0, height as f64 / size.1);
    let mut mask = coverage(&outlines, low, steps, (width, height));
    soften(&mut mask, (width, height), (blur * scale).round() as usize);

    let opacity = f64::from(shadow.alpha_1000.min(100_000)) / 100_000.0;
    let alpha = mask
        .iter()
        .map(|&value| (f64::from(value) * opacity * 255.0).round() as u8)
        .collect();
    let color = [shadow.color.r, shadow.color.g, shadow.color.b];
    let twips = |value: f64| Twips::new(value.round() as i32);
    Some((
        RenderImage {
            image,
            x_tw: twips(f64::from(freeform.x_tw) + low.0 + shift.0),
            y_tw: twips(f64::from(freeform.y_tw) + low.1 + shift.1),
            width_tw: twips(size.0.max(1.0)),
            height_tw: twips(size.1.max(1.0)),
            floating: true,
            behind_doc: freeform.position.z_index < 0,
            crop: None,
        },
        RenderImageXObject {
            width_px: width as u32,
            height_px: height as u32,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: color.repeat(width * height),
                alpha: Some(alpha),
            },
        },
    ))
}

/// The largest page side of the format, in twips; a shadow past it is
/// off every page.
const MAX_PAGE_TW: i32 = 31_680;

/// The closed outlines a freeform inks: its closed subpaths, and every
/// segment of the open ones at the width of the stroke.
fn outlines(freeform: &Freeform, half: f64) -> Vec<Vec<(f64, f64)>> {
    let mut out = Vec::new();
    for (subpath, closed) in freeform.subpaths.iter().zip(&freeform.subpaths_closed) {
        let points: Vec<(f64, f64)> = subpath
            .iter()
            .map(|&(x, y)| (f64::from(x), f64::from(y)))
            .collect();
        if *closed {
            out.push(points);
            continue;
        }
        for pair in points.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let run = (to.0 - from.0, to.1 - from.1);
            let length = run.0.hypot(run.1);
            if length > 0.0 {
                let side = (-run.1 / length * half, run.0 / length * half);
                out.push(vec![
                    (from.0 + side.0, from.1 + side.1),
                    (to.0 + side.0, to.1 + side.1),
                    (to.0 - side.0, to.1 - side.1),
                    (from.0 - side.0, from.1 - side.1),
                ]);
            }
        }
    }
    out
}

/// How much of every pixel the outlines cover together, 0 to 1.
fn coverage(
    outlines: &[Vec<(f64, f64)>],
    origin: (f64, f64),
    steps: (f64, f64),
    (width, height): (usize, usize),
) -> Vec<f32> {
    let mut mask = vec![0.0_f32; width * height];
    for (index, row) in mask.chunks_exact_mut(width).enumerate() {
        for sample in 0..SAMPLES {
            let at = index as f64 + (sample as f64 + 0.5) / SAMPLES as f64;
            let mut spans = Vec::new();
            for outline in outlines {
                let mut crossings = Vec::new();
                for (number, &from) in outline.iter().enumerate() {
                    let to = outline[(number + 1) % outline.len()];
                    let (from_y, to_y) =
                        ((from.1 - origin.1) * steps.1, (to.1 - origin.1) * steps.1);
                    if (from_y <= at) != (to_y <= at) {
                        let part = (at - from_y) / (to_y - from_y);
                        crossings.push((from.0 + (to.0 - from.0) * part - origin.0) * steps.0);
                    }
                }
                crossings.sort_by(f64::total_cmp);
                spans.extend(
                    crossings
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|&[from, to]| (from, to)),
                );
            }
            spans.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut inked = 0.0_f64;
            for (from, to) in spans {
                let (from, to) = (from.max(inked), to.min(width as f64));
                inked = inked.max(to);
                let mut cursor = from;
                while cursor < to {
                    let pixel = cursor.floor();
                    let next = (pixel + 1.0).min(to);
                    row[pixel as usize] += ((next - cursor) / SAMPLES as f64) as f32;
                    cursor = next;
                }
            }
        }
    }
    mask
}

/// Spreads the mask over `radius` pixels with weights that fall in a
/// straight line: two running means, along the rows and the columns.
fn soften(mask: &mut [f32], (width, height): (usize, usize), radius: usize) {
    if radius < 2 {
        return;
    }
    let mut line = Vec::new();
    for row in mask.chunks_exact_mut(width) {
        line.clear();
        line.extend_from_slice(row);
        row.copy_from_slice(&spread(&line, radius));
    }
    for column in 0..width {
        line.clear();
        line.extend((0..height).map(|row| mask[row * width + column]));
        for (row, value) in spread(&line, radius).into_iter().enumerate() {
            mask[row * width + column] = value;
        }
    }
}

/// One line under the weights `radius - |offset|`, brought to sum 1.
fn spread(line: &[f32], radius: usize) -> Vec<f32> {
    // The mean of the `radius` values up to each place, over a line the
    // second pass still needs `radius - 1` places behind.
    let mean = |values: &[f32], places: usize| {
        let mut sum = 0.0_f64;
        (0..places)
            .map(|place| {
                sum += values.get(place).copied().map_or(0.0, f64::from);
                if place >= radius {
                    sum -= values.get(place - radius).copied().map_or(0.0, f64::from);
                }
                (sum / radius as f64) as f32
            })
            .collect::<Vec<f32>>()
    };
    let behind = line.len() + radius - 1;
    let twice = mean(&mean(line, behind), behind);
    twice[radius - 1..].to_vec()
}

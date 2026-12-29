// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-PARTFRAME (R-50): the paragraph frames (`w:framePr`) of a header or a
//! footer, and the line boxes that its line rules set.

use docx_model::{Block, FrameProps, PageSetup};
use docx_styles::Styles;
use shaping::{LineMetrics, LineRule};

/// The frame of each block that leaves the flow of its part. A drop cap stays
/// in the flow, and so does a frame with no paragraph or table behind it.
pub(crate) fn frames(blocks: &[Block], styles: &Styles) -> Vec<Option<FrameProps>> {
    let mut frames: Vec<Option<FrameProps>> = blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(paragraph) => styles
                .resolve_paragraph(paragraph)
                .frame
                .filter(|frame| frame.drop_cap.as_deref().is_none_or(|kind| kind == "none")),
            _ => None,
        })
        .collect();
    let hosts = frames.iter().rposition(Option::is_none).unwrap_or(0);
    for frame in &mut frames[hosts..] {
        *frame = None;
    }
    frames
}

/// The left side and the top of a frame of this size. `host_tw` is the top of
/// the paragraph behind it.
pub(crate) fn seat(
    frame: &FrameProps,
    page: &PageSetup,
    (width_tw, height_tw): (i32, i32),
    host_tw: i32,
) -> (i32, i32) {
    let (page_width_tw, page_height_tw) = (page.width.get(), page.height.get());
    let margins = &page.margins;
    let aligned = |align: Option<&str>, (start, end): (i32, i32), size_tw: i32| match align {
        Some("left" | "top" | "inside") => Some(start),
        Some("center") => Some(start + (end - start - size_tw) / 2),
        Some("right" | "bottom" | "outside") => Some(end - size_tw),
        _ => None,
    };
    let across = match frame.h_anchor.as_deref() {
        Some("page") => (0, page_width_tw),
        _ => (margins.left.get(), page_width_tw - margins.right.get()),
    };
    let left_tw = aligned(frame.x_align.as_deref(), across, width_tw)
        .unwrap_or_else(|| across.0 + frame.x.map_or(0, |x| x.get()));
    let y_tw = frame.y.map_or(0, |y| y.get());
    let top_tw = match frame.v_anchor.as_deref() {
        Some("text") => host_tw + y_tw,
        anchor => {
            let down = match anchor {
                Some("page") => (0, page_height_tw),
                _ => (
                    margins.top.get().abs(),
                    page_height_tw - margins.bottom.get().abs(),
                ),
            };
            aligned(frame.y_align.as_deref(), down, height_tw).unwrap_or(down.0 + y_tw)
        }
    };
    (left_tw, top_tw.min(page_height_tw - height_tw))
}

/// The box of a line under its rule: `atLeast` adds its room above the text.
/// The other rules are the ones of the body.
pub(crate) fn line_box(rule: &LineRule, metrics: &LineMetrics) -> LineMetrics {
    let LineRule::AtLeast { twips } = *rule else {
        return crate::compose::band_effective(rule, metrics);
    };
    let room_tw = twips - crate::compose::ascent_tw(metrics) - crate::compose::descent_tw(metrics);
    if room_tw <= 0 {
        return *metrics;
    }
    LineMetrics {
        ascent_pt: metrics.ascent_pt + f64::from(room_tw) / 20.0,
        single_tw: metrics.single_tw.max(twips),
        ..*metrics
    }
}

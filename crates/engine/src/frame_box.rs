// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-FRAMEBOX (R-29): a paragraph frame of the body (`w:framePr`) is a
//! text box anchored in the paragraph that follows it. Equal frames in a
//! row are one box.

use docx_model::{
    AnchorWrap, Block, Document, FrameProps, Paragraph, Run, RunContent, Textbox, TextboxPosition,
    TextboxRelative,
};
use docx_styles::Styles;
use mantoconvert_units::{Emu, Twips};

/// Turns the frames of the body into boxes of the paragraph behind them. A
/// drop cap and a frame with no paragraph behind it stay as they are
/// (declared gaps).
pub(crate) fn box_frames(model: &mut Document, styles: &Styles) {
    for section in &mut model.sections {
        let frames: Vec<Option<FrameProps>> = section
            .body
            .iter()
            .map(|block| match block {
                Block::Paragraph(paragraph) => styles
                    .resolve_paragraph(paragraph)
                    .frame
                    .filter(|frame| frame.drop_cap.as_deref().is_none_or(|kind| kind == "none")),
                _ => None,
            })
            .collect();
        if frames.iter().all(Option::is_none) {
            continue;
        }
        let host = |block: &Block, frame: &Option<FrameProps>| {
            frame.is_none() && matches!(block, Block::Paragraph(_))
        };
        let last_host = section
            .body
            .iter()
            .zip(&frames)
            .rposition(|(block, frame)| host(block, frame));
        let Some(last_host) = last_host else {
            continue;
        };
        let page = &section.page;
        let sides_tw =
            page.margins.left.get() + page.margins.right.get() + page.margins.gutter.get();
        let width_tw = (page.width.get() - sides_tw).max(0);
        let mut body = Vec::with_capacity(section.body.len());
        let mut boxes: Vec<(FrameProps, Vec<Paragraph>)> = Vec::new();
        // Whether the block before belongs to the last box.
        let mut open = false;
        let blocks = std::mem::take(&mut section.body).into_iter().zip(frames);
        for (index, (block, frame)) in blocks.enumerate() {
            match (block, frame) {
                (Block::Paragraph(paragraph), Some(frame)) if index < last_host => {
                    match boxes.last_mut() {
                        Some((same, group)) if open && *same == frame => group.push(paragraph),
                        _ => boxes.push((frame, vec![paragraph])),
                    }
                    open = true;
                }
                (Block::Paragraph(mut paragraph), None) => {
                    let runs = boxes.drain(..).map(|(frame, group)| Run {
                        content: vec![RunContent::Textbox(text_box(&frame, group, width_tw))],
                        ..Run::default()
                    });
                    paragraph.runs.splice(0..0, runs);
                    body.push(Block::Paragraph(paragraph));
                    open = false;
                }
                (block, _) => {
                    body.push(block);
                    open = false;
                }
            }
        }
        section.body = body;
    }
}

fn text_box(frame: &FrameProps, paragraphs: Vec<Paragraph>, text_width_tw: i32) -> Textbox {
    let tw = |value: Option<Twips>| value.map_or(0, |tw| tw.get());
    let emu = |value: Option<Twips>| Emu::new(i64::from(tw(value)) * 635);
    let relative = |anchor: &Option<String>| match anchor.as_deref() {
        Some("page") => TextboxRelative::Page,
        Some("text") => TextboxRelative::Text,
        _ => TextboxRelative::Margin,
    };
    let wrap = match frame.wrap.as_deref() {
        Some("none") => AnchorWrap::None,
        Some("around" | "auto" | "through") => AnchorWrap::Square,
        _ => AnchorWrap::TopAndBottom,
    };
    Textbox {
        blocks: paragraphs.iter().cloned().map(Block::Paragraph).collect(),
        paragraphs,
        position: TextboxPosition {
            left_tw: tw(frame.x),
            top_tw: tw(frame.y),
            width_tw: frame.width.map_or(text_width_tw, |tw| tw.get()),
            height_tw: tw(frame.height),
            h_relative: relative(&frame.h_anchor),
            v_relative: relative(&frame.v_anchor),
            fits_text: frame.height_rule.as_deref() != Some("exact"),
            no_wrap: false,
            least_height: frame.height_rule.as_deref() != Some("auto"),
            wrap,
            dist_top: emu(frame.v_space),
            dist_bottom: emu(frame.v_space),
            dist_left: emu(frame.h_space),
            dist_right: emu(frame.h_space),
            h_align: frame.x_align.clone(),
            v_align: frame.y_align.clone(),
            ..TextboxPosition::default()
        },
        fill: None,
        stroke: None,
        stroke_width_tw: 0,
        prst_geom: None,
    }
}

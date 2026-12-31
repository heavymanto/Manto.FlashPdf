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
    AnchorWrap, Block, Document, FrameProps, PageSetup, Paragraph, Run, RunContent, Textbox,
    TextboxPosition, TextboxRelative,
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
                    let stacks = stack_frames(std::mem::take(&mut boxes), page, width_tw, styles);
                    let runs = stacks.into_iter().map(|(frame, group)| Run {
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

/// Joins the frames that would cover each other at the top of the same
/// paragraph into one box, in the order of the document (law
/// L-FRAMESTACK, R-29).
fn stack_frames(
    boxes: Vec<(FrameProps, Vec<Paragraph>)>,
    page: &PageSetup,
    width_tw: i32,
    styles: &Styles,
) -> Vec<(FrameProps, Vec<Paragraph>)> {
    let wider = |a: Option<Twips>, b: Option<Twips>| {
        [a, b].into_iter().flatten().max_by_key(|side| side.get())
    };
    let mut stacks: Vec<(FrameProps, Vec<Paragraph>)> = Vec::with_capacity(boxes.len());
    for (frame, mut group) in boxes {
        let joined = stacks.last_mut().and_then(|(above, over)| {
            let (first, second) = (
                stack_span(above, page, width_tw)?,
                stack_span(&frame, page, width_tw)?,
            );
            let meet = first.0 < second.1 && second.0 < first.1;
            (meet && above.h_anchor == frame.h_anchor).then_some((above, over, first, second))
        });
        let Some((above, over, first, second)) = joined else {
            stacks.push((frame, group));
            continue;
        };
        let span = (first.0.min(second.0), first.1.max(second.1));
        inset(over, first, span, styles);
        inset(&mut group, second, span, styles);
        // The space after the last paragraph of a frame counts nowhere.
        if let Some(last) = over.last_mut() {
            last.props.spacing_after = Some(Twips::new(0));
            last.props.after_autospacing = Some(false);
        }
        above.x = Some(Twips::new(span.0));
        above.x_align = None;
        above.width = Some(Twips::new(span.1 - span.0));
        above.h_space = wider(above.h_space, frame.h_space);
        above.v_space = wider(above.v_space, frame.v_space);
        over.append(&mut group);
    }
    stacks
}

/// The left and the right edge of a frame that stacks, from its anchor: one
/// at the top of the paragraph, with a height of its own text and a place
/// known before the layout.
fn stack_span(frame: &FrameProps, page: &PageSetup, width_tw: i32) -> Option<(i32, i32)> {
    // Measured between 10 and 20 twips (`sonda642.py`).
    const TOP_TW: i32 = 20;
    let y_tw = frame.y.map_or(0, |y| y.get());
    let on_top = frame.v_anchor.as_deref() == Some("text") && (0..TOP_TW).contains(&y_tw);
    if !on_top || frame.y_align.is_some() || frame.height.is_some() {
        return None;
    }
    let room = match frame.h_anchor.as_deref() {
        Some("page") => page.width.get(),
        _ => width_tw,
    };
    let own = frame.width.map_or(width_tw, |width| width.get());
    let left = match frame.x_align.as_deref() {
        None => frame.x.map_or(0, |x| x.get()),
        Some("left") => 0,
        Some("center") => (room - own) / 2,
        Some("right") => room - own,
        Some(_) => return None,
    };
    Some((left, left + own))
}

/// Keeps the paragraphs of a frame `own` in their place inside the wider
/// box `span`.
fn inset(paragraphs: &mut [Paragraph], own: (i32, i32), span: (i32, i32), styles: &Styles) {
    let (left, right) = (own.0 - span.0, span.1 - own.1);
    if left == 0 && right == 0 {
        return;
    }
    for paragraph in paragraphs {
        let mut indent = styles
            .resolve_paragraph(paragraph)
            .indent
            .unwrap_or_default();
        let wider =
            |side: Option<Twips>, by: i32| Some(Twips::new(side.map_or(0, Twips::get) + by));
        indent.left = wider(indent.left, left);
        indent.right = wider(indent.right, right);
        paragraph.props.indent = Some(indent);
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

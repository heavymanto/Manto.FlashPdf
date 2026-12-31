// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 MantoConvertPdf contributors
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-DROPCAP (R-29): the letters of a drop cap (`w:framePr` with
//! `w:dropCap`) stand on the baseline of the last of the lines they span,
//! as large as their ink needs to reach the top of the first one. The size
//! the file gives them does not count.

use docx_model::{
    AnchorWrap, Block, Document, FrameProps, Indent, LineSpacing, Paragraph, Run, RunContent,
    Textbox, TextboxPosition, TextboxRelative,
};
use docx_styles::Styles;
use fonts::{FontFace, FontStore};
use mantoconvert_units::{Emu, HalfPoints, Twips};
use shaping::{ShapeRun, Shaper};

/// Turns the drop caps of the body into boxes of the paragraph behind them.
/// One without a paragraph behind it, or with anything but plain letters,
/// stays in the flow (declared gaps).
pub(crate) fn raise(model: &mut Document, styles: &Styles, store: &FontStore, shaper: &Shaper) {
    for section in &mut model.sections {
        let mut body: Vec<Block> = Vec::with_capacity(section.body.len());
        for block in std::mem::take(&mut section.body) {
            if let Block::Paragraph(mut host) = block {
                let cap = match body.last() {
                    Some(Block::Paragraph(cap)) => {
                        cap_box(cap, &mut host, styles, store, shaper).map(RunContent::Textbox)
                    }
                    _ => None,
                };
                if let Some(cap) = cap {
                    body.pop();
                    let run = Run {
                        content: vec![cap],
                        ..Run::default()
                    };
                    host.runs.insert(0, run);
                }
                body.push(Block::Paragraph(host));
            } else {
                body.push(block);
            }
        }
        section.body = body;
    }
}

/// The frame of a drop cap and the lines it spans.
fn cap_frame(paragraph: &Paragraph, styles: &Styles) -> Option<FrameProps> {
    let frame = styles.resolve_paragraph(paragraph).frame?;
    matches!(frame.drop_cap.as_deref(), Some("drop" | "margin")).then_some(frame)
}

/// How many lines the letters span: the ones the file declares, else as
/// many as fill the exact height of their paragraph, else three.
fn spanned_lines(cap: &Paragraph, frame: &FrameProps, styles: &Styles, pitch: f64) -> i32 {
    if let Some(lines) = frame.lines {
        return lines.clamp(1, 10) as i32;
    }
    match styles.resolve_paragraph(cap).line_spacing {
        Some(LineSpacing::Exact(height)) if pitch > 0.0 => {
            let lines = f64::from(height.get()) / 20.0 / pitch;
            (lines.round() as i32).clamp(1, 10)
        }
        _ => 3,
    }
}

/// The text of a run that holds nothing else.
fn plain_text(run: &Run) -> Option<String> {
    let texts = run.content.iter().map(|content| match content {
        RunContent::Text(text) => Some(text.as_str()),
        _ => None,
    });
    texts.collect()
}

/// The pitch of the lines of the paragraph and the baseline of the first
/// one, in points.
fn host_lines(
    host: &Paragraph,
    styles: &Styles,
    store: &FontStore,
    shaper: &Shaper,
) -> Option<(f64, f64)> {
    let first = host
        .runs
        .iter()
        .find(|run| plain_text(run).is_some_and(|text| !text.trim().is_empty()))?;
    let props = styles.resolve_run(host, first);
    let (face, _) = crate::wordart::load(store, &props)?;
    let shaped = shaper.shape(&[ShapeRun {
        text: "x".to_owned(),
        face,
        size_pt: f64::from(props.font_size?.get()) / 2.0,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }]);
    let line = shaped.ok()?.break_lines(f64::INFINITY).into_iter().next()?;
    let single = f64::from(line.metrics.single_tw) / 20.0;
    let ascent = line.metrics.ascent_pt;
    let points = |twips: Twips| f64::from(twips.get()) / 20.0;
    Some(match styles.resolve_paragraph(host).line_spacing {
        Some(LineSpacing::Exact(height)) => (points(height), points(height) * 0.8),
        Some(LineSpacing::AtLeast(height)) => {
            let more = (points(height) - single).max(0.0);
            (single + more, ascent + more)
        }
        Some(LineSpacing::Multiple(ratio)) => (single * f64::from(ratio), ascent),
        None => (single, ascent),
    })
}

/// The box of the drop cap `cap` in front of the paragraph `host`, whose
/// first line indent moves to the letters.
fn cap_box(
    cap: &Paragraph,
    host: &mut Paragraph,
    styles: &Styles,
    store: &FontStore,
    shaper: &Shaper,
) -> Option<Textbox> {
    // `sonda643.py`: the ink reaches this much of the way from the baseline
    // to the top of the first line.
    const REACH: f64 = 0.978;
    let frame = cap_frame(cap, styles)?;
    if cap_frame(host, styles).is_some() {
        return None;
    }
    let mut letters: Vec<(FontFace, String)> = Vec::new();
    for run in &cap.runs {
        let text = plain_text(run)?;
        let (face, _) = crate::wordart::load(store, &styles.resolve_run(cap, run))?;
        letters.push((face, text));
    }
    let (mut ink_em, mut advance_em) = (0f64, 0f64);
    for (face, text) in &letters {
        for letter in text.chars() {
            let ink = face.glyph_ink(letter)?;
            ink_em = ink_em.max(ink.ink_y1_em);
            advance_em += ink.advance_em;
        }
    }
    if ink_em <= 0.0 {
        return None;
    }
    let (pitch, first) = host_lines(host, styles, store, shaper)?;
    let lines = spanned_lines(cap, &frame, styles, pitch);
    let baseline = pitch * f64::from(lines - 1) + first;
    let size_pt = baseline * REACH / ink_em;
    let width_tw = (size_pt * advance_em * 20.0) as i32;
    // The box is as high as the lines. An exact line has its baseline at
    // four fifths (L-BOXLINE): this one passes the box, the letters do not.
    let height_tw = (pitch * f64::from(lines) * 20.0) as i32 - 2;

    let resolved = styles.resolve_paragraph(host);
    // The box starts above the space before the paragraph.
    let before = f64::from(resolved.spacing_before.map_or(0, Twips::get)) / 20.0;
    let line_tw = ((before + baseline) * 25.0).round() as i32;
    let mut indent = resolved.indent.unwrap_or_default();
    let tw = |side: Option<Twips>| side.map_or(0, Twips::get);
    let left_tw = tw(indent.left) + tw(indent.first_line) - tw(indent.hanging);
    indent.first_line = Some(Twips::new(0));
    indent.hanging = None;
    host.props.indent = Some(Indent { ..indent });

    let mut own = cap.clone();
    own.props.frame = None;
    own.props.indent = Some(Indent {
        left: Some(Twips::new(0)),
        right: Some(Twips::new(0)),
        first_line: Some(Twips::new(0)),
        hanging: None,
    });
    own.props.spacing_before = Some(Twips::new(0));
    own.props.spacing_after = Some(Twips::new(0));
    own.props.line_spacing = Some(LineSpacing::Exact(Twips::new(line_tw)));
    for run in &mut own.runs {
        run.props.font_size = Some(HalfPoints::new((size_pt * 2.0).round() as u32));
        run.props.position = None;
    }
    Some(Textbox {
        blocks: vec![Block::Paragraph(own.clone())],
        paragraphs: vec![own],
        position: TextboxPosition {
            left_tw,
            width_tw,
            height_tw,
            h_relative: TextboxRelative::Text,
            v_relative: TextboxRelative::Text,
            no_wrap: true,
            wrap: AnchorWrap::Square,
            // The lines beside a box add the indent of the paragraph, which
            // the letters already stand behind.
            dist_right: Emu::new(i64::from(tw(frame.h_space) - tw(indent.left)) * 635),
            ..TextboxPosition::default()
        },
        fill: None,
        stroke: None,
        stroke_width_tw: 0,
        prst_geom: None,
    })
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TBRLPAGE (R-18): a section with `w:textDirection w:val="tbRl"` is the
//! upright page of its swapped sides, turned clockwise. The layout sees the
//! upright page, and the placed lines turn at the end. A section with more
//! than plain text stays horizontal and says so.

use docx_model::{Block, Document, Feature, RunContent, Section, SectionBreakKind, TextDirection};
use docx_styles::Styles;
use mantoconvert_units::Twips;
use pdf_out::{RenderLine, RenderPage};

use crate::FallbackReason;

/// Turns the page of every vertical section upright. The ones that cannot
/// turn lose their direction and leave a reason.
pub(crate) fn stand_upright(document: &mut Document, styles: &Styles) -> Vec<FallbackReason> {
    let mut reasons = Vec::new();
    let bare =
        (document.sections.iter()).all(|section| section.headers_footers.part_names().is_empty());
    for (index, section) in document.sections.iter_mut().enumerate() {
        if section.text_direction.is_some() && !(bare && is_plain(section, styles)) {
            section.text_direction = None;
            reasons.push(FallbackReason {
                feature: Feature::Other("w:textDirection".to_string()),
                location: format!("section[{index}]"),
            });
        }
    }
    // A text that turns opens a page, as another paper does.
    for index in 1..document.sections.len() {
        let (before, here) = (&document.sections[index - 1], &document.sections[index]);
        let turns = before.text_direction != here.text_direction;
        if turns && here.break_kind == SectionBreakKind::Continuous {
            document.sections[index].break_kind = SectionBreakKind::NextPage;
        }
    }
    for section in &mut document.sections {
        if section.text_direction.is_none() {
            continue;
        }
        let page = &mut section.page;
        std::mem::swap(&mut page.width, &mut page.height);
        let margins = page.margins;
        page.margins.top = margins.right;
        page.margins.right = Twips::new(margins.bottom.get().abs());
        page.margins.bottom = margins.left;
        page.margins.left = Twips::new(margins.top.get().abs());
    }
    reasons
}

/// Whether a section holds nothing but text the page can turn.
fn is_plain(section: &Section, styles: &Styles) -> bool {
    section.page_borders.is_none()
        && section.line_numbering.is_none()
        && section.body.iter().all(|block| {
            let Block::Paragraph(paragraph) = block else {
                return false;
            };
            let props = styles.resolve_paragraph(paragraph);
            let framed = props.border_bottom.is_some()
                || props.border_top.is_some()
                || props.border_left.is_some()
                || props.border_right.is_some()
                || props.shading.is_some()
                || props.frame.is_some();
            let mut contents = paragraph.runs.iter().flat_map(|run| &run.content);
            !framed
                && !paragraph.mark_revision
                && contents.all(|content| match content {
                    // Their characters stand upright in the column.
                    RunContent::Text(text) => !text.chars().any(shaping::is_justified_east_asian),
                    RunContent::Tab | RunContent::NoBreakHyphen | RunContent::Break(_) => true,
                    _ => false,
                })
        })
}

/// Turns the lines of a page that was laid out upright.
pub(crate) fn turn_page(page: &mut RenderPage) {
    std::mem::swap(&mut page.width_tw, &mut page.height_tw);
    let width_tw = page.width_tw.get();
    let upright = std::mem::take(&mut page.lines);
    for line in upright {
        let across_tw = width_tw - line.baseline_tw.get();
        for mut run in line.runs {
            let along_tw = run.x_tw;
            run.x_tw = Twips::new(across_tw + run.baseline_offset_tw.get());
            page.lines.push(RenderLine {
                rotated: true,
                downward: true,
                baseline_tw: along_tw,
                runs: vec![run],
                images: Vec::new(),
                math: Vec::new(),
                checkboxes: Vec::new(),
            });
        }
    }
}

/// Whether the text of a section runs down its page.
pub(crate) fn is_turned(section: &Section) -> bool {
    section.text_direction == Some(TextDirection::TopToBottom)
}

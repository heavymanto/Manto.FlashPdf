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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Law L-BOXALIGN (R-29): the place of a text box whose anchor names an
//! alignment instead of an offset, and the room its text keeps from the
//! edge it stands on.

use docx_model::{
    AnchorPosition, PageSetup, PosOrAlign, RelativeFrom, Textbox, TextboxPosition, TextboxRelative,
};

use crate::compose::TextboxLine;

/// The room between the aligned edge and the text, in twips.
const EDGE_GAP_TW: i32 = 114;

/// Take the height the text of a box asks for (L-BOXGROW).
pub(crate) fn grow(position: &mut TextboxPosition, needed_tw: i32, only_text: bool) {
    let shrinks = needed_tw > 0 && !position.least_height && only_text;
    if needed_tw > position.height_tw || shrinks {
        position.height_tw = needed_tw;
    }
}

/// Where an extent stands between two edges.
fn seat(keyword: &str, (from_tw, to_tw): (i32, i32), extent_tw: i32) -> Option<i32> {
    match keyword {
        "left" | "top" => Some(from_tw),
        "center" => Some(from_tw + (to_tw - from_tw - extent_tw) / 2),
        "right" | "bottom" => Some(to_tw - extent_tw),
        _ => None,
    }
}

/// Turn the alignments on the page, and the vertical one on the margins
/// between `text_tw`, into offsets of the same origin. The horizontal
/// margins stay with the columns.
pub(crate) fn settle(position: &mut TextboxPosition, page: &PageSetup, text_tw: (i32, i32)) {
    if position.h_relative == TextboxRelative::Page
        && let Some(keyword) = &position.h_align
        && let Some(left_tw) = seat(keyword, (0, page.width.get()), position.width_tw)
    {
        position.left_tw = left_tw;
        position.h_align = None;
    }
    let edges = match position.v_relative {
        TextboxRelative::Page => (0, page.height.get()),
        TextboxRelative::Margin => (0, text_tw.1 - text_tw.0),
        _ => return,
    };
    if let Some(keyword) = &position.v_align
        && let Some(top_tw) = seat(keyword, edges, position.height_tw)
    {
        position.top_tw = top_tw;
        position.v_align = None;
    }
}

/// The same for an anchored image (law L-IMGVALIGN, R-45): its alignments on
/// the page, the vertical one on the margins and the top of its paragraph.
/// The rest follows the paragraph or the columns.
pub(crate) fn settle_image(position: &mut AnchorPosition, page: &PageSetup, text_tw: (i32, i32)) {
    let (width_tw, height_tw) = (position.extent_cx / 635, position.extent_cy / 635);
    let across = &mut position.horizontal;
    if across.relative_from == RelativeFrom::Page
        && let PosOrAlign::Align(keyword) = &across.pos_or_align
        && let Some(left_tw) = seat(keyword, (0, page.width.get()), width_tw as i32)
    {
        across.pos_or_align = PosOrAlign::Offset(left_tw);
    }
    let down = &mut position.vertical;
    let PosOrAlign::Align(keyword) = &down.pos_or_align else {
        return;
    };
    let edges = match down.relative_from {
        RelativeFrom::Page => (0, page.height.get()),
        RelativeFrom::Margin => (0, text_tw.1 - text_tw.0),
        RelativeFrom::Paragraph if keyword == "top" => (0, 0),
        _ => return,
    };
    if let Some(top_tw) = seat(keyword, edges, height_tw as i32) {
        down.pos_or_align = PosOrAlign::Offset(top_tw);
    }
}

/// The page position of a box of a header or a footer, `None` for an axis
/// that follows its paragraph: there the margins are those of the page.
pub(crate) fn settle_in_part(position: &mut TextboxPosition, page: &PageSetup) {
    let (left_tw, right_tw) = (page.margins.left.get(), page.margins.right.get());
    let (top_tw, bottom_tw) = (page.margins.top.get(), page.margins.bottom.get());
    settle(
        position,
        page,
        (top_tw.abs(), page.height.get() - bottom_tw.abs()),
    );
    if position.v_relative == TextboxRelative::Margin {
        position.top_tw += top_tw.abs();
        position.v_relative = TextboxRelative::Page;
    }
    if position.h_relative != TextboxRelative::Page {
        if let Some(keyword) = &position.h_align
            && let Some(offset_tw) = seat(
                keyword,
                (0, page.width.get() - left_tw - right_tw),
                position.width_tw,
            )
        {
            position.left_tw = offset_tw;
        }
        position.left_tw += left_tw;
        position.h_relative = TextboxRelative::Page;
    }
}

/// Move the text of a box off the edge it is aligned to: always in a header
/// or a footer, in the body only when the box fits its text.
pub(crate) fn clear_edge(textbox: &Textbox, in_part: bool, lines: &mut [TextboxLine]) {
    let position = &textbox.position;
    let on_page = matches!(
        position.v_relative,
        TextboxRelative::Page | TextboxRelative::Margin
    );
    let shift_tw = match position.v_align.as_deref() {
        Some("top") => EDGE_GAP_TW,
        Some("bottom") => -EDGE_GAP_TW,
        _ => return,
    };
    if on_page && (in_part || position.fits_text) {
        for entry in lines {
            entry.top_tw += shift_tw;
            entry.baseline_tw += shift_tw;
            for run in &mut entry.line.runs {
                run.baseline_offset_tw += shift_tw;
            }
        }
    }
}

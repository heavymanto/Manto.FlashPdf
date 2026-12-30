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

//! L-TALLMARGIN (R-29): the text area that a tall header or footer leaves,
//! which is what the shapes seated on the margins follow.

use docx_model::{TextboxPosition, TextboxRelative};
use layout::{Page, SectionFrame};

/// The edges of the text between the parts of a page.
fn between(frame: &SectionFrame, header_tw: Option<i32>, footer_tw: Option<i32>) -> (i32, i32) {
    (
        header_tw.map_or(frame.text_top_tw, |edge| edge.max(frame.text_top_tw)),
        footer_tw.map_or(frame.text_bottom_tw, |edge| edge.min(frame.text_bottom_tw)),
    )
}

/// The frame of a page with the text area it really has.
pub(crate) fn page_frame(sections: &[SectionFrame], pages: &[Page], index: usize) -> SectionFrame {
    let section = pages[index].section;
    let mut frame = sections[section].clone();
    let parts = &frame.hf_variants;
    let opens = index == 0 || pages[index - 1].section != section;
    let (header_tw, footer_tw) = if opens && frame.title_page {
        (parts.first_header_bottom_tw, parts.first_footer_top_tw)
    } else if parts.even_active && index % 2 == 1 {
        (parts.even_header_bottom_tw, parts.even_footer_top_tw)
    } else {
        (frame.header_extent_bottom_tw, frame.footer_extent_top_tw)
    };
    (frame.text_top_tw, frame.text_bottom_tw) = between(&frame, header_tw, footer_tw);
    frame
}

/// How much of the text area the default header and footer take. The boxes
/// of a page with parts of its own follow the same room (declared lacuna).
pub(crate) fn lost_tw(frame: &SectionFrame) -> i32 {
    let (top_tw, bottom_tw) = between(
        frame,
        frame.header_extent_bottom_tw,
        frame.footer_extent_top_tw,
    );
    (top_tw - frame.text_top_tw) + (frame.text_bottom_tw - bottom_tw)
}

/// The halves of the room above a box aligned between the margins: one for
/// the center, two for the bottom.
pub(crate) fn margin_seat(position: &TextboxPosition) -> Option<i32> {
    match position.v_align.as_deref() {
        Some("center") if position.v_relative == TextboxRelative::Margin => Some(1),
        Some("bottom") if position.v_relative == TextboxRelative::Margin => Some(2),
        _ => None,
    }
}

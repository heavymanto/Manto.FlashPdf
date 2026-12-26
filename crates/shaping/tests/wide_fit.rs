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

//! L-WIDEFIT (R-03): when the text left in the paragraph is made of wide
//! letters, more than 0.577 em on average, LibreOffice keeps it whole on
//! the line while it exceeds the room by less than one twip.
//!
//! Measured on 330 words and 330 pairs of words, two faces and six
//! sizes, without an exception.

mod support;

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

/// How many lines `text`, every glyph `advance` thousandths of an em
/// wide, takes at 10 pt in a room of `room_tw` twips.
fn lines(text: &str, advance: u16, room_tw: f64) -> usize {
    let mut spec = FaceSpec::new();
    for character in text.chars() {
        spec = spec.with_glyph(character, advance);
    }
    let run = ShapeRun {
        text: text.to_string(),
        face: face(&spec),
        size_pt: 10.0,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let shaped = Shaper::new().shape(&[run]).expect("shaping succeeds");
    shaped.break_lines(room_tw / 20.0).len()
}

#[test]
fn a_wide_text_may_exceed_by_less_than_a_twip() {
    // Four letters of 0.7 em are 560 twips at 10 pt.
    assert_eq!(lines("NIWA", 700, 559.1), 1, "a word");
    assert_eq!(lines("NI A", 700, 559.1), 1, "two words");
    assert_eq!(lines("NI A", 700, 559.0), 2, "a whole twip is too much");
}

#[test]
fn a_narrow_text_fits_exactly_or_breaks() {
    // Four letters of 0.57 em are 456 twips.
    assert_eq!(lines("ab c", 570, 456.0), 1);
    assert_eq!(lines("ab c", 570, 455.9), 2);
}

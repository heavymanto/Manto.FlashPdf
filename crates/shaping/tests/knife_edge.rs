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

//! L-KNIFE (C3c, the L5-219 matrix): a piece exactly as wide as
//! the thread does NOT fit. The fit comparison is strict: LibreOffice
//! breaks the piece one glyph short (the real matrix wraps "1.000"
//! into "1.00" + "0" in a 711-twip column with default 108-twip cell
//! margins - the word advances exactly 495 twips, the thread is
//! exactly 495 twips, no floating-point noise: 4608/2048 em at 11 pt
//! is 24.75 pt, 495/20 is 24.75 pt). Our `<=` kept the word on the
//! line; the golden master cuts it.
//!
//! Hermetic fast lane: the uniform in-memory face (1 pt per glyph)
//! makes the knife edge exact arithmetic.

mod support;

use fonts::FontFace;
use shaping::{BreakKind, Line, ShapeRun, Shaper};
use support::{FaceSpec, face};

const SIZE: f64 = 10.0;

fn uniform_face(text: &str, units: u16) -> FontFace {
    let mut spec = FaceSpec::new();
    for character in text.chars() {
        spec = spec.with_glyph(character, units);
    }
    face(&spec)
}

fn break_uniform(text: &str, width_pt: f64) -> Vec<Line> {
    let runs = vec![ShapeRun {
        text: text.to_string(),
        face: uniform_face(text, 100),
        size_pt: SIZE,
        kern: false,
        tracking_pt: 0.0,
    }];
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    shaped.break_lines(width_pt)
}

fn projection(lines: &[Line]) -> Vec<(String, BreakKind)> {
    lines
        .iter()
        .map(|line| (line.text.clone(), line.break_kind))
        .collect()
}

#[test]
fn a_piece_exactly_as_wide_as_the_thread_does_not_fit() {
    // "aaaaa" advances exactly 5 pt on a 5 pt thread: the piece does
    // not fit - the paragraph does not close here, the emergency cut
    // stops one glyph short ("aaaa" + "a").
    let lines = break_uniform("aaaaa", 5.0);
    assert_eq!(
        projection(&lines),
        vec![
            ("aaaa".to_string(), BreakKind::EmergencyCut),
            ("a".to_string(), BreakKind::ParagraphEnd),
        ]
    );
}

#[test]
fn a_piece_one_epsilon_wider_than_the_thread_still_fits_when_strictly_shorter() {
    // 4 pt on a 5 pt thread: fits, one line, no cut.
    let lines = break_uniform("aaaa", 5.0);
    assert_eq!(
        projection(&lines),
        vec![("aaaa".to_string(), BreakKind::ParagraphEnd)]
    );
}

#[test]
fn a_single_word_knife_edge_breaks_after_the_last_glyph_that_strictly_fits() {
    // The real shape of the L5-219 cell: "1.000" (5 glyphs, 5 pt) on
    // a 5 pt thread -> "1.00" + "0", the same cut the golden master
    // renders in the correlation matrix.
    let lines = break_uniform("1.000", 5.0);
    assert_eq!(
        projection(&lines),
        vec![
            ("1.00".to_string(), BreakKind::EmergencyCut),
            ("0".to_string(), BreakKind::ParagraphEnd),
        ]
    );
}

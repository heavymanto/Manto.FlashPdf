// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or
// modify it under the terms of the GNU Affero General Public
// License, version 3, as published by the Free Software
// Foundation, version 3 of the License.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C2 (G3, stability tier): a run in an RTL script shapes and
//! breaks WITHOUT panicking.
//!
//! The production evidence (the real L5-180, pashto complaint
//! form): the composition thread panicked in `line()` - "byte
//! range starts at 398 but ends at 273" - because rustybuzz
//! returns RTL glyphs in VISUAL order, so the glyph byte ranges
//! are not monotonic: `glyphs[start].byte_start` (the leftmost,
//! logically LAST character) exceeds `glyphs[end - 1].byte_end`
//! (the logically FIRST character) and the text slice inverts.
//!
//! The law (stability only - the bidi line assembly is a separate
//! law to measure): the shape call is `Ok`, the run breaks into
//! lines, and every character survives in the line texts - the
//! line text is the COVERING byte range of its glyphs, whatever
//! their visual order (plan rule 8: typed errors, never a panic).

mod support;

use fonts::FontFace;
use shaping::{ShapeRun, Shaper};

const SIZE: f64 = 10.0;

/// A face carrying the five Hebrew letters, one glyph each, 1 pt
/// wide: Hebrew is an RTL script without joining behaviour, so
/// rustybuzz guesses RightToLeft and returns the glyphs reversed.
fn rtl_face() -> FontFace {
    let mut spec = support::FaceSpec::new();
    for character in "אבגדה".chars() {
        spec = spec.with_glyph(character, 100);
    }
    support::face(&spec)
}

#[test]
fn an_rtl_run_shapes_and_breaks_without_panicking() {
    let runs = vec![ShapeRun {
        text: "אבגדה".to_string(),
        face: rtl_face(),
        size_pt: SIZE,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }];
    let shaped = Shaper::new().shape(&runs).expect("the RTL run shapes");
    // The thread fits all five 1 pt glyphs: one line.
    let lines = shaped.break_lines(5.0);
    assert!(!lines.is_empty(), "the run breaks into lines");
    let total: usize = lines.iter().map(|line| line.text.chars().count()).sum();
    assert_eq!(
        total, 5,
        "every character survives in the line texts, got {lines:?}"
    );
    // The covering law: the single line's text is the whole run.
    assert_eq!(lines[0].text, "אבגדה", "the line text covers the run");
}

#[test]
fn an_rtl_run_broken_mid_run_never_panics_and_loses_no_character() {
    // The production case (L5-180): the RTL text wraps across
    // lines. The break machinery maps byte positions to glyph
    // indices assuming ascending byte order - the visual order
    // of an RTL run violates it. Stability tier: no panic, every
    // character survives somewhere (the intra-line visual order
    // is the bidi assembly law, a separate measure).
    let runs = vec![ShapeRun {
        text: "אבגדה אבגדה".to_string(),
        face: rtl_face(),
        size_pt: SIZE,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }];
    let shaped = Shaper::new().shape(&runs).expect("the RTL run shapes");
    // 11 pt of glyphs on a 5 pt thread: the run must wrap.
    let lines = shaped.break_lines(5.0);
    assert!(lines.len() >= 2, "the run wraps, got {lines:?}");
    // Every LETTER survives the wrap somewhere (the breaking
    // space may legitimately be excluded by a space break - the
    // LTR rule - so the invariant is the letters).
    let mut letters: Vec<char> = lines
        .iter()
        .flat_map(|line| line.text.chars())
        .filter(|c| !c.is_whitespace())
        .collect();
    letters.sort();
    let mut expected: Vec<char> = "אבגדהאבגדה".chars().collect();
    expected.sort();
    assert_eq!(
        letters, expected,
        "every letter survives the wrap, got {lines:?}"
    );
}

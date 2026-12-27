// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the space-floor tracking law (task T28t, I-05
//! amendment, ratifica differita).
//!
//! Law (measured black-box on the golden master, `TMP\t28\t28t\`:
//! `o2-tracking.txt` and `o2-window.txt`): a run's character tracking
//! never reduces the advance of a plain space glyph (U+0020) below
//! its natural width. The reference ignores a negative `w:spacing`
//! on spaces entirely (measured gaps 3.34 pt unchanged at tracking
//! -3/-30/-60/-100 twentieths) while applying a positive one
//! (+3 -> 3.49); letters take both signs (86.60 -> 85.22 pt at -3).
//! Real-act consequence: the DDS1/REN3 body carries ~20 tracked
//! space runs per line (w:spacing -1..-11, the Word boilerplate of
//! the Trasparenza acts), so applying the negative tracking made
//! our lines up to ~3 pt shorter and the hyphen piece "6-" of
//! "6-bis" fit where the reference wraps the word whole.
//!
//! RED stage: runtime (the law contradicts the T12e note "spaces
//! included" for the negative sign only - positive tracking on
//! spaces keeps working, `tracking_applies_to_spaces_too` stays
//! green).

mod support;

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

const SIZE_PT: f64 = 10.0;

/// The tracking fixture face of `tracking_kern.rs`: letters at 500
/// units (5 pt), space at 250 (2.5 pt), upem 1000.
fn plain_face() -> FaceSpec {
    FaceSpec::new()
        .with_glyph('A', 500)
        .with_glyph('B', 500)
        .with_glyph('C', 500)
        .with_glyph('D', 500)
        .with_glyph(' ', 250)
}

fn shape_one(text: &str, tracking_pt: f64) -> shaping::ShapedText {
    Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
            face: face(&plain_face()),
            size_pt: SIZE_PT,
            kern: false,
            tracking_pt,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])
        .expect("the fixture face shapes")
}

fn assert_advances(shaped: &shaping::ShapedText, expected: &[f64]) {
    let got: Vec<f64> = (0..shaped.glyph_count())
        .map(|index| shaped.glyph(index).advance_pt)
        .collect();
    assert_eq!(got.len(), expected.len());
    for (got, expected) in got.iter().zip(expected) {
        assert!((got - expected).abs() < 1e-9, "{got} is not {expected}");
    }
}

/// L-TRACKEND (R-03, `sonda429` and `sonda430`): a negative tracking
/// reaches the spaces too, and spares the last glyph of its stretch.
#[test]
fn negative_tracking_spares_only_the_last_glyph() {
    assert_advances(&shape_one("A B", -0.5), &[4.5, 2.0, 5.0]);
    assert_advances(&shape_one("AB ", -0.5), &[4.5, 4.5, 2.5]);
    assert_advances(&shape_one("  ", -0.5), &[2.0, 2.5]);
}

/// The measure behind the old space floor: a run of one space.
#[test]
fn a_lone_space_keeps_its_natural_width() {
    assert_advances(&shape_one(" ", -3.0), &[2.5]);
}

/// L-TRACKEND: equal formatting goes on into the next run; a no-break
/// space stands alone.
#[test]
fn the_stretch_of_equal_formatting_decides_the_last_glyph() {
    let run = |text: &str| ShapeRun {
        text: text.to_string(),
        face: face(&plain_face().with_glyph('\u{a0}', 250)),
        size_pt: SIZE_PT,
        kern: false,
        tracking_pt: -0.5,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let shape = |runs: &[ShapeRun]| Shaper::new().shape(runs).expect("the fixture face shapes");
    let runs = [run("A "), run("B")];
    let joined = shape(&runs).with_portions(&[true, false]);
    assert_advances(&joined, &[4.5, 2.0, 5.0]);
    assert_eq!(
        joined.break_lines(11.6).len(),
        1,
        "the line is 11.5 pt wide"
    );
    let divided = shape(&runs).with_portions(&[true, true]);
    assert_advances(&divided, &[4.5, 2.5, 5.0]);
    assert_advances(&shape(&[run("AB\u{a0}CD")]), &[4.5, 5.0, 2.5, 4.5, 5.0]);
}

#[test]
fn positive_tracking_still_grows_a_space() {
    let shaped = shape_one("A B", 0.5);
    assert!(
        (shaped.glyph(1).advance_pt - 3.0).abs() < 1e-9,
        "positive tracking applies to the space: 2.5 + 0.5, got {}",
        shaped.glyph(1).advance_pt
    );
}

#[test]
fn the_space_floor_moves_the_break_back() {
    // The real-act shape: the word runs carry no tracking, the space
    // run does (Word splits every space into its own run). "CC DD"
    // measures 22.5 pt with the floored space, 22.0 pt with the
    // tracked one: at 22.2 pt of thread the law breaks the line
    // where the buggy width fits it whole.
    let spec = plain_face();
    let shaped = Shaper::new()
        .shape(&[
            ShapeRun {
                text: "CC".to_string(),
                face: face(&spec),
                size_pt: SIZE_PT,
                kern: false,
                tracking_pt: 0.0,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
            ShapeRun {
                text: " ".to_string(),
                face: face(&spec),
                size_pt: SIZE_PT,
                kern: false,
                tracking_pt: -0.5,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
            ShapeRun {
                text: "DD".to_string(),
                face: face(&spec),
                size_pt: SIZE_PT,
                kern: false,
                tracking_pt: 0.0,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
        ])
        .expect("the fixture face shapes");
    let lines = shaped.break_lines(22.2);
    assert_eq!(
        lines.len(),
        2,
        "the floored space keeps the natural 22.5 pt line: CC | DD, got {} lines",
        lines.len()
    );
    assert_eq!(
        lines[0].text.trim_end(),
        "CC",
        "first line holds the first word"
    );
    assert_eq!(lines[1].text, "DD", "second line holds the second word");
}

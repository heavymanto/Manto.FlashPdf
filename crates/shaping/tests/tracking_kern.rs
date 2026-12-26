// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the run tracking and kerning in shaping (task T12e,
//! I-05 amendment ratified 13 Nov 2026).
//!
//! Laws (evidence `TMP\t12e\passo0\`, black-box probes on the golden
//! master, no LO source read):
//!
//! - tracking T1/T2: `tracking_pt` adds to the advance of EVERY
//!   glyph of the run, spaces included, additively with kern; the
//!   R-03 break sees the tracked widths (T4);
//! - kern K1/K3/K5: `kern: true` activates the `kern` feature of
//!   rustybuzz for the run (pair kerning from the face tables);
//!   `kern: false` leaves the natural advances. The kern value lands
//!   entirely on the LEFT glyph of the pair (the legacy-table split
//!   representation is folded: the right glyph's offset joins the
//!   previous advance, ink positions unchanged).
//!
//! RED stage: compile-time (`ShapeRun::kern`, `ShapeRun::tracking_pt`).

mod support;

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

const SIZE_PT: f64 = 10.0;

/// The tracking fixture face: letters at 500 units, space at 250,
/// upem 1000 - every letter advances 5 pt, the space 2.5 pt.
/// 'D' is mapped too (fixture fix of the GREEN stage: the original
/// face left it unmapped, so the second word of the break test
/// advanced 0 + tracking and the expected multi-line emergency cuts
/// never happened).
fn plain_face() -> FaceSpec {
    FaceSpec::new()
        .with_glyph('A', 500)
        .with_glyph('B', 500)
        .with_glyph('C', 500)
        .with_glyph('D', 500)
        .with_glyph(' ', 250)
}

/// The kern fixture face: same letters plus one kern pair
/// ('A', 'V') = -80 font units.
fn kerned_face() -> FaceSpec {
    plain_face()
        .with_glyph('V', 500)
        .with_kern_pair('A', 'V', -80)
}

fn shape_one(spec: &FaceSpec, text: &str, kern: bool, tracking_pt: f64) -> shaping::ShapedText {
    Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
            face: face(spec),
            size_pt: SIZE_PT,
            kern,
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

#[test]
fn tracking_adds_to_every_glyph_advance() {
    let shaped = shape_one(&plain_face(), "AB", false, 0.5);
    assert!(
        (shaped.glyph(0).advance_pt - 5.5).abs() < 1e-9,
        "A: 5 pt natural + 0.5 tracking, got {}",
        shaped.glyph(0).advance_pt
    );
    assert!(
        (shaped.glyph(1).advance_pt - 5.5).abs() < 1e-9,
        "B: 5 pt natural + 0.5 tracking, got {}",
        shaped.glyph(1).advance_pt
    );
}

#[test]
fn tracking_applies_to_spaces_too() {
    // T2: the space is a glyph like the others (probe evidence: the
    // golden master emits the tracking adjustment after spaces).
    let shaped = shape_one(&plain_face(), "A B", false, 0.5);
    assert!(
        (shaped.glyph(1).advance_pt - 3.0).abs() < 1e-9,
        "space: 2.5 pt natural + 0.5 tracking, got {}",
        shaped.glyph(1).advance_pt
    );
}

#[test]
fn tracking_moves_the_break_points() {
    // T4: the fit decision includes the tracking. "CC DD" at width
    // 10.2 pt: untracked "CC" (10 pt) fits on a line; tracked by
    // 0.5 pt the word measures 11 pt and only emergency cuts fit.
    let plain = shape_one(&plain_face(), "CC DD", false, 0.0);
    let tracked = shape_one(&plain_face(), "CC DD", false, 0.5);
    let plain_lines = plain.break_lines(10.2);
    let tracked_lines = tracked.break_lines(10.2);
    assert_eq!(
        plain_lines.len(),
        2,
        "untracked: CC | DD, got {}",
        plain_lines.len()
    );
    assert_eq!(plain_lines[0].text, "CC", "untracked first line");
    assert!(
        tracked_lines.len() > 2,
        "tracked: the 11 pt word no longer fits at 10.2 pt, got {} lines",
        tracked_lines.len()
    );
}

#[test]
fn kern_on_places_the_whole_pair_value_on_the_left_glyph() {
    // K3/K5 with the folding note: the pair (A, V) = -80 units at
    // upem 1000 -> A advances 4.2 pt, V 5 pt, no residual offsets.
    let shaped = shape_one(&kerned_face(), "AV", true, 0.0);
    assert!(
        (shaped.glyph(0).advance_pt - 4.2).abs() < 1e-9,
        "A with kern: 4.2 pt, got {}",
        shaped.glyph(0).advance_pt
    );
    assert!(
        (shaped.glyph(1).advance_pt - 5.0).abs() < 1e-9,
        "V after kern: 5 pt, got {}",
        shaped.glyph(1).advance_pt
    );
    assert!(
        shaped.glyph(1).x_offset_pt.abs() < 1e-9,
        "the split offset is folded onto the left advance, got {}",
        shaped.glyph(1).x_offset_pt
    );
}

#[test]
fn kern_off_leaves_the_natural_advances() {
    // The T10 policy holds where the run does not ask for kerning.
    let shaped = shape_one(&kerned_face(), "AV", false, 0.0);
    assert!(
        (shaped.glyph(0).advance_pt - 5.0).abs() < 1e-9,
        "A without kern: 5 pt, got {}",
        shaped.glyph(0).advance_pt
    );
    assert!(
        (shaped.glyph(1).advance_pt - 5.0).abs() < 1e-9,
        "V without kern: 5 pt, got {}",
        shaped.glyph(1).advance_pt
    );
}

#[test]
fn kern_and_tracking_are_additive() {
    // K5: kern_pair + tracking on the same glyph (probe B2: the
    // golden adjustments are exactly the sum).
    let shaped = shape_one(&kerned_face(), "AV", true, 0.5);
    assert!(
        (shaped.glyph(0).advance_pt - 4.7).abs() < 1e-9,
        "A with kern + tracking: 4.2 + 0.5, got {}",
        shaped.glyph(0).advance_pt
    );
    assert!(
        (shaped.glyph(1).advance_pt - 5.5).abs() < 1e-9,
        "V with tracking: 5 + 0.5, got {}",
        shaped.glyph(1).advance_pt
    );
}

#[test]
fn kern_across_runs_stays_per_run() {
    // K4 (lacuna, by design): the pair is only kerned inside one
    // run - 'A' ending a run and 'V' starting the next is not a
    // pair. Both runs ask for kerning; the advances stay natural.
    let shaper = Shaper::new();
    let spec = kerned_face();
    let shaped = shaper
        .shape(&[
            ShapeRun {
                text: "A".to_string(),
                face: face(&spec),
                size_pt: SIZE_PT,
                kern: true,
                tracking_pt: 0.0,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
            ShapeRun {
                text: "V".to_string(),
                face: face(&spec),
                size_pt: SIZE_PT,
                kern: true,
                tracking_pt: 0.0,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
        ])
        .expect("the two runs shape");
    assert!(
        (shaped.glyph(0).advance_pt - 5.0).abs() < 1e-9,
        "A at a run boundary: natural 5 pt, got {}",
        shaped.glyph(0).advance_pt
    );
    assert!(
        (shaped.glyph(1).advance_pt - 5.0).abs() < 1e-9,
        "V at a run boundary: natural 5 pt, got {}",
        shaped.glyph(1).advance_pt
    );
}

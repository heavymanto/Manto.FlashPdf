// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the space-floor tracking law at the emission seat
//! (task T28t, I-08 `LineRun::tracking_tw`, ratifica differita).
//!
//! Law (measured black-box, `TMP\t28\t28t\o2-tracking.txt`): a
//! negative `w:spacing` never reaches the pen step of a plain space
//! glyph - the integer-pen contribution, the phi walk and the
//! justify N-sum all read the space's natural advance - while
//! letters take both signs. The mirrors of the shaping suite
//! `space_floor.rs` on the placement laws of `lo_law.rs`.
//!
//! RED stage: runtime (the current pen applies the tracking to
//! every advancing glyph).

use docx_model::Alignment;
use engine::align::{ComposedLine, LineGlyph, LineRun, place_line};
use pdf_out::{Color, PlacedRun};

/// One inch of left edge, 7200 tw of thread (the lo_law fixtures).
const BOX_LEFT: i32 = 1440;
const BOX_WIDTH: i32 = 7200;

/// A plain black run at 11 pt on font 0, 1000 units per em.
fn run() -> LineRun {
    LineRun {
        font: 0,
        size_pt: 11.0,
        color: Color::default(),
        underline: false,
        highlight: None,
        baseline_offset_tw: 0,
        units_per_em: 1000,
        tracking_tw: 0,
        revision: None,
        scale: 1.0,
        zero_ink: false,
        glyph_scale: 1.0,
    }
}

/// A run carrying `tracking_tw` twips of character tracking.
fn tracked_run(tracking_tw: i32) -> LineRun {
    LineRun {
        tracking_tw,
        revision: None,
        ..run()
    }
}

/// A word glyph of `units` font units on run 0.
fn glyph(id: u16, units: i32) -> LineGlyph {
    LineGlyph {
        id,
        advance_pt: units as f64 / 1000.0 * 11.0,
        run: 0,
        stretchable: false,
        advance_units: units,
        x_offset_pt: 0.0,
        gap_tw: 0,
        east_asian: false,
    }
}

/// The last glyph of a stretch tracked by `-back_tw` twips.
fn held(id: u16, units: i32, back_tw: i32) -> LineGlyph {
    LineGlyph {
        gap_tw: back_tw,
        ..glyph(id, units)
    }
}

/// A stretchable space glyph (id 3, the lo_law convention).
fn space(units: i32) -> LineGlyph {
    LineGlyph {
        id: 3,
        stretchable: true,
        ..glyph(3, units)
    }
}

/// The line under test.
fn line(
    alignment: Alignment,
    last_line: bool,
    glyphs: Vec<LineGlyph>,
    runs: Vec<LineRun>,
    width_pt: f64,
) -> ComposedLine {
    ComposedLine {
        centre_pt: None,
        alignment,
        last_line,
        // L-COMPR-LAST flip: the helper's lines are never compressed.
        compressed: false,
        marker: None,
        anchors: Vec::new(),
        runs,
        glyphs,
        actual: Vec::new(),
        uses: Vec::new(),
        images: Vec::new(),
        math: Vec::new(),
        checkboxes: Vec::new(),
        width_pt,
    }
}

type ExpectedGlyph = (u16, f64, f64);
type ExpectedRun = (i32, &'static [ExpectedGlyph]);

fn assert_runs(placed: &[PlacedRun], expected: &[ExpectedRun]) {
    assert_eq!(placed.len(), expected.len(), "placed run count");
    for (placed, (origin, glyphs)) in placed.iter().zip(expected) {
        assert_eq!(placed.x_tw.get(), *origin, "origin of the run");
        assert_eq!(placed.glyphs.len(), glyphs.len(), "glyph count");
        for (glyph, (id, advance, x_offset)) in placed.glyphs.iter().zip(glyphs.iter()) {
            assert_eq!(glyph.id, *id, "glyph id");
            assert!(
                (glyph.advance_pt - advance).abs() < 1e-9,
                "advance of glyph {id}: got {}, want {advance}",
                glyph.advance_pt
            );
            assert!(
                (glyph.x_offset_pt - x_offset).abs() < 1e-9,
                "x offset of glyph {id}"
            );
        }
    }
}

#[test]
fn left_line_negative_tracking_reaches_the_space() {
    // A(500u) + space(250u) + B(500u) at 11 pt in a run tracked
    // -10 tw: the first letter steps 100 tw (5.005 pt emitted by the
    // per-mille law), the space 45 tw (2.255 pt), the last glyph of the
    // stretch its natural 110 tw (L-TRACKEND).
    let placed = place_line(
        &line(
            Alignment::Left,
            true,
            vec![glyph(40, 500), space(250), held(41, 500, 10)],
            vec![tracked_run(-10)],
            13.0,
        ),
        BOX_LEFT,
        BOX_WIDTH,
    );
    assert_runs(
        &placed,
        &[(1442, &[(40, 5.005, 0.0), (3, 2.255, 0.0), (41, 5.5, 0.0)])],
    );
}

#[test]
fn justified_line_the_stretch_sums_the_tracked_space() {
    // Same glyphs, justified, box 261 tw: N = 100 + 45 + 110 = 255
    // (the last glyph natural), e = floor((261 + 1 - 255)/1) = 7 split
    // e_l = 3 on the letter and e_s = 4 on the space.
    let placed = place_line(
        &line(
            Alignment::Justify,
            false,
            vec![glyph(40, 500), space(250), held(41, 500, 10)],
            vec![tracked_run(-10)],
            12.75,
        ),
        BOX_LEFT,
        261,
    );
    assert_runs(
        &placed,
        &[(1442, &[(40, 5.148, 0.0), (3, 2.453, 0.0), (41, 5.5, 0.0)])],
    );
}

#[test]
fn positive_tracking_still_applies_to_the_space() {
    // +10 tw: the space steps 65 tw (3.234 pt emitted), the letters
    // 120 tw (5.984 pt) - the floor only guards the negative sign.
    let placed = place_line(
        &line(
            Alignment::Left,
            true,
            vec![glyph(40, 500), space(250), glyph(41, 500)],
            vec![tracked_run(10)],
            15.0,
        ),
        BOX_LEFT,
        BOX_WIDTH,
    );
    assert_runs(
        &placed,
        &[(1442, &[(40, 5.984, 0.0), (3, 3.234, 0.0), (41, 5.984, 0.0)])],
    );
}

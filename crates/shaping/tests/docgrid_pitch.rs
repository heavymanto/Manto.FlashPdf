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

//! L1 tests of the document-grid line pitch (L-GRIDLAW, `w:docGrid
//! w:type="lines"`). Measured on LibreOffice 26.2.6.3 over a 72-cell
//! matrix (pitch 312/360/480 x corpo 10..24 x Times/Arial/Calibri):
//! the body-to-body step is `ceil(natural / pitch) * pitch`, where
//! `natural` is the font's hhea `descent + ascent + lineGap` at the
//! body size - the same quantity the engine's natural step already
//! carries (R-02 D4). 72 of 72 cells agree.
//!
//! Hermetic: literal `LineMetrics`, no faces, no I/O. Fast lane.

use shaping::{LineMetrics, grid_line_advance_tw};

/// A line whose natural step (descent + ascent) is `sum_pt` points:
/// the descent carries `0.4 * sum_pt` and the ascent `0.6 * sum_pt`,
/// so `descent(prev) + ascent(next)` is `sum_pt` when both lines match.
fn line(sum_pt: f64) -> LineMetrics {
    LineMetrics {
        ascent_pt: sum_pt * 0.6,
        ambient_ascent_pt: 0.0,
        descent_pt: sum_pt * 0.4,
        single_tw: (sum_pt * 20.0).round() as i32,
        blank_single_tw: 0,
    }
}

#[test]
fn natural_below_one_cell_takes_one_cell() {
    // Times 12 pt: 1.1499 * 12 = 13.80 < 15.60 -> one cell.
    let step = grid_line_advance_tw(&line(13.80), &line(13.80), 312);
    assert_eq!(step, 312);
}

#[test]
fn natural_above_one_cell_takes_two_cells() {
    // Times 14 pt: 1.1499 * 14 = 16.10 > 15.60 -> two cells.
    let step = grid_line_advance_tw(&line(16.10), &line(16.10), 312);
    assert_eq!(step, 624);
}

#[test]
fn calibri_13pt_already_takes_two_cells() {
    // Calibri 13 pt: 1.2207 * 13 = 15.87 > 15.60 -> two cells.
    let step = grid_line_advance_tw(&line(15.87), &line(15.87), 312);
    assert_eq!(step, 624);
}

#[test]
fn pitch_360_one_cell_at_fourteen_points() {
    // Times 14 pt on pitch 360 (18 pt): 16.10 < 18 -> one cell.
    let step = grid_line_advance_tw(&line(16.10), &line(16.10), 360);
    assert_eq!(step, 360);
}

#[test]
fn exact_multiple_of_the_pitch_is_not_bumped() {
    // A natural step of exactly one cell stays one cell (ceil, not +1).
    let step = grid_line_advance_tw(&line(15.60), &line(15.60), 312);
    assert_eq!(step, 312);
}

#[test]
fn zero_pitch_leaves_the_natural_step_untouched() {
    // linePitch absent or zero: the grid is inert, no rounding.
    let step = grid_line_advance_tw(&line(13.80), &line(13.80), 0);
    assert_eq!(step, 276);
}

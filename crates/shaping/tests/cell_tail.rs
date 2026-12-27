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

//! L-CELLTAIL (R-02): the space below the last line of a cell under a
//! multiple line spacing, `sonda394.py` ... `sonda396.py`.

use shaping::cell_tail_lead_tw;

/// The single line of the style as the engine resolves it.
fn single(half_points: i32) -> i32 {
    (2355.0 / 2048.0 * f64::from(half_points) * 10.0).round() as i32
}

#[test]
fn the_tail_follows_the_size_of_the_style() {
    let lines = [250, 259, 264, 276, 290, 300, 312, 340, 360, 480, 600];
    for (size, expected) in [
        (24, [11, 22, 27, 41, 57, 68, 82, 115, 137, 275, 414]),
        (22, [10, 20, 25, 37, 53, 63, 75, 106, 126, 252, 379]),
        (20, [9, 18, 23, 34, 48, 57, 68, 96, 115, 230, 345]),
        (28, [12, 25, 32, 48, 67, 80, 96, 135, 160, 321, 482]),
        (18, [8, 16, 20, 31, 43, 51, 62, 86, 103, 207, 310]),
        (21, [9, 19, 24, 36, 50, 60, 72, 101, 120, 241, 362]),
    ] {
        let tails = lines.map(|line| cell_tail_lead_tw(line, single(size)));
        assert_eq!(tails, expected, "size {size}");
    }
}

#[test]
fn the_percentage_is_rounded_in_hundredths_of_a_millimetre() {
    // 260 / 240 is 108.33 %, yet LibreOffice renders 109 %.
    assert_eq!(cell_tail_lead_tw(259, single(40)), 36);
    assert_eq!(cell_tail_lead_tw(260, single(40)), 41);
    assert_eq!(cell_tail_lead_tw(282, single(40)), 78);
    assert_eq!(cell_tail_lead_tw(283, single(40)), 82);
}

#[test]
fn any_other_height_keeps_the_plain_product() {
    assert_eq!(cell_tail_lead_tw(480, 240), 240);
    assert_eq!(cell_tail_lead_tw(480, 0), 0);
}

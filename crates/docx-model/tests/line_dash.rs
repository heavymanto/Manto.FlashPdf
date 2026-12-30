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

//! L-DASH (R-29, `sonda592.py`): the lengths of a dashed line.

use docx_model::{LineCap, LineDash};

fn lengths(name: &str, cap: LineCap) -> Vec<f64> {
    let dash = LineDash::preset(name, cap).expect("a dashed preset");
    let lengths = dash.lengths(1.5).into_iter();
    lengths.map(|at| (at * 1000.0).round() / 1000.0).collect()
}

#[test]
fn a_preset_counts_in_line_widths() {
    for (name, expected) in [
        ("dot", vec![1.5, 4.5]),
        ("dash", vec![6.0, 4.5]),
        ("lgDash", vec![12.0, 4.5]),
        ("dashDot", vec![6.0, 4.5, 1.5, 4.5]),
        ("lgDashDot", vec![12.0, 4.5, 1.5, 4.5]),
        ("lgDashDotDot", vec![12.0, 4.5, 1.5, 4.5, 1.5, 4.5]),
        ("sysDash", vec![4.5, 1.5]),
        ("sysDot", vec![1.5, 1.5]),
        ("sysDashDot", vec![4.5, 1.5, 1.5, 1.5]),
        ("sysDashDotDot", vec![4.5, 1.5, 1.5, 1.5, 1.5, 1.5]),
    ] {
        assert_eq!(lengths(name, LineCap::Flat), expected, "{name}");
    }
    for name in ["solid", "", "boh"] {
        assert_eq!(LineDash::preset(name, LineCap::Flat), None);
    }
}

#[test]
fn a_round_or_square_end_eats_into_the_gap() {
    for cap in [LineCap::Round, LineCap::Square] {
        assert_eq!(lengths("dash", cap), [4.515, 5.985]);
        assert_eq!(lengths("sysDot", cap), [0.015, 2.985]);
    }
}

#[test]
fn a_custom_pattern_counts_in_hundredths_of_a_percent() {
    let dash = LineDash::custom(&[(500_000, 200_000), (100_000, 200_000)], LineCap::Flat);
    let lengths = dash.expect("a pattern").lengths(1.5);
    assert_eq!(lengths, [7.5, 3.0, 1.5, 3.0]);
    assert_eq!(LineDash::custom(&[], LineCap::Flat), None);
    assert_eq!(
        LineDash::custom(&[(0, 0), (100_000, 0)], LineCap::Flat),
        None
    );
    let long = LineDash::custom(&[(100_000, 100_000); 5000], LineCap::Round);
    assert_eq!(long.expect("a pattern").steps.len(), 64);
}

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
// License along with this program.
// <https://www.gnu.org/licenses/>.

//! L-SIGNBRACKET (R-03, `sonda432.py` and `sonda433.py`): a line may end
//! between a currency, percent, degree or plus sign and an opening bracket,
//! unless a number follows the bracket.

mod support;

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

/// The lines of "AAA AA<token>" in a box that holds "AAA AA" and one more
/// character of 5 pt.
fn lines_of(token: &str) -> Vec<String> {
    let mut spec = FaceSpec::new().with_glyph(' ', 250);
    for character in "ABC£$%+±([{«.,1".chars() {
        spec = spec.with_glyph(character, 500);
    }
    Shaper::new()
        .shape(&[ShapeRun {
            text: format!("AAA AA{token}"),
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
        }])
        .expect("the fixture face shapes")
        .break_lines(33.0)
        .iter()
        .map(|line| line.text.trim_end().to_string())
        .collect()
}

#[test]
fn a_sign_lets_go_of_the_bracket_behind_it() {
    for sign in ["£", "$", "%", "+", "±"] {
        for bracket in ["(", "[", "{"] {
            assert_eq!(
                lines_of(&format!("{sign}{bracket}BC")),
                [format!("AAA AA{sign}"), format!("{bracket}BC")]
            );
        }
    }
}

#[test]
fn a_number_in_the_bracket_holds_the_sign() {
    for rest in ["(1B", "[.1", "«BC"] {
        assert_eq!(
            lines_of(&format!("£{rest}")),
            ["AAA".to_string(), format!("AA£{rest}")]
        );
    }
}

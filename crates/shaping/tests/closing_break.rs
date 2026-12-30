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

//! L-CLOSEBREAK (R-03, `sonda587.py`, `sonda588.py`, `sonda590.py`): a line
//! may end inside a word behind a closing or a dividing sign, when an
//! opening bracket or a currency-like sign comes next.

mod support;

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

/// The lines of "AAA AA<token>" in a box that holds "AAA AA" and
/// `more` characters of 5 pt.
fn lines_of(token: &str, more: usize) -> Vec<String> {
    let mut spec = FaceSpec::new().with_glyph(' ', 250);
    for character in "AB45.,;:)]}([{%$+|\\\u{2026}\u{201d}*".chars() {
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
        .break_lines(28.0 + 5.0 * more as f64)
        .iter()
        .map(|line| line.text.trim_end().to_string())
        .collect()
}

fn parted(sign: &str, rest: &str) -> bool {
    let lines = lines_of(&format!("{sign}{rest}"), sign.chars().count());
    let whole = ["AAA".to_string(), format!("AA{sign}{rest}")];
    if lines == whole {
        return false;
    }
    assert_eq!(lines, [format!("AAA AA{sign}"), rest.to_string()]);
    true
}

#[test]
fn a_closing_sign_lets_go_of_an_opening_bracket() {
    for sign in [
        ".", ",", ";", ":", ")", "]", "}", "|", "\u{2026}", "\\", ").", "4)",
    ] {
        for rest in ["(BB", "[BB", "{BB"] {
            assert!(parted(sign, rest), "{sign}{rest}");
        }
    }
    // A number in the bracket changes nothing here.
    assert!(parted(".", "(4)B") && parted("4.", "(4)B"));
    assert!(!parted("*", "(BB") && !parted("\u{201d}", "(BB") && !parted("", "(BB"));
}

#[test]
fn a_sign_of_measure_opens_a_line_unless_a_number_leads_to_it() {
    for rest in ["$BB", "+4B", "%BB", "\\BB"] {
        for sign in [
            ".",
            ")",
            "]",
            "}",
            "|",
            "\u{2026}",
            "%",
            "\\",
            "4%",
            "4\u{2026}",
            "4|",
        ] {
            assert!(parted(sign, rest), "{sign}{rest}");
        }
        for sign in ["4.", "4,", "4)", "4].", "4}", "", "*"] {
            assert!(!parted(sign, rest), "{sign}{rest}");
        }
    }
}

#[test]
fn a_bar_a_brace_and_an_ellipsis_let_go_of_a_word() {
    for sign in ["|", "}", "\u{2026}"] {
        assert!(parted(sign, "ABB") && parted(sign, "4BB"), "{sign}");
        assert!(parted(sign, "*BB"), "{sign}");
    }
    for sign in [".", ",", ":", ")", "]", "%"] {
        assert!(!parted(sign, "ABB") && !parted(sign, "4BB"), "{sign}");
    }
    // The word that fits stays whole.
    assert_eq!(lines_of(".(BB", 4), ["AAA AA.(BB"]);
}

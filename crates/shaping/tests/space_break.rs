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

//! L-SPACEBREAK, L-DASHBEFORE and L-HYPHENWORD (R-03, `sonda226.py`,
//! `sonda228.py`, `sonda229.py`): a line may close after a space that
//! overflows it, whatever sign follows, and before an en dash; a hyphen
//! opening a word stays with it.

mod support;

use shaping::{Line, ShapeRun, Shaper};
use support::{FaceSpec, face};

/// Body size of every shaped run (the probe face advances 1 pt per
/// character at this size).
const SIZE: f64 = 10.0;

/// A face where every character of `text` advances 1 pt.
fn uniform_face(text: &str) -> fonts::FontFace {
    let mut spec = FaceSpec::new();
    for character in text.chars() {
        spec = spec.with_glyph(character, 100);
    }
    face(&spec)
}

/// One run of `text`, every character 1 pt wide, broken on a thread
/// of `width_pt` points.
fn break_uniform(text: &str, width_pt: f64, squeeze: f64) -> Vec<Line> {
    let runs = vec![ShapeRun {
        text: text.to_string(),
        face: uniform_face(text),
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
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    shaped.break_lines_justify_with(width_pt, width_pt, squeeze)
}

/// The lines of `text` on a thread of `width_pt` characters.
fn lines(text: &str, width_pt: f64) -> Vec<String> {
    let lines = break_uniform(text, width_pt, 0.0);
    lines.into_iter().map(|line| line.text).collect()
}

#[test]
fn a_line_closes_after_an_overflowing_space_before_any_sign() {
    for sign in ["/", "!", "?", ";", ":", ".", ",", ")", "]", "}"] {
        let text = format!("aaaa aaaa {sign} bbbb");
        assert_eq!(
            lines(&text, 9.5),
            ["aaaa aaaa", &format!("{sign} bbbb")],
            "{sign}"
        );
    }
}

#[test]
fn a_line_closes_after_an_overflowing_space_inside_brackets() {
    assert_eq!(lines("aaaa ( bbbb )", 6.5), ["aaaa (", "bbbb )"]);
}

#[test]
fn a_line_closes_before_an_en_dash() {
    assert_eq!(
        lines("aaaa 2010\u{2013}2020", 9.5),
        ["aaaa 2010", "\u{2013}2020"]
    );
    // The dash that fits still rides the line.
    assert_eq!(
        lines("aaaa 2010\u{2013}2020", 10.5),
        ["aaaa 2010\u{2013}", "2020"]
    );
}

#[test]
fn a_hyphen_opening_a_word_stays_with_it() {
    assert_eq!(lines("aaa -bbb ccc", 5.5), ["aaa", "-bbb", "ccc"]);
}

#[test]
fn a_space_that_fits_keeps_its_sign() {
    // The sign alone overflows: the word before it moves with it.
    assert_eq!(lines("aaaa bbbb ; ccc", 10.5), ["aaaa", "bbbb ; ccc"]);
    assert_eq!(lines("aaaa bbbb ( cc )", 12.5), ["aaaa bbbb", "( cc )"]);
}

#[test]
fn a_decimal_mark_after_a_space_may_open_a_line() {
    // `sonda230.py`: the mark of a number is no closing sign.
    for mark in [".", ",", ":", ";"] {
        let number = format!("{mark}55 x");
        assert_eq!(
            lines(&format!("aa bb = {number}"), 9.5),
            ["aa bb =", &number],
            "{mark}"
        );
    }
    assert_eq!(lines("aa bb = ... x", 9.5), ["aa bb", "= ... x"]);
}

#[test]
fn a_squeezed_line_counts_the_space_before_a_sign_as_squeezed() {
    // `sonda267.py`, `sonda268.py`. Seven words take 34 pt, their six
    // spaces give 1.5 pt.
    let text = "aaaa aaaa aaaa aaaa aaaa aaaa aaaa ) bbbb cccc";
    let first = |width_pt: f64| break_uniform(text, width_pt, 0.25)[0].text.len();
    // The line is not squeezed, the space overflows it.
    assert_eq!(first(34.2), 34);
    // Squeezed, the space would fit: the word stays with the sign.
    assert_eq!(first(33.8), 29);
    assert_eq!(first(33.6), 29);
    // It overflows even squeezed.
    assert_eq!(first(33.4), 34);
    assert_eq!(first(32.6), 34);
    assert_eq!(first(32.4), 29);
}

/// L-QUOTESPACE (`sonda680.py`): the space behind a quote closes a line that
/// holds it, an opening mark behind it or not.
#[test]
fn a_space_behind_a_quote_closes_a_line_before_an_opening_mark() {
    for quote in ['"', '\'', '”', '’', '»', '“', '«', '‘'] {
        for mark in ['(', '[', '{', '„'] {
            let text = format!("aa bb{quote} {mark}cccc");
            let lines = break_uniform(&text, 8.0, 0.0);
            let first = lines[0].text.trim_end();
            assert_eq!(first, format!("aa bb{quote}"), "{text}");
        }
    }
    // A closing mark still holds the word before the space.
    let lines = break_uniform("aa bb\" )cccc", 8.0, 0.0);
    assert_eq!(lines[0].text.trim_end(), "aa");
}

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
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The Unicode spaces offer a line break after themselves (law L-USPACE,
//! R-03): LibreOffice probe `TMP\confronto\sonde\sonda74.py`, carrier
//! L2-039. Unlike U+0020 they never hang: the space takes its width.

mod support;

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

/// Body size of every shaped run (the probe face advances 1 pt per
/// character at this size, so `c = 1.85 × 10 = 18.5 pt`).
const SIZE: f64 = 10.0;

/// A face where every character of `text` advances 1 pt.
fn uniform_face(text: &str) -> fonts::FontFace {
    let mut spec = FaceSpec::new();
    for character in text.chars() {
        spec = spec.with_glyph(character, 100);
    }
    face(&spec)
}

/// The lines of `text`, every character 1 pt wide, in `width_pt` points.
fn lines(text: &str, width_pt: f64) -> Vec<String> {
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
    shaped
        .break_lines(width_pt)
        .iter()
        .map(|line| line.text.clone())
        .collect()
}

#[test]
fn a_line_breaks_after_a_unicode_space() {
    for space in "\u{1680}\u{2000}\u{2001}\u{2002}\u{2003}\u{2004}\u{2005}\u{2006}\u{2008}\u{2009}\u{200a}\u{200b}\u{205f}\u{3000}".chars() {
        let text = format!("mmm mmm{space}nnn");
        let first = format!("mmm mmm{space}");
        assert_eq!(lines(&text, 9.0), [first.as_str(), "nnn"], "{space:?}");
    }
}

#[test]
fn a_unicode_space_takes_its_width() {
    assert_eq!(lines("mmm mmm\u{2009}nnn", 7.5), ["mmm", "mmm\u{2009}nnn"]);
}

#[test]
fn the_no_break_spaces_hold_the_words_together() {
    for space in ['\u{2007}', '\u{202f}'] {
        let glued = format!("mmm{space}nnn");
        assert_eq!(
            lines(&format!("mmm {glued}"), 9.0),
            ["mmm", glued.as_str()],
            "{space:?}"
        );
    }
}

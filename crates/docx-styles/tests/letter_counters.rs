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

//! L1 tests of the letter and roman counter rendering (DOCX-NEW
//! campaign, causa 4 LISTE-MARCATORI - law L-LETTERMARK): the four
//! `w:numFmt` values the real documents pair with the marker
//! machinery join `decimal` as COUNTING formats -
//! `lowerLetter`/`upperLetter` render the bijective base-26 letters
//! (a..z, then aa - the ECMA-376 sequence), `lowerRoman`/
//! `upperRoman` render the canonical subtractive roman numerals.
//! Every other raw format (bullet, none, ordinal, decimalZero, ...)
//! does not count: `render_counter` returns `None` and the marker
//! walk keeps its honest reason.
//!
//! Black-box evidence (`TMP\docx-new\passo0-c4-legge*.txt`, the
//! golden master of L2-15/L2-14/L2-23/L2-16): `a.`, `b.`, `c.` and
//! `i.`, `ii.`, `iii)` markers with the lvlText suffix; `A.`/`B.`
//! and `I.`/`II.` for the upper twins; a `startOverride` on a
//! letter level seeds the letter (the L2-23 override b. -> e.).
//! Values past the measured tail (letters beyond the list lengths,
//! roman >= iv) follow the standard algorithms - declared
//! un-measured, zero instances in the corpus (census
//! `passo0-c4-numbering.txt` + `census_c4_maxval.py`: max 9
//! lowerLetter, 5 lowerRoman, 3 upperLetter, 3 upperRoman).
//! A roman value above 3999 has no canonical form: it does not
//! count (the honest reason stays).

use docx_styles::NumberingFormat;

fn fmt(raw: &str) -> NumberingFormat {
    NumberingFormat::Other(raw.to_string())
}

#[test]
fn lower_letter_renders_the_bijective_sequence() {
    assert_eq!(fmt("lowerLetter").render_counter(1), Some("a".to_string()));
    assert_eq!(fmt("lowerLetter").render_counter(2), Some("b".to_string()));
    assert_eq!(fmt("lowerLetter").render_counter(3), Some("c".to_string()));
    assert_eq!(fmt("lowerLetter").render_counter(9), Some("i".to_string()));
    assert_eq!(fmt("lowerLetter").render_counter(26), Some("z".to_string()));
    // Past z the sequence continues bijective (a..z then aa, ab):
    // the ECMA-376 reading, declared un-measured (no corpus list
    // is that deep).
    assert_eq!(
        fmt("lowerLetter").render_counter(27),
        Some("aa".to_string())
    );
    assert_eq!(
        fmt("lowerLetter").render_counter(28),
        Some("ab".to_string())
    );
}

#[test]
fn upper_letter_renders_the_upper_twin() {
    assert_eq!(fmt("upperLetter").render_counter(1), Some("A".to_string()));
    assert_eq!(fmt("upperLetter").render_counter(2), Some("B".to_string()));
    assert_eq!(fmt("upperLetter").render_counter(3), Some("C".to_string()));
    assert_eq!(
        fmt("upperLetter").render_counter(27),
        Some("AA".to_string())
    );
}

#[test]
fn roman_renders_the_canonical_subtractive_form() {
    assert_eq!(fmt("lowerRoman").render_counter(1), Some("i".to_string()));
    assert_eq!(fmt("lowerRoman").render_counter(2), Some("ii".to_string()));
    assert_eq!(fmt("lowerRoman").render_counter(3), Some("iii".to_string()));
    assert_eq!(fmt("lowerRoman").render_counter(4), Some("iv".to_string()));
    assert_eq!(fmt("lowerRoman").render_counter(5), Some("v".to_string()));
    assert_eq!(fmt("lowerRoman").render_counter(9), Some("ix".to_string()));
    assert_eq!(
        fmt("lowerRoman").render_counter(14),
        Some("xiv".to_string())
    );
    assert_eq!(fmt("upperRoman").render_counter(1), Some("I".to_string()));
    assert_eq!(fmt("upperRoman").render_counter(2), Some("II".to_string()));
    assert_eq!(fmt("upperRoman").render_counter(4), Some("IV".to_string()));
    assert_eq!(fmt("upperRoman").render_counter(9), Some("IX".to_string()));
    // No canonical form above 3999: the level does not count.
    assert_eq!(fmt("lowerRoman").render_counter(4000), None);
    assert_eq!(fmt("upperRoman").render_counter(4000), None);
}

#[test]
fn decimal_keeps_rendering_arabic_and_bullet_does_not_count() {
    assert_eq!(
        NumberingFormat::Decimal.render_counter(7),
        Some("7".to_string())
    );
    assert_eq!(NumberingFormat::Bullet.render_counter(7), None);
    // Every other raw value stays non-counting (the honest gate of
    // T16c/T28i keeps its name).
    assert_eq!(fmt("none").render_counter(7), None);
    assert_eq!(fmt("ordinal").render_counter(7), None);
    assert_eq!(fmt("cardinalText").render_counter(7), None);
    assert_eq!(fmt("custom").render_counter(7), None);
}

#[test]
fn is_counter_separates_the_counting_formats_from_the_rest() {
    assert!(NumberingFormat::Decimal.is_counter());
    assert!(fmt("lowerLetter").is_counter());
    assert!(fmt("upperLetter").is_counter());
    assert!(fmt("lowerRoman").is_counter());
    assert!(fmt("upperRoman").is_counter());
    assert!(!NumberingFormat::Bullet.is_counter());
    assert!(!fmt("none").is_counter());
    assert!(!fmt("ordinal").is_counter());
    assert!(!fmt("cardinalText").is_counter());
}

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

//! L1 suite of L-HYPHEN2010 (G3 lotto 27, the handed-over measurement
//! of `TMP\g3\hdranchor-bis\REPORT.md` par. 1.1, probe
//! `probe2010.txt`): the HYPHEN U+2010 INVERTS the ASCII hyphen's
//! division law - LibreOffice breaks BEFORE the character, never
//! after it. Measured on the reference (headless, dedicated profile,
//! the matrix literal/U+2010/U+2011 at five indents):
//!
//! - **The break rides the hyphen DOWN**: the reference renders
//!   'AAAAAAAAAA deep' | '\u{2010}water BBBBBBBBBB' where the ASCII
//!   twin divides 'AAAAAAAAAA deep-' | 'water BBBBBBBBBB' (the h10
//!   rows at indent 6200/6600). The engine today offers no
//!   opportunity inside the token and moves it whole.
//! - **The after-position is REFUSED even when it would fit**: at
//!   indent 6200 the piece 'deep\u{2010}' would end at 498.4, inside
//!   the 523.4 thread, and the reference still refuses it (the razor
//!   the after-break test pins in miniature: a thread that admits
//!   'AAAAAAAAAA deep\u{2010}' must still close at 'deep').
//! - **UAX#14 never offers the before-position** (LB21 `x BA`), so
//!   the scan synthesizes it like the L-HYPHEN-CELL numeric law; the
//!   break is structural with the needed-guard, the L-EN-DASH
//!   mirror - the par. 4.3 threshold corner is unmeasured (declared
//!   lacuna in the report).
//! - **The NON-BREAKING HYPHEN U+2011 never divides** (class GL, the
//!   h11 rows): the token moves whole.
//! - **A U+2010 that opens its token never synthesizes** the
//!   before-break: the preceding space break sits at the same
//!   position and already governs (unmeasured corner, declared
//!   lacuna).
//!
//! Fast lane: no corpus, no bench, no I/O beyond the in-memory font
//! bytes.

mod support;

use shaping::{BreakKind, Line, ShapeRun, Shaper};
use support::{FaceSpec, face};

/// Body size of every shaped run (the probe face advances 1 pt per
/// character at this size, so `c = 1.85 x 10 = 18.5 pt`).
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
fn break_uniform(text: &str, width_pt: f64) -> Vec<Line> {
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
    shaped.break_lines(width_pt)
}

/// Two runs, every character 1 pt wide (the L4-145 portator shape:
/// the U+2010 lives in a run of its own between the text runs),
/// broken on a thread of `width_pt` points.
fn break_uniform_two_runs(first: &str, second: &str, width_pt: f64) -> Vec<Line> {
    let text = format!("{first}{second}");
    let runs = vec![
        ShapeRun {
            text: first.to_string(),
            face: uniform_face(&text),
            size_pt: SIZE,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        },
        ShapeRun {
            text: second.to_string(),
            face: uniform_face(&text),
            size_pt: SIZE,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        },
    ];
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    shaped.break_lines(width_pt)
}

/// The core law, the probe's h10-6200 row in miniature: the token
/// overflows the thread, the piece up to the hyphen fits, and the
/// reference closes the line at 'deep' moving '\u{2010}water' down
/// whole. The engine today moves the whole token (no in-token
/// opportunity).
#[test]
fn u2010_breaks_before_the_hyphen() {
    let text = "AAAAAAAAAA deep\u{2010}water BBBBBBBBBB";
    // 'AAAAAAAAAA deep' = 15 pt, 'AAAAAAAAAA deep\u{2010}water' = 20 pt:
    // the word overflows a 20.5 pt thread, the before-piece fits.
    let lines = break_uniform(text, 20.5);
    assert_eq!(
        lines[0].text, "AAAAAAAAAA deep",
        "the hyphen rides the next line: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
    assert_eq!(
        lines[1].text, "\u{2010}water BBBBBBBBBB",
        "the next line opens with the hyphen: {lines:?}"
    );
}

/// The after-refusal razor (the 498.4 < 523.4 measurement): a thread
/// that would ALSO admit 'AAAAAAAAAA deep\u{2010}' (16 pt < 16.5 pt)
/// must still close at 'deep' - the post-hyphen division is refused
/// even when its piece fits, which is what separates this law from
/// the L-EN-DASH twin.
#[test]
fn u2010_after_break_refused_even_when_it_would_fit() {
    let text = "AAAAAAAAAA deep\u{2010}water BBBBBBBBBB";
    let lines = break_uniform(text, 16.5);
    assert_eq!(
        lines[0].text, "AAAAAAAAAA deep",
        "the after-position never closes the line, fitting or not: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

/// The portator's real shape: the U+2010 opens the second run (the
/// Word source carries it in a `w:r` of its own), so the division
/// crosses the run boundary - the piece arithmetic is run-agnostic.
#[test]
fn u2010_breaks_before_across_a_run_boundary() {
    let lines = break_uniform_two_runs("AAAAAAAAAA deep", "\u{2010}water BBBBBBBBBB", 20.5);
    assert_eq!(
        lines[0].text, "AAAAAAAAAA deep",
        "the cross-run hyphen still divides before itself: {lines:?}"
    );
    assert_eq!(
        lines[1].text, "\u{2010}water BBBBBBBBBB",
        "the next line opens with the hyphen: {lines:?}"
    );
}

/// The needed-guard, both sides of the razor (the L-EN-DASH twin's
/// L2-058 lesson): a word that fits with only its trailing space
/// overflowing stays whole; a thread the word itself cannot fill
/// takes the division.
#[test]
fn u2010_break_needs_the_word_to_overflow() {
    // 'ab\u{2010}cd ' = 6 pt: the word 'ab\u{2010}cd' (5 pt) fits a
    // 5.5 pt thread, only the trailing space overflows - no break is
    // needed.
    let whole = break_uniform("ab\u{2010}cd ", 5.5);
    assert_eq!(
        whole[0].text, "ab\u{2010}cd ",
        "the trailing space alone never splits a fitting token: {whole:?}"
    );
    // On a 4 pt thread the word itself overflows: the division fires.
    let divided = break_uniform("ab\u{2010}cd ", 4.0);
    assert_eq!(
        divided[0].text, "ab",
        "the overflowing word takes the before-break: {divided:?}"
    );
    assert_eq!(divided[0].break_kind, BreakKind::HyphenDivision);
    assert_eq!(
        divided[1].text, "\u{2010}cd ",
        "the hyphen rides the continuation: {divided:?}"
    );
}

/// The whole-move fallback (the probe's h10-7000 row): when the
/// before-piece itself does not fit, the token moves whole on the
/// preceding space break - unchanged behaviour, the pin.
#[test]
fn u2010_whole_token_moves_when_the_piece_does_not_fit() {
    let text = "AAAAAAAAAA deep\u{2010}water BBBBBBBBBB";
    // 'AAAAAAAAAA deep' = 15 pt > 12 pt: the space break governs.
    let lines = break_uniform(text, 12.0);
    assert_eq!(
        lines[0].text, "AAAAAAAAAA",
        "the unfittable before-piece falls back to the space break: {lines:?}"
    );
    assert_eq!(
        lines[1].text, "deep\u{2010}water",
        "the token lands whole: {lines:?}"
    );
}

/// The NON-BREAKING HYPHEN U+2011 never divides (class GL, the h11
/// rows of the matrix): under the same overflow pressure that makes
/// the U+2010 divide before itself, the token lands WHOLE on the
/// next line - no line ever ends 'deep' and none opens with a
/// divided U+2011.
#[test]
fn u2011_never_divides() {
    let text = "AAAAAAAAAA deep\u{2011}water BBBBBBBBBB";
    // The word (21 pt) overflows a 15.5 pt thread: the space break
    // moves it whole, the division never comes.
    let lines = break_uniform(text, 15.5);
    assert_eq!(
        lines[0].text, "AAAAAAAAAA",
        "the space break governs: {lines:?}"
    );
    assert_eq!(
        lines[1].text, "deep\u{2011}water",
        "the non-breaking hyphen keeps its token whole: {lines:?}"
    );
}

/// A U+2010 that opens its token (preceded by a space) never
/// synthesizes the before-break: the space break at the same byte
/// position already governs and the hang law must keep its piece
/// (the duplicate-position conflict the guard avoids). Unmeasured
/// corner on the reference, declared lacuna in the report.
#[test]
fn token_opening_u2010_keeps_the_space_break() {
    let text = "zzz \u{2010}01mmmmmmmmmm";
    // 'zzz' = 3 pt fits, '\u{2010}01mmmmmmmmmm' overflows a 5 pt
    // thread: the space break moves the token whole.
    let lines = break_uniform(text, 5.0);
    assert_eq!(
        lines[0].text, "zzz",
        "the space break governs the token-opening hyphen: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::Space);
}

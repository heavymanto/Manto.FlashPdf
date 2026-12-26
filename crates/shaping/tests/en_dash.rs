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

//! L1 suite of L-EN-DASH (G3 lotto 26, verbale
//! `TMP\g3\endash-impl\probe1..3`): the EN DASH U+2013 does NOT follow
//! the ASCII hyphen laws of L-HYPHEN-CELL - it has its own, simpler
//! one. Measured on the reference (headless, dedicated profile):
//!
//! - **The opportunity is unconditional**: the break AFTER the en dash
//!   is offered in EVERY context - numeric ('51297–51299', the L4-126
//!   portator), letter-letter ('ab–cd'), separator-preceded ('ab;–01'),
//!   non-ASCII-letter-preceded ('aà–01') and token-opening
//!   ('zzz –01' divides as 'zzz –' | '01…'). The numeric context that
//!   L-HYPHEN-CELL law A requires for the ASCII hyphen is NOT needed:
//!   UAX#14 offers the position itself (the EN DASH is class BA, not
//!   HY, so the LB25 `HY × NU` glue never covers it - verified on the
//!   classifier: every probe token yields the post-dash position).
//! - **The break is structural**: never subject to the R-03 par. 4.3
//!   threshold, in any context - the reference divides 'a1.1–0.m…'
//!   and 'ab–cd.m…' at slack 30.0 and 38.3 against `run + c = 20.5`,
//!   and still divides 'a–mmm…' at slack ~473 (probe3b: no threshold
//!   survives that).
//! - **The needed-guard stands** (the L2-058 lesson of the twin law):
//!   a word that fits with only its trailing space overflowing stays
//!   whole ('20–29 ' and 'ab–cd ' knife-edge probes keep the token;
//!   the reference hangs the space).
//! - **Never a break BEFORE the dash**: the EN DASH is BA, not B2 -
//!   'mmmmmm–nnn' rides the dash down with 'nnn'. The EM DASH U+2014
//!   (B2, breaks both sides) is a declared lacuna measured apart.
//!
//! Fast lane: no corpus, no bench, no I/O beyond the in-memory font
//! bytes.

mod support;

use shaping::{BreakKind, Line, ShapeRun, Shaper};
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

/// The core discriminator against the twin law: a letter-letter en
/// dash divides UNGATED where the ASCII hyphen refuses - the probe
/// `m2bgate` measured the reference dividing 'ab–cd.m…' at slack 38.3
/// against `run('cd') + c = 20.5`. The engine today drops the
/// classifier's post-dash position (the opportunity match only knows
/// the ASCII hyphen) and emergency-cuts through the token.
#[test]
fn letter_letter_en_dash_divides_beyond_the_hyphen_threshold() {
    let text = format!("ab\u{2013}cd.{}", "m".repeat(30));
    // Piece 'ab–' = 3 pt on a 24.5 pt thread: slack 21.5 > run('cd')
    // + c = 2 + 18.5 = 20.5, so the par. 4.3 threshold would refuse -
    // the structural break must not read it.
    let lines = break_uniform(&text, 24.5);
    assert_eq!(
        lines[0].text, "ab\u{2013}",
        "the letter-letter en dash divides ungated: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

/// The anti-glue discriminator: 'aaa–01…' DIVIDES where the ASCII
/// twin 'aaa-01…' stays glued (L-HYPHEN-CELL law A pins the hyphen's
/// emergency cut on this very shape). The reference row is the m1ctx
/// matrix ('aaa–' | '01mmm…').
#[test]
fn letter_preceded_digit_followed_en_dash_divides() {
    let text = format!("aaa\u{2013}01{}", "m".repeat(10));
    let lines = break_uniform(&text, 5.5);
    assert_eq!(
        lines[0].text, "aaa\u{2013}",
        "no numeric context is needed for the en dash: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

/// The L4-126 portator shape: a numeric range divides mid-token after
/// the en dash ('NCSU 51297–51299' → the golden line ends '51297–',
/// the m5body probe). The engine today emergency-cuts '51297–5'.
#[test]
fn numeric_range_en_dash_divides_mid_token() {
    let text = format!("51297\u{2013}51299{}", "m".repeat(20));
    let lines = break_uniform(&text, 8.0);
    assert_eq!(
        lines[0].text, "51297\u{2013}",
        "the range dash rides the line: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

/// The needed-guard, both sides of the razor (the L2-058 blast-radius
/// lesson of the twin law, re-measured on the en dash: the knife-edge
/// probes '20–29 ' and 'ab–cd ' keep the fitting word whole in the
/// reference): a paragraph whose ONLY overflow is the trailing space
/// keeps its token whole, a thread the word itself cannot fill takes
/// the division.
#[test]
fn en_dash_break_needs_the_word_to_overflow() {
    // 'ab–cd ' = 6 pt: the word 'ab–cd' (5 pt) fits a 5.5 pt thread,
    // only the trailing space overflows - no break is needed.
    let whole = break_uniform("ab\u{2013}cd ", 5.5);
    assert_eq!(
        whole[0].text, "ab\u{2013}cd ",
        "the trailing space alone never splits a fitting token: {whole:?}"
    );
    assert_eq!(whole[0].break_kind, BreakKind::ParagraphEnd);
    // On a 4 pt thread the word itself overflows: the division fires.
    let divided = break_uniform("ab\u{2013}cd ", 4.0);
    assert_eq!(
        divided[0].text, "ab\u{2013}",
        "the overflowing word takes the structural break: {divided:?}"
    );
    assert_eq!(divided[0].break_kind, BreakKind::HyphenDivision);
}

/// The dash that OPENS the continuation line still offers its break
/// (probe m3d: the reference renders 'ab' | '–' | 'cd', the emergency
/// fill of the twin engine '–c'): on the line starting at the dash,
/// the post-dash division is the rightmost fitting opportunity.
#[test]
fn en_dash_opens_the_continuation_line() {
    let text = format!("ab\u{2013}cd {}", "m".repeat(10));
    let lines = break_uniform(&text, 2.0);
    assert_eq!(lines[0].text, "ab", "the fill: {lines:?}");
    assert_eq!(
        lines[1].text, "\u{2013}",
        "the line-opening dash divides after itself: {lines:?}"
    );
    assert_eq!(lines[1].break_kind, BreakKind::HyphenDivision);
    assert_eq!(lines[2].text, "cd");
}

/// The token-opening dash beats the space break to its left (probe
/// m1ctx row 5: the reference renders 'zzz –' | '01mmm…' - the
/// post-dash position is the rightmost fitting opportunity, left of
/// nothing). The engine today only offers the space break.
#[test]
fn token_opening_en_dash_beats_the_space_break() {
    let text = format!("zzz \u{2013}01{}", "m".repeat(10));
    let lines = break_uniform(&text, 6.5);
    assert_eq!(
        lines[0].text, "zzz \u{2013}",
        "the token-opening dash divides with the dash riding: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

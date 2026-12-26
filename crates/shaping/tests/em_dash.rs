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

//! L1 suite of L-EM-DASH (G3 lotto 28, the declared lacuna of the
//! L-EN-DASH twin `TMP\g3\endash-impl\verbale.md` m4, measured here in
//! `TMP\g3\emdash-impl\probe1/probe2`): the EM DASH U+2014 is UAX#14
//! class B2 - it breaks on BOTH sides, where the EN DASH twin only
//! breaks after. Measured on the reference (headless, dedicated
//! profile):
//!
//! - **The after-break is the twin's law**: offered in EVERY context
//!   (numeric, letter-preceded, letter-letter, token-opening - the
//!   probe m1ctx matrix), structural with no R-03 par. 4.3 threshold
//!   (probe m6huge divides 'a—mmm…' at ~466 pt of slack), rightmost
//!   (it beats the before-break and the space break when its piece
//!   fits: 'zzz —' rides the line, probe m1ctx row 4).
//! - **The before-break is the new half**: when the after-piece
//!   ('aaaa—') does not fit but the before-piece ('aaaa') does, the
//!   line closes BEFORE the dash and the dash rides the next line
//!   (probe m4before row 2: 'aaaa' | '—' | 'bbbb' | 'bb'). A
//!   token-ENDING dash breaks before itself the same way (probe
//!   m11endspace: 'mmmm' | '— nnn').
//! - **The dash that opens the continuation line divides after
//!   itself**: it lands ALONE on its line (probe m4before row 1:
//!   'mmm' | 'mmm' | '—' | 'nnn', the B2 signature the twin measured
//!   in m4 and left as this law's seed).
//! - **The needed-guard stands on BOTH sides** (the L2-058 lesson of
//!   the twin, re-measured: the knife-edge probes '20—29 ', 'ab—cd '
//!   and 'aaaa—bb ' keep the fitting word whole in the reference,
//!   probes m7guard/m7letter/m8bguard).
//! - **A dash that opens its token after a space never breaks
//!   before itself**: the space break at the same byte position
//!   already governs (probe m1ctx row 4 renders 'zzz —' - the same
//!   razor the L-HYPHEN2010 suite pins for its token-opening case).
//!
//! The ToUnicode channel needs no law: the reference maps U+2014
//! verbatim in the CMap (`<04> <2014>`, probe `tounicode.py`) with
//! zero ActualText spans, and this engine already maps it the same
//! way - unlike the L-HYPHEN2010 gid collision, there is nothing to
//! fix outside the shaper.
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

/// The core after-break discriminator, the probe m2gate row in
/// miniature: a letter-letter em dash divides UNGATED where the ASCII
/// hyphen refuses - the reference divides 'ab—cd.m…' at slack 38.3
/// against `run('cd') + c = 20.5`. The engine today drops the
/// classifier's post-dash position (the opportunity match only knows
/// the ASCII hyphen and the EN DASH) and emergency-cuts through the
/// token.
#[test]
fn letter_letter_em_dash_divides_beyond_the_hyphen_threshold() {
    let text = format!("ab\u{2014}cd.{}", "m".repeat(30));
    // Piece 'ab—' = 3 pt on a 24.5 pt thread: slack 21.5 > run('cd')
    // + c = 2 + 18.5 = 20.5, so the par. 4.3 threshold would refuse -
    // the structural break must not read it.
    let lines = break_uniform(&text, 24.5);
    assert_eq!(
        lines[0].text, "ab\u{2014}",
        "the letter-letter em dash divides ungated: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

/// The anti-glue discriminator (probe m1ctx rows 2/5/6): the em dash
/// divides after itself in every context - 'aaa—01…' (letter before,
/// digit after), 'ab—cdef…' (letter-letter) and '51297—51299…' (the
/// numeric range shape) all take the post-dash division where the
/// ASCII twin glues or gates. The portator row: '51297—51299'.
#[test]
fn numeric_range_em_dash_divides_mid_token() {
    let text = format!("51297\u{2014}51299{}", "m".repeat(20));
    let lines = break_uniform(&text, 8.0);
    assert_eq!(
        lines[0].text, "51297\u{2014}",
        "the range dash rides the line: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

/// The before-break, the half the EN DASH twin refuses (probe
/// m4before row 2: the reference renders 'aaaa' | '—' | 'bbbb' |
/// 'bb'): when the after-piece 'aaaa—' does not fit but the
/// before-piece 'aaaa' does, the line closes BEFORE the dash. The
/// dash then opens the continuation line and divides after itself -
/// it lands ALONE on its line (the B2 signature).
#[test]
fn em_dash_breaks_before_when_the_after_piece_does_not_fit() {
    let text = "aaaa\u{2014}bbbbbb";
    // 'aaaa' = 4 pt fits a 4.5 pt thread, 'aaaa—' = 5 pt does not:
    // the before-break governs.
    let lines = break_uniform(text, 4.5);
    assert_eq!(
        lines[0].text, "aaaa",
        "the line closes before the dash: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
    assert_eq!(
        lines[1].text, "\u{2014}",
        "the dash that opens the continuation line divides after itself: {lines:?}"
    );
    assert_eq!(lines[1].break_kind, BreakKind::HyphenDivision);
}

/// The needed-guard on the after side (probe m7guard/m7letter: the
/// knife-edge '20—29 ' and 'ab—cd ' keep the fitting word whole in
/// the reference, only the trailing space hangs): a paragraph whose
/// ONLY overflow is the trailing space keeps its token whole, a
/// thread the word itself cannot fill takes the division.
#[test]
fn em_dash_after_break_needs_the_word_to_overflow() {
    // 'ab—cd ' = 6 pt: the word 'ab—cd' (5 pt) fits a 5.5 pt thread,
    // only the trailing space overflows - the space hangs (R-03
    // amendment) and the whole word closes the paragraph.
    let whole = break_uniform("ab\u{2014}cd ", 5.5);
    assert_eq!(
        whole[0].text, "ab\u{2014}cd ",
        "the trailing space alone never splits a fitting token: {whole:?}"
    );
    assert_eq!(whole[0].break_kind, BreakKind::ParagraphEnd);
    // On a 4 pt thread the word itself overflows: the rightmost
    // fitting division is the after-break ('ab—' = 3 pt).
    let divided = break_uniform("ab\u{2014}cd ", 4.0);
    assert_eq!(
        divided[0].text, "ab\u{2014}",
        "the overflowing word takes the after-break: {divided:?}"
    );
    assert_eq!(divided[0].break_kind, BreakKind::HyphenDivision);
}

/// The needed-guard on the BEFORE side (probe m8bguard: 'aaaa—bb '
/// stays whole at usable 44.25 where the word 43.36 fits and only
/// the space overflows): the guard reads the whole word, both halves
/// of the B2 pair refuse together.
#[test]
fn em_dash_before_break_needs_the_word_to_overflow() {
    // 'aaaa—bb ' = 8 pt: the word 'aaaa—bb' (7 pt) fits a 7.5 pt
    // thread, only the trailing space overflows - the space hangs
    // (R-03 amendment) and the whole word closes the paragraph.
    let whole = break_uniform("aaaa\u{2014}bb ", 7.5);
    assert_eq!(
        whole[0].text, "aaaa\u{2014}bb ",
        "the trailing space alone never splits a fitting token: {whole:?}"
    );
    assert_eq!(whole[0].break_kind, BreakKind::ParagraphEnd);
    // On a 4.5 pt thread the after-piece 'aaaa—' (5 pt) does not fit
    // but the before-piece 'aaaa' (4 pt) does: the before-break fires.
    let divided = break_uniform("aaaa\u{2014}bb ", 4.5);
    assert_eq!(
        divided[0].text, "aaaa",
        "the overflowing word takes the before-break: {divided:?}"
    );
    assert_eq!(divided[0].break_kind, BreakKind::HyphenDivision);
}

/// The B2 signature in miniature (probe m4before row 1: the
/// reference renders 'mmm' | 'mmm' | '—' | 'nnn'): a thread too
/// narrow for the after-piece fills on the before-break and the dash
/// lands ALONE on the line it opens, dividing after itself. The
/// EN DASH twin's m3d probe renders 'ab' | '–' | 'cd' with the fill
/// line cut by emergency; the em dash TAKES the before-break.
#[test]
fn em_dash_opens_the_continuation_line_alone() {
    let text = format!("ab\u{2014}cd {}", "m".repeat(10));
    // 'ab' = 2 pt fills a 2 pt thread exactly; 'ab—' = 3 pt does not
    // fit: the before-break closes the line, the dash rides down.
    let lines = break_uniform(&text, 2.0);
    assert_eq!(lines[0].text, "ab", "the fill: {lines:?}");
    assert_eq!(
        lines[0].break_kind,
        BreakKind::HyphenDivision,
        "the em dash fill line closes on the before-break: {lines:?}"
    );
    assert_eq!(
        lines[1].text, "\u{2014}",
        "the line-opening dash divides after itself: {lines:?}"
    );
    assert_eq!(lines[1].break_kind, BreakKind::HyphenDivision);
    assert_eq!(lines[2].text, "cd");
}

/// The token-opening dash rides the line (probe m1ctx row 4: the
/// reference renders 'zzz —' | '01mmm…'): the post-dash position is
/// the rightmost fitting opportunity and the space break to its left
/// never governs - and the before-position at the same byte as the
/// space break must not duplicate it (the L-HYPHEN2010
/// token-opening razor).
#[test]
fn token_opening_em_dash_beats_the_space_break() {
    let text = format!("zzz \u{2014}01{}", "m".repeat(10));
    // 'zzz —' = 5 pt fits a 6.5 pt thread; 'zzz —0' = 6 pt would
    // fit too but no opportunity sits there - the after-break is the
    // rightmost fitting opportunity.
    let lines = break_uniform(&text, 6.5);
    assert_eq!(
        lines[0].text, "zzz \u{2014}",
        "the token-opening dash divides with the dash riding: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

/// The token-ENDING dash breaks before itself (probe m11endspace:
/// the reference renders 'mmmm' | '— nnn' in a cell where 'mmmm—'
/// does not fit): the before-break fires when the after-piece and
/// the following space break both overflow, and the dash rides the
/// next line with its tail.
#[test]
fn token_ending_em_dash_breaks_before() {
    // 'mmmm— nnn' = 9 pt: on a 4.5 pt thread the before-piece 'mmmm'
    // (4 pt) fits, the after-piece 'mmmm—' (5 pt) and the space
    // piece 'mmmm— ' (6 pt) do not.
    let lines = break_uniform("mmmm\u{2014} nnn", 4.5);
    assert_eq!(
        lines[0].text, "mmmm",
        "the token-ending dash rides the next line: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
    // The continuation line '— nnn' fits whole (5 pt) on 4.5? No:
    // it breaks on its space - the dash leads the line.
    assert_eq!(lines[1].text, "\u{2014}", "the dash leads: {lines:?}");
}

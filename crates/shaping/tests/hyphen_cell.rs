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

//! L1 suite of L-HYPHEN-CELL (G3 lotto 20, verbale
//! `TMP\g3\diag-c10\verbale.md` legge 3 + the implementation probes
//! `TMP\g3\hyphcell-impl\probe1..7`): the hyphen of a NUMERIC token -
//! a date, a version, an identifier - breaks like the reference does,
//! in both forms the diagnosis isolated:
//!
//! - **Law A (the opportunity)**: a hyphen followed by an ASCII digit
//!   is glued by UAX#14 LB25 (`HY × NU`) and by this engine today, but
//!   the reference offers the division when the hyphen is preceded by
//!   a contiguous NUMERIC CONTEXT - a maximal run of digits and the
//!   measured numeric separators (`.` `/` `,` `;` `)`) that contains
//!   at least one digit ('a1.1-01…' divides, '17/23-xi…' divides,
//!   '23;-01' '23/-01' '1,-01' '1)-01' divide; 'aaa-01', 'ab;-01',
//!   'a1b-01', '23(-01' and a token-opening hyphen stay glued - the
//!   separators alone do not carry the context, a letter breaks it,
//!   '(' is not a separator).
//! - **Law B (the gate)**: a hyphen preceded by the same numeric
//!   context is a STRUCTURAL break - never subject to the R-03 par.
//!   4.3 threshold, whatever follows it (the L4-126 portator
//!   '17/23-XI-1998;' divides at slack 28.3 where `run('XI') + c` is
//!   21.5; the gate1/gate2 probes divide at slack 32.2/34.3).
//!
//! Every other hyphen keeps the par. 4.3 law verbatim (the T10 razor,
//! re-confirmed on the current reference by the P6R replica: the
//! letter-preceded hyphen flips at `run + 1.85 em` exactly). The
//! '.'-crossing chunk reading of the gate (probe gate3) stays a
//! declared lacuna: implementing it would over-divide body URLs.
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

/// One run of `text` in the probe face, default body size.
fn run(text: &str) -> ShapeRun {
    ShapeRun {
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
    }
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

/// Law A, the gate1 form: 'a1.1-0.mmm…' - the hyphen '1-0' follows the
/// numeric context '1.1' and precedes a digit, so the reference
/// offers the division and takes it UNGATED (the measured portator
/// geometry: slack 32.2 against `run('0') + c = 24.1`). The engine
/// today glues `HY × NU` and emergency-cuts through the token.
#[test]
fn digit_hyphen_after_numeric_context_divides_ungated() {
    let text = format!("a1.1-0.{}", "m".repeat(20));
    // Piece 'a1.1-' = 5 pt on a 26 pt thread: slack 21 > run('0') + c
    // = 1 + 18.5 = 19.5, so the par. 4.3 threshold would refuse - the
    // structural break must not read it.
    let lines = break_uniform(&text, 26.0);
    assert_eq!(
        lines[0].text, "a1.1-",
        "the numeric hyphen divides with the hyphen riding the line"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
    assert_eq!(lines.len(), 2, "the remainder fits one line: {lines:?}");
    assert_eq!(lines[1].text, format!("0.{}", "m".repeat(20)));
}

/// Law B, the L4-126 form: '17/23-xy.zzz…' - the hyphen '3-x' is an
/// ordinary (letter-followed) division that UAX#14 already offers, but
/// the reference takes it without the threshold because the hyphen
/// follows the numeric context '23'. The engine today refuses at
/// slack 22 > `run('xy') + c` = 20.5 and emergency-cuts.
#[test]
fn letter_hyphen_after_numeric_context_is_ungated() {
    let text = format!("17/23-xy.{}", "z".repeat(30));
    let lines = break_uniform(&text, 28.0);
    assert_eq!(
        lines[0].text, "17/23-",
        "the date hyphen divides ungated: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

/// The glue side, pinned: without a numeric context before the hyphen
/// the `HY × NU` glue stands ('aaa-01…' - the measured matrix row both
/// engines keep whole) and the token emergency-cuts.
#[test]
fn glue_without_numeric_context_stands() {
    let text = format!("aaa-01{}", "m".repeat(10));
    let lines = break_uniform(&text, 5.5);
    assert_eq!(
        lines[0].text, "aaa-0",
        "no numeric context, no division: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
}

/// The predicate matrix, hermetic: the separators that carry the
/// numeric context across (';' '/' ',' ')' after a digit) and the ones
/// that do not (a bare separator without a digit, a letter breaking
/// the run, '(' which is not a numeric separator). Every positive row
/// is a division with the hyphen riding the line (the thread leaves
/// room for one character beyond the piece), every negative row is
/// the emergency char-fill one character past the hyphen.
#[test]
fn numeric_context_separator_matrix() {
    let tail = "m".repeat(8);
    // (token prefix, thread, expected first line, expected kind): the
    // thread is always piece + 1 pt so the two outcomes differ in the
    // last character and in the close kind.
    let cases: &[(&str, f64, &str, BreakKind)] = &[
        // '1;-01…': the run '1;' contains the digit - divides.
        ("1;-01", 4.0, "1;-", BreakKind::HyphenDivision),
        // '23/-01…': the solidus continues the numeric run.
        ("23/-01", 6.0, "23/-", BreakKind::HyphenDivision),
        // '1,-01…' and '1)-01…': comma and close-parenthesis too.
        ("1,-01", 4.0, "1,-", BreakKind::HyphenDivision),
        ("1)-01", 4.0, "1)-", BreakKind::HyphenDivision),
        // '1.-01…': the separator may stack after the digit.
        ("1.-01", 4.0, "1.-", BreakKind::HyphenDivision),
        // 'ab;-01…': the separator run holds no digit - glued.
        ("ab;-01", 5.0, "ab;-0", BreakKind::EmergencyCut),
        // 'a1b-01…': the letter breaks the context - glued.
        ("a1b-01", 5.0, "a1b-0", BreakKind::EmergencyCut),
        // '1(-01…': the open parenthesis is not a separator - glued.
        ("1(-01", 5.0, "1(-01", BreakKind::EmergencyCut),
    ];
    for (prefix, thread, expected, kind) in cases {
        let text = format!("{prefix}{tail}");
        let lines = break_uniform(&text, *thread);
        assert_eq!(
            &lines[0].text, expected,
            "token {prefix:?} on a {thread} pt thread: {lines:?}"
        );
        assert_eq!(
            lines[0].break_kind, *kind,
            "token {prefix:?} closes as measured: {lines:?}"
        );
    }
}

/// The L-NOBREAKHYPHEN guard keeps precedence: a numeric-context
/// hyphen carried by the element's flagged run never divides.
#[test]
fn no_break_hyphen_wins_over_the_numeric_context() {
    let tail = "m".repeat(8);
    let parts = ["a1.1", "-", &format!("01{tail}")];
    let runs: Vec<ShapeRun> = parts
        .iter()
        .map(|part| ShapeRun {
            text: (*part).to_string(),
            face: uniform_face(part),
            size_pt: SIZE,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        })
        .collect();
    let shaped = Shaper::new()
        .shape_no_break(&runs, &[], &[false, true, false])
        .expect("shaping must succeed");
    let lines = shaped.break_lines(6.0);
    assert_eq!(
        lines[0].text, "a1.1-0",
        "the flagged hyphen stays glue: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
}

/// The needed-guard, both sides of the razor (the L2-058 blast-radius
/// regression, isolated): a paragraph whose ONLY overflow is the
/// trailing space keeps its token whole - the emergency fill is the
/// reference's rendering - while a thread the word itself cannot fill
/// takes the structural division.
#[test]
fn numeric_break_needs_the_word_to_overflow() {
    // '20-29 ' = 6 pt: the word '20-29' (5 pt) fits a 5.5 pt thread,
    // only the trailing space overflows - no break is needed.
    let whole = break_uniform("20-29 ", 5.5);
    assert_eq!(
        whole[0].text, "20-29 ",
        "the trailing space alone never splits a fitting token: {whole:?}"
    );
    assert_eq!(whole[0].break_kind, BreakKind::ParagraphEnd);
    // On a 4 pt thread the word itself overflows: the division fires.
    let divided = break_uniform("20-29 ", 4.0);
    assert_eq!(
        divided[0].text, "20-",
        "the overflowing word takes the structural break: {divided:?}"
    );
    assert_eq!(divided[0].break_kind, BreakKind::HyphenDivision);
}

/// R-03 trailing-space law (general form of L-TRAILSPACE-C, the L2-058
/// header cell '20-29 '): a remainder of spaces alone never opens a
/// line of its own - the trailing space hangs on the token's line. This
/// cell pin is now a particular case of the general law, which holds in
/// the body too (see `body_trailing_space_hangs_on_the_token_line`).
#[test]
fn cell_trailing_space_never_opens_its_own_line() {
    let runs = vec![run("20-29 ")];
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    let cell = shaped.break_lines_in_cell_tail_glue_with(5.5, 5.5, 0.0, shaping::TailGlue::Off);
    assert_eq!(cell.len(), 1, "the space hangs on the token line: {cell:?}");
    assert_eq!(cell[0].text, "20-29 ");
}

/// The body side of the general trailing-space law: the overflowing
/// trailing space hangs on the token's line (verbatim LO behaviour,
/// Taxa golden), replacing the former pin that broke the space off.
#[test]
fn body_trailing_space_hangs_on_the_token_line() {
    let runs = vec![run("20-29 ")];
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    let body = shaped.break_lines(5.5);
    assert_eq!(body.len(), 1, "the space hangs on the token line: {body:?}");
    assert_eq!(body[0].text, "20-29 ");
}

/// The R-03 par. 4.3 razor for every OTHER hyphen, pinned verbatim on
/// both sides (the T10 law re-confirmed by the P6R replica): a
/// letter-preceded hyphen divides at slack <= run + c and refuses one
/// point beyond.
#[test]
fn letter_preceded_hyphen_keeps_the_threshold() {
    let text = format!("aa-qq.{}", "z".repeat(30));
    // run('qq') = 2, c = 18.5 -> threshold 20.5; piece 'aa-' = 3.
    let used = break_uniform(&text, 23.0);
    assert_eq!(used[0].text, "aa-", "slack 20 <= 20.5 divides: {used:?}");
    assert_eq!(used[0].break_kind, BreakKind::HyphenDivision);
    let refused = break_uniform(&text, 24.5);
    assert_eq!(
        refused[0].break_kind,
        BreakKind::EmergencyCut,
        "slack 21.5 > 20.5 refuses: {refused:?}"
    );
    assert_eq!(
        refused[0].text.len(),
        24,
        "the emergency cut fills the filo"
    );
}

/// The mid-line form (the lawA4 probe): a numeric token after other
/// words divides on the line it overflows - the structural break
/// reads no PREFIX character gate (the word-piece '17/23-' counts 6
/// characters, far below the 66 of the punct regime).
#[test]
fn mid_line_numeric_token_divides_in_place() {
    let text = format!("mm 17/23-01{}", "z".repeat(30));
    let lines = break_uniform(&text, 10.0);
    assert_eq!(
        lines[0].text, "mm 17/23-",
        "the numeric hyphen beats the space break: {lines:?}"
    );
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

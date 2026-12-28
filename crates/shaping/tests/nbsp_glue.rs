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

//! L1 tests of the NBSP glue law (L-NBSPGLUE, G3 batch 12; ratifica
//! differita).
//!
//! Law (measured black-box on the golden master, verbale
//! `TMP\g3\nbspglue\verbale.md`, probes `probe0`-`probe7`): the
//! machine exists ONLY at paragraph end - mid-paragraph a mixed
//! NBSP+space run is ordinary flow and already convergent (the
//! probe5c sweep: the closing piece after "fox.\u{a0} " includes the
//! NBSP and excludes the space, exactly the SPACERUN-HANG retreat,
//! whose `is_space_glyph` predicate is all-U+0020 - the NBSP never
//! hangs). At paragraph end, when the trailing whitespace suffix
//! ENDS with a space run AND contains at least one NBSP run:
//!
//! - the final space run renders on a GHOST LINE of its own after
//!   the last text line, at the pen, with the metrics of its run
//!   (R-02) - a real line the reference emits glyph by glyph with
//!   null ink (the pypdf dump, probe2);
//! - when the NBSP run before it is the FIRST run of the tail
//!   (glued to the last word): the chunk from the last break
//!   opportunity goes to a new line - a STRUCTURAL, unconditional
//!   break (E3: it fires with ~350 pt of room left), no-op when the
//!   chunk already sits at a line start (the L4-103 portator);
//! - otherwise the NBSP run rides a ghost line of its own too (two
//!   ghosts, no break) and everything before it stays inline;
//! - the line before the first ghost behaves as the paragraph's
//!   last line (ragged, no compression budget - the mw-just probe);
//!   the ghost lines close the paragraph.
//!
//! Portators: L4-096 (+30.3 = 1 real line + 1 ghost), L4-100
//! (+13.5, the break), L4-103 (-12.1, the ghost alone), L4-121 (the
//! table cells), L4-108, L5-192/193, L6-236, L4-146 (ghost2 shape).
//! Census (`census.txt`): certified-128 ZERO NBSP - the byte gate is
//! immune by construction; G3-244 exposure 9 documents / 11
//! paragraphs. The pure-space tail stays benign here (the trailing
//! face of SPACERUN-HANG is a deferred separate family); a tail
//! CLOSING with NBSP is benign (all inline).

mod support;

use shaping::{BreakKind, ShapeRun, Shaper, TailGlue};
use support::{FaceSpec, face};

const SIZE_PT: f64 = 10.0;

/// The plain fixture face (the `spacerun_hang` convention) plus the
/// NBSP at the space's advance: letters at 500 units (5 pt), space
/// and NBSP at 250 (2.5 pt), upem 1000.
fn plain_face() -> FaceSpec {
    FaceSpec::new()
        .with_glyph('a', 500)
        .with_glyph('b', 500)
        .with_glyph('c', 500)
        .with_glyph('e', 500)
        .with_glyph('f', 500)
        .with_glyph('h', 500)
        .with_glyph('i', 500)
        .with_glyph('k', 500)
        .with_glyph('n', 500)
        .with_glyph('o', 500)
        .with_glyph('q', 500)
        .with_glyph('r', 500)
        .with_glyph('u', 500)
        .with_glyph('w', 500)
        .with_glyph('x', 500)
        .with_glyph('T', 500)
        .with_glyph('.', 500)
        .with_glyph(' ', 250)
        .with_glyph('\u{a0}', 250)
}

fn shape_one(text: &str) -> shaping::ShapedText {
    Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
            face: face(&plain_face()),
            size_pt: SIZE_PT,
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
}

fn texts(lines: &[shaping::Line]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

/// The break shape (L4-096): the NBSP run glued to the last word
/// plus a trailing space. The structural break fires at the last
/// opportunity before the word even in a wide frame (E3 measured it
/// with ~350 pt of room), and the trailing space run renders on its
/// own ghost line.
#[test]
fn trailing_nbsp_space_breaks_before_last_word() {
    let shaped = shape_one("aa bb.\u{a0} ");
    let lines = shaped.break_lines(100.0);
    assert_eq!(
        texts(&lines),
        vec!["aa", "bb.\u{a0}", " "],
        "structural break before the last word + one ghost line"
    );
    // The pre-break line is an ordinary mid line (stretchable); the
    // forced line and the ghost close the paragraph (ragged, the
    // mw-just probe's last-line behaviour).
    assert_eq!(lines[0].break_kind, BreakKind::Space);
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);
    assert_eq!(lines[2].break_kind, BreakKind::ParagraphEnd);
    assert!((lines[0].width_pt - 10.0).abs() < 1e-9);
    assert!(
        (lines[1].width_pt - 17.5).abs() < 1e-9,
        "the glued NBSP counts in the forced line's width, got {}",
        lines[1].width_pt
    );
    assert!(
        (lines[2].width_pt - 2.5).abs() < 1e-9,
        "the ghost carries the space run's advance, got {}",
        lines[2].width_pt
    );
}

/// The two-ghost shape (`_N_`, the L4-146 portator): the NBSP run is
/// preceded by another run, so nothing breaks - the leading space
/// run stays INLINE on the text line (the probe3 dump: the space
/// renders right after the word) and both the NBSP run and the
/// trailing space run render on a ghost line each.
#[test]
fn trailing_space_nbsp_space_makes_two_ghost_lines() {
    let shaped = shape_one("aa bb. \u{a0} ");
    let lines = shaped.break_lines(100.0);
    assert_eq!(
        texts(&lines),
        vec!["aa bb. ", "\u{a0}", " "],
        "no break, the NBSP and the space ride one ghost line each"
    );
    assert_eq!(lines[0].break_kind, BreakKind::ParagraphEnd);
    assert!(
        (lines[0].width_pt - 30.0).abs() < 1e-9,
        "the inline space run counts in the text line, got {}",
        lines[0].width_pt
    );
    assert!((lines[1].width_pt - 2.5).abs() < 1e-9);
    assert!((lines[2].width_pt - 2.5).abs() < 1e-9);
}

/// The mono-word break shape (`N_`, probe1 c3): no opportunity
/// exists before the word, so the structural break is a no-op - the
/// word with its glued NBSP keeps one line and only the ghost
/// follows.
#[test]
fn single_word_nbsp_space_ghosts_without_break() {
    let shaped = shape_one("bb.\u{a0} ");
    let lines = shaped.break_lines(100.0);
    assert_eq!(
        texts(&lines),
        vec!["bb.\u{a0}", " "],
        "no opportunity, no break - only the ghost line"
    );
    assert_eq!(lines[0].break_kind, BreakKind::ParagraphEnd);
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);
}

/// Pin (the benign close): a tail CLOSING with NBSP is all inline -
/// the NBSP never hangs and never ghosts (R-03 par. 4.6 D6).
#[test]
fn trailing_nbsp_only_stays_inline() {
    let shaped = shape_one("aa bb.\u{a0}");
    let lines = shaped.break_lines(100.0);
    assert_eq!(texts(&lines), vec!["aa bb.\u{a0}"]);
    assert_eq!(lines[0].break_kind, BreakKind::ParagraphEnd);
}

/// Pin (the deferred family): a pure-space tail stays benign - the
/// trailing face of SPACERUN-HANG is deferred and must not fire
/// here.
#[test]
fn trailing_pure_spaces_stay_benign() {
    let shaped = shape_one("aa bb. ");
    let lines = shaped.break_lines(100.0);
    assert_eq!(texts(&lines), vec!["aa bb. "]);
    assert_eq!(lines[0].break_kind, BreakKind::ParagraphEnd);
}

/// Pin (the mid-paragraph convergence, probe5c): at the same thread
/// the mixed paragraph wraps one word earlier than the plain one -
/// the closing piece after "fox.\u{a0} " INCLUDES the NBSP (it never
/// hangs) and EXCLUDES the space (the SPACERUN-HANG retreat). The
/// mixed threshold is the plain threshold minus one NBSP advance;
/// both engines measured identical.
#[test]
fn nbsp_space_midtext_budget_is_convergent() {
    // Plain at a 33 pt thread: "aa fox." (32.5) fits, "cc" wraps.
    let plain = shape_one("aa fox. cc");
    assert_eq!(texts(&plain.break_lines(33.0)), vec!["aa fox.", "cc"]);
    // Mixed: the same opportunity's piece is 35 pt (the NBSP
    // included), so the break retreats one opportunity earlier.
    let mixed = shape_one("aa fox.\u{a0} cc");
    assert_eq!(
        texts(&mixed.break_lines(33.0)),
        vec!["aa", "fox.\u{a0}", "cc"],
        "the NBSP counts in the closing piece, the space hangs"
    );
}

/// The ghost line (and the line carrying the NBSP) grows with the
/// tail run's body (R-02 on the run, probe2 B2: the sz-44 tail moves
/// the geometry exactly like the reference's).
#[test]
fn ghost_line_carries_the_run_metrics() {
    let shaped = Shaper::new()
        .shape(&[
            ShapeRun {
                text: "bb.".to_string(),
                face: face(&plain_face()),
                size_pt: SIZE_PT,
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
                text: "\u{a0} ".to_string(),
                face: face(&plain_face()),
                size_pt: 22.0,
                kern: false,
                tracking_pt: 0.0,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
        ])
        .expect("the fixture face shapes");
    let lines = shaped.break_lines(200.0);
    assert_eq!(texts(&lines), vec!["bb.\u{a0}", " "]);
    // hhea 800/-200/0 at 22 pt: single = round(1.0 x 22 x 20) = 440,
    // ascent 17.6 - on BOTH the forced line (the NBSP rides it) and
    // the ghost (its spaces belong to the 22 pt run).
    assert_eq!(lines[0].metrics.single_tw, 440);
    assert_eq!(lines[1].metrics.single_tw, 440);
    assert!((lines[1].metrics.ascent_pt - 17.6).abs() < 1e-9);
    assert!(
        (lines[1].width_pt - 5.5).abs() < 1e-9,
        "the ghost's space advances at the tail run's body, got {}",
        lines[1].width_pt
    );
}

/// The re-diagnosis gates (`TMP\g3\nbsp-glue-impl\discr2\`, the
/// evidence folder of the second diagnosis): a JUSTIFIED paragraph
/// breaks before the last word but renders the tail INLINE on the
/// forced line - no ghost (the mw-just probe's raw dump, probe4.txt
/// lines 62-68: 'fox.' + NBSP + SP on one line; the verbale had read
/// the break alone as "the law fires in justified too").
#[test]
fn justified_breaks_but_renders_the_tail_inline() {
    let shaped = shape_one("The quick brown fox.\u{a0} ");
    let lines = shaped.break_lines_tail_glue_with(200.0, 200.0, 0.0, TailGlue::BreakOnly);
    assert_eq!(
        texts(&lines),
        vec!["The quick brown", "fox.\u{a0} "],
        "the structural break fires, the tail stays inline - no ghost"
    );
    assert_eq!(lines[0].break_kind, BreakKind::Space);
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);
    assert!(
        (lines[1].width_pt - 25.0).abs() < 1e-9,
        "the forced line carries the word plus the NBSP and the SP, got {}",
        lines[1].width_pt
    );
}

/// The legacy gate: a compatibilityMode < 15 document turns the
/// whole machine off - no break, no ghost, the tail renders inline
/// (the mode-14 A/B on the L4-121 document: 'The quick brown fox.'
/// one line, the tail invisible).
#[test]
fn legacy_mode_turns_the_machine_off() {
    let shaped = shape_one("aa bb.\u{a0} ");
    let lines = shaped.break_lines_tail_glue_with(100.0, 100.0, 0.0, TailGlue::Off);
    assert_eq!(
        texts(&lines),
        vec!["aa bb.\u{a0} "],
        "no break, no ghost - the pre-law behaviour"
    );
    assert_eq!(lines[0].break_kind, BreakKind::ParagraphEnd);
}

/// Pin: the original API keeps the full glue (every existing caller
/// is a full-glue context).
#[test]
fn the_old_api_keeps_the_full_glue() {
    let shaped = shape_one("aa bb.\u{a0} ");
    let lines = shaped.break_lines_justify_with(100.0, 100.0, 0.0);
    assert_eq!(texts(&lines), vec!["aa", "bb.\u{a0}", " "]);
}

/// A paragraph of blanks alone (`sonda507.py`): the spaces after the last
/// NBSP close it on a line of their own, a space at its start opens none.
#[test]
fn a_tail_without_a_word_keeps_its_own_lines() {
    let lines_of = |text: &str| -> Vec<String> {
        let lines = shape_one(text).break_lines(100.0);
        lines.into_iter().map(|line| line.text).collect()
    };
    assert_eq!(lines_of("\u{a0} "), ["\u{a0}", " "]);
    assert_eq!(lines_of("\u{a0}\u{a0}  "), ["\u{a0}\u{a0}", "  "]);
    assert_eq!(lines_of(" \u{a0} "), [" \u{a0}", " "]);
    assert_eq!(lines_of("\u{a0} \u{a0} "), ["\u{a0} ", "\u{a0}", " "]);
    assert_eq!(lines_of("\u{a0}"), ["\u{a0}"]);
    assert_eq!(lines_of("  "), ["  "]);
}

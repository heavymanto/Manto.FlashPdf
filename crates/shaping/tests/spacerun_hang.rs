// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the space-run hang law (L-SPACERUN-HANG, G3 causa
//! L4-145; ratifica differita).
//!
//! Law (measured black-box on the golden master, verbale
//! `TMP\g3\hdranchor\verbale-passo0.md`, probes `probe_spacerun*.txt`):
//! a run of U+0020 spaces ending on a break opportunity HANGS - it
//! never counts toward the candidate piece (the fit) and never
//! enters the closed line (text, width, positioning). The next line
//! starts at the first non-space glyph: a line never opens with
//! leftover spaces and a line of only spaces never exists.
//!
//! The L4-145 portator: the multi-line header cells of the table at
//! p1 carry Word's manual space runs ("Group size<15 spaces>(mean or
//! range)"); the engine packed the run's spaces into the closing
//! line (width, shifting centered lines - dx -9.10 pt measured) and
//! spilled the rest as a phantom space-only line (+1 line pitch in
//! the cell stack, +11 pt at the row bottom, +5.5 pt on every
//! vAlign-center cell of the row - the whole-table cascade).
//!
//! Facets measured on the golden: the hang applies also to a
//! LEADING run whose following word does not fit (lead20/lead30 -
//! consumed whole, the first line starts at the word), including a
//! single leading space (sonda3: " AAAAAAAAAAAA" at a 52 pt filo -
//! the reference consumes the space, we kept it and cut a letter
//! shorter); a run that fits with its neighbours is content (mid1/
//! mid8, lead12); identical in body and cells. The single breaking
//! space was already excluded by construction (R-03): the retreat
//! below degenerates to the identity for it.
//!
//! Deferred (measured, registered): the TRAILING run at paragraph
//! end hangs too (sonda3 tail20: the reference renders "AAAA BBBB"
//! as one line, we break and phantom) - touching the remainder-fits
//! close would move f-03 (the one certified-corpus paragraph with a
//! trailing run, `census_spacerun.txt`), a deliberate re-freeze the
//! brief forbids. Census: mid/leading runs are ZERO across the
//! certified 128 - the byte gate is immune by construction.

mod support;

use shaping::{BreakKind, ShapeRun, Shaper};
use support::{FaceSpec, face};

const SIZE_PT: f64 = 10.0;

/// The plain fixture face: letters at 500 units (5 pt), space at
/// 250 (2.5 pt), upem 1000 - the `space_floor` convention.
fn plain_face() -> FaceSpec {
    FaceSpec::new()
        .with_glyph('a', 500)
        .with_glyph('b', 500)
        .with_glyph('c', 500)
        .with_glyph(' ', 250)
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

#[test]
fn a_run_at_the_break_hangs_entirely() {
    // "aa" + 6 spaces + "bb cc" at a 25 pt thread: the run plus
    // "bb" overflows the closing candidate ("aa" + 5 spaces + "bb"
    // = 35 pt at the old piece reading), so the break lands on the
    // run - the WHOLE run hangs. Expected lines: "aa" (10 pt, no
    // trailing spaces) then "bb cc" (22.5 pt, paragraph end).
    let shaped = shape_one("aa      bb cc");
    let lines = shaped.break_lines(25.0);
    assert_eq!(
        texts(&lines),
        vec!["aa", "bb cc"],
        "the space run is consumed by the break, no phantom line"
    );
    assert!(
        (lines[0].width_pt - 10.0).abs() < 1e-9,
        "the closed line's width excludes the whole run, got {}",
        lines[0].width_pt
    );
    assert_eq!(lines[0].break_kind, BreakKind::Space);
    assert_eq!(lines[0].glyph_end, 2, "the line ends before the run");
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);
}

#[test]
fn a_leading_run_that_does_not_fit_is_consumed_whole() {
    // 3 leading spaces + "bb cc" at a 12.5 pt thread: the run with
    // "bb" overflows (17.5 pt), "bb" alone fits. The run is
    // consumed whole - the paragraph's first line starts at the
    // word (the measured lead20/lead30 law; today a phantom line of
    // the leftover spaces opens the paragraph instead).
    let shaped = shape_one("   bb cc");
    let lines = shaped.break_lines(12.5);
    assert_eq!(
        texts(&lines),
        vec!["bb", "cc"],
        "the leading run is consumed, no phantom first line"
    );
    assert_eq!(lines[0].glyph_start, 3, "the first line starts at 'b'");
    assert!(
        (lines[0].width_pt - 10.0).abs() < 1e-9,
        "the line carries no leading spaces, got {}",
        lines[0].width_pt
    );
}

#[test]
fn a_single_leading_space_is_consumed_too() {
    // " bb" at a 12 pt thread: the space with "bb" overflows by
    // 0.5 pt, "bb" alone fits. The sonda3 law: the reference
    // consumes the single leading space (the word starts at the
    // filo); today the emergency cut keeps the space and cuts the
    // word a letter shorter (" b" / "b").
    let shaped = shape_one(" bb");
    let lines = shaped.break_lines(12.0);
    assert_eq!(
        texts(&lines),
        vec!["bb"],
        "the single leading space hangs, the word stays whole"
    );
    assert_eq!(lines[0].break_kind, BreakKind::ParagraphEnd);
    assert_eq!(
        lines[0].glyph_end - lines[0].glyph_start,
        2,
        "the whole word rides the line"
    );
}

#[test]
fn the_single_breaking_space_stays_excluded() {
    // Degenerate pin: one space at the break - the run retreat is
    // the identity, the R-03 "breaking space excluded" behaviour
    // must not move.
    let shaped = shape_one("aa bb");
    let lines = shaped.break_lines(12.5);
    assert_eq!(texts(&lines), vec!["aa", "bb"]);
    assert!((lines[0].width_pt - 10.0).abs() < 1e-9);
    assert_eq!(lines[0].break_kind, BreakKind::Space);
}

#[test]
fn a_fitting_run_is_line_content() {
    // "aa" + 2 spaces + "bb cc" at a 27.5 pt thread: the run fits
    // with its neighbours, so it is content of the closing line -
    // both spaces render and count (the mid1/mid8 probes; the
    // break after "bb " is an ordinary single-space break).
    let shaped = shape_one("aa  bb cc");
    let lines = shaped.break_lines(27.5);
    assert_eq!(texts(&lines), vec!["aa  bb", "cc"]);
    assert!(
        (lines[0].width_pt - 25.0).abs() < 1e-9,
        "the mid-line run counts in the width, got {}",
        lines[0].width_pt
    );
    assert_eq!(lines[0].break_kind, BreakKind::Space);
}

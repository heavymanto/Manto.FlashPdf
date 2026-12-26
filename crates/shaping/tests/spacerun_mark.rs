// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the space-run hang retreat vs the combining mark
//! (L-SPACERUN-HANG errata, G3 regression L1-007; ratifica
//! differita).
//!
//! Law: the retreat of L-SPACERUN-HANG consumes only glyphs whose
//! COVERAGE is entirely U+0020 - a combining mark fused into the
//! cluster of a space (rustybuzz cluster level 1: the grapheme
//! "SP + U+030A" shares the space's cluster, so the mark's
//! byte_start points at the space) is NOT a space and never hangs.
//! The old predicate read the single byte at byte_start, so the
//! mark inherited the space's classification and the retreat
//! deleted its ink from the document.
//!
//! The L1-007 portator (verbale `TMP\g3\m40-bisect\verbale.md`
//! section 4.1): the sexagesimal coordinates carry "56<SP>U+030A"
//! inside one run ("...N 56\u{20}\u{30A}\u{20}41'18,03''..."); the
//! reference closes the line AFTER the mark ("...N 56\u{20}\u{30A}"
//! at the end of line 1, the words identical to the pre-law
//! output) and hangs only the spaces that follow it. The bisect
//! proof: multiset pre->spacerun LOST {'\u{30A}': 19}, GAINED {} -
//! pure ink loss, no reflow (p1/p2/p3 keep the same line count in
//! every stage).
//!
//! The predicate is the coverage rule already used by the T28t
//! tracking fold in the same crate (`shape.rs`: a plain space is a
//! glyph whose covering byte range is non-empty and all U+0020).
//! Census (`census_mark.py`, verbale section 4.1): space+Mn in the
//! same run on G3-244 -> 1 document only (L1-007, 52 instances);
//! certified 78 -> 0.

mod support;

use shaping::{BreakKind, ShapeRun, Shaper};
use support::{FaceSpec, face};

const SIZE_PT: f64 = 10.0;

/// The plain fixture face (the `spacerun_hang` convention) plus the
/// combining ring as a zero-advance mark: letters at 500 units
/// (5 pt), space at 250 (2.5 pt), U+030A at 0.
fn plain_face() -> FaceSpec {
    FaceSpec::new()
        .with_glyph('a', 500)
        .with_glyph('b', 500)
        .with_glyph(' ', 250)
        .with_glyph('\u{30A}', 0)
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
fn a_combining_mark_on_the_hung_space_survives_the_retreat() {
    // The L1-007 construct, ermetic: "aa" + space carrying the
    // combining ring + space + "bb" at a 13 pt thread. The only
    // rightmost break is the space AFTER the mark cluster; the
    // reference closes the line after the mark ("aa\u{20}\u{30A}",
    // width 12.5 pt: the mark advances nothing) and hangs the
    // trailing space. The old byte_start predicate classified the
    // fused mark as a space and the retreat deleted it (line 1
    // "aa", the ring lost from the document - the 19 missing
    // U+030A of the bisect).
    let shaped = shape_one("aa \u{30A} bb");
    let lines = shaped.break_lines(13.0);
    assert_eq!(
        texts(&lines),
        vec!["aa \u{30A}", "bb"],
        "the mark rides the closing line, only the trailing space hangs"
    );
    assert!(
        (lines[0].width_pt - 12.5).abs() < 1e-9,
        "the mark's zero advance keeps the piece at 12.5 pt, got {}",
        lines[0].width_pt
    );
    assert_eq!(
        lines[0].glyph_end, 4,
        "the line closes on the mark, the trailing space hangs"
    );
    assert_eq!(lines[0].break_kind, BreakKind::Space);
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);
}

#[test]
fn a_pure_space_run_still_hangs_whole() {
    // Pin of the law (the `spacerun_hang` suite geometry, the mark
    // moved into the second line's paragraph tail): a PURE run of
    // spaces at the break hangs entirely - the coverage predicate
    // must not narrow the original retreat. "aa" + 6 spaces +
    // "bb" + space + mark at a 25 pt thread: line 1 "aa" (the run
    // consumed whole, no phantom line), line 2 "bb\u{20}\u{30A}"
    // (the paragraph-end close never reaches a retreat).
    let shaped = shape_one("aa      bb \u{30A}");
    let lines = shaped.break_lines(25.0);
    assert_eq!(
        texts(&lines),
        vec!["aa", "bb \u{30A}"],
        "the pure run hangs whole, the paragraph-end mark survives"
    );
    assert!(
        (lines[0].width_pt - 10.0).abs() < 1e-9,
        "the closed line's width excludes the whole run, got {}",
        lines[0].width_pt
    );
    assert_eq!(lines[0].glyph_end, 2, "the line ends before the run");
    assert_eq!(lines[0].break_kind, BreakKind::Space);
}

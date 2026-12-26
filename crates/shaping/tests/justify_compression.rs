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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the justified-compression break (T28x-e, letters of
//! the DOCK-ADV campaign, 27 Nov 2026). The measured LibreOffice law
//! (black-box, `TMP\t28\t28x\t28e`): a JUSTIFIED paragraph under
//! `w:compatSetting compatibilityMode >= 15` breaks its lines as if
//! the wrap width were wider by a compression budget - each space of
//! the piece may shrink to (1 - K) of its natural advance. The
//! letters' critical line keeps one more word through a 4.3 pt
//! compression (the rendered gaps measure 91.3% of natural); the
//! ragged lines and the pre-15 compatibility modes break exactly at
//! the natural width (probes `ragged_modes.py`, `bisect_compat.py`).
//!
//! MODE-15 errata (9 Dec 2026, verbale `TMP\g3\mode15\verbale.md`):
//! the flat K is retired - the budget reads the ellipsis cliff, the
//! paragraph-end QUARTER (K_JUSTIFY_COMPRESSION = 0.25, the V-words
//! flip measured 0.25 exact) and the mid-paragraph half-stretch
//! (the `mode15_compression` suite). These fixtures pin the
//! non-regression side: the marginal word, the T30d close and the
//! off flag behave identically under the old flat and the new
//! regime laws.

mod support;

use shaping::{K_JUSTIFY_COMPRESSION, ShapeRun, Shaper};
use support::{FaceSpec, face};

const SIZE_PT: f64 = 10.0;

/// Letters at 500 units, space at 250, upem 1000 - every letter
/// advances 5 pt, the space 2.5 pt.
fn plain_face() -> FaceSpec {
    FaceSpec::new()
        .with_glyph('A', 500)
        .with_glyph('B', 500)
        .with_glyph('C', 500)
        .with_glyph('D', 500)
        .with_glyph(' ', 250)
}

fn shape_one(spec: &FaceSpec, text: &str) -> shaping::ShapedText {
    Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
            face: face(spec),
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

#[test]
fn justified_compression_keeps_the_marginal_word() {
    // "AA B C D" at a 24.5 pt thread: the piece "AA B C" measures
    // 25 pt - over the thread by 0.5 pt, within the compression
    // budget of two spaces (2 x 2.5 x 0.15 = 0.75 pt). The plain
    // break retreats to "AA B" (17.5 pt); the justified compression
    // keeps "AA B C" and moves only "D" to the second line.
    let shaped = shape_one(&plain_face(), "AA B C D");
    let plain = shaped.break_lines(24.5);
    assert_eq!(plain.len(), 2);
    assert_eq!(plain[0].text.as_str(), "AA B");
    assert_eq!(plain[1].text.as_str(), "C D");

    let compressed = shaped.break_lines_justify_with(24.5, 24.5, K_JUSTIFY_COMPRESSION);
    assert_eq!(compressed.len(), 2);
    assert_eq!(compressed[0].text.as_str(), "AA B C");
    assert_eq!(compressed[1].text.as_str(), "D");
}

#[test]
fn the_whole_paragraph_leans_on_the_compression_budget() {
    // T30d (the letter 013749590's razor, probe `TMP\t30\piece_width.py`):
    // the golden master renders the paragraph's LAST line compressed
    // when it only fits through the budget - the 541.8 pt natural
    // piece squeezes to the 539.2 pt filo at 13% per space, inside
    // the 15% budget. The whole-remainder check reads the budget
    // and closes the paragraph as ONE compressed line; without the
    // budget (or a ragged paragraph) the ordinary two-line break.
    let shaped = shape_one(&plain_face(), "AA B C");
    let compressed = shaped.break_lines_justify_with(24.5, 24.5, K_JUSTIFY_COMPRESSION);
    assert_eq!(compressed.len(), 1, "one line closes the paragraph");
    assert_eq!(compressed[0].text.as_str(), "AA B C");
    assert_eq!(
        compressed[0].break_kind,
        shaping::BreakKind::ParagraphEndCompressed,
        "the compressed close"
    );
    assert!(
        compressed[0].width_pt > 24.5,
        "the natural width exceeds the thread: {}",
        compressed[0].width_pt
    );

    let ragged = shaped.break_lines_justify_with(24.5, 24.5, 0.0);
    assert_eq!(ragged.len(), 2);
    assert_eq!(ragged[1].break_kind, shaping::BreakKind::ParagraphEnd);
}

#[test]
fn justified_compression_stops_at_the_budget() {
    // The G3 taratura (L-COMPR-LAST, verbale
    // `TMP\g3\diag-math\verbale.md` legge 1): the L6-240 title
    // probes showed the golden compressing the 7.5 pt overfull of 9
    // spaces to the filo, and the constant was tariffed at 0.22 per
    // space. "AA B C" (25 pt) at a 24.2 pt thread is over by 0.8 pt,
    // inside the 1.25 pt quarter budget of two spaces (MODE-15
    // errata: the V-words flip measured the paragraph-end regime at
    // 0.25 exact, superseding the flat 0.22): ONE compressed line.
    let shaped = shape_one(&plain_face(), "AA B C");
    let compressed = shaped.break_lines_justify_with(24.2, 24.2, K_JUSTIFY_COMPRESSION);
    assert_eq!(compressed.len(), 1, "the widened budget keeps the line");
    assert_eq!(compressed[0].text.as_str(), "AA B C");
    assert_eq!(
        compressed[0].break_kind,
        shaping::BreakKind::ParagraphEndCompressed,
        "the compressed close"
    );

    // The floor holds: the same shape at a 23.5 pt thread is over
    // by a full point and a half - beyond the 1.25 pt budget. Both
    // breaks retreat to "AA B", the "C" word wraps.
    let compressed = shaped.break_lines_justify_with(23.5, 23.5, K_JUSTIFY_COMPRESSION);
    assert_eq!(compressed.len(), 2);
    assert_eq!(compressed[0].text.as_str(), "AA B");
    assert_eq!(compressed[1].text.as_str(), "C");
}

#[test]
fn zero_compression_is_the_plain_break() {
    // The off flag (ragged lines, compatibility modes before 15)
    // must reproduce the plain break byte for byte.
    let shaped = shape_one(&plain_face(), "AA B C D AA B C D AA B C");
    let plain = shaped.break_lines(31.0);
    let off = shaped.break_lines_justify_with(31.0, 31.0, 0.0);
    assert_eq!(plain.len(), off.len());
    for (a, b) in plain.iter().zip(off.iter()) {
        assert_eq!(a.text.as_str(), b.text.as_str());
    }
}

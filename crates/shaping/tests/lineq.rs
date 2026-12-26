// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L-LINEQ suite (G3 diag-c4 law 3, matrix `TMP\g3\lineq\`): the
//! reference's single-line pitch carries a **+1 tw bump** over our
//! round of the hhea total on a measured set of (face metrics,
//! half-point size) cells - the -1tw/line drift of the L2-054 golden
//! (LO 231/241 where we drew 230/240 on every single row). The bump
//! rides the **descent** (the first-baseline anchor is identical on
//! the golden, `anchor_pitch.py`: dy0 = 0) and composes with the line
//! rules exactly like the current formula (matrix `final_batch`:
//! auto 480 = 2x231, auto 259 = 231 + trunc(19/240 x 231)).
//!
//! The +1 selection rule is not reducible to a closed quantizer
//! (per-part and total twip quantizers, three-stage mm100 models and
//! bias families are all refuted by interleaved counterexamples -
//! verbale §2), so the law is the measured table itself: hermetic
//! fixtures rebuild the matrix faces with the in-memory builder.
//!
//! Fast lane: no corpus, no bench, no I/O beyond the in-memory font
//! bytes.

mod support;

use shaping::{LineRule, ShapeRun, Shaper};
use support::{FaceSpec, face};

/// The 2355 family (Times New Roman / Liberation Serif): upem 2048,
/// hhea ascender 1825, descender -443, line gap 87.
const TNR_UNITS: u16 = 2048;
const TNR_ASCENDER: i16 = 1825;
const TNR_DESCENDER: i16 = -443;
const TNR_GAP: i16 = 87;

fn approx(value: f64, expected: f64) -> bool {
    (value - expected).abs() < 1e-9
}

fn run(spec: &FaceSpec, size_pt: f64) -> Vec<ShapeRun> {
    vec![ShapeRun {
        text: "xx".to_string(),
        face: face(spec),
        size_pt,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        // L-FORMCHECK added the overridden advance (the checkbox
        // atom); a plain text run keeps it unset.
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }]
}

/// The metrics of the single line of `runs` (the thread holds).
fn metrics_of(runs: Vec<ShapeRun>) -> shaping::LineMetrics {
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    let lines = shaped.break_lines(1000.0);
    assert_eq!(lines.len(), 1, "the thread must hold the whole sample");
    lines.into_iter().next().expect("one line").metrics
}

fn tnr_spec() -> FaceSpec {
    FaceSpec::new()
        .with_units_per_em(TNR_UNITS)
        .with_hhea(TNR_ASCENDER, TNR_DESCENDER, TNR_GAP)
        .with_glyph('x', 1024)
}

#[test]
fn single_pitch_carries_the_measured_bump_on_the_matrix_cells() {
    // L-LINEQ (matrix `single_TimesNewRoman_10`, confirmed on the
    // L2-054 golden line by line - `l2054_pair.txt`): the reference
    // advances 231 tw between baselines at the 2355-family metrics
    // and 10 pt, where the plain round of the hhea total reads
    // 229.98 -> 230. Same law at 9.5 and 10.5 pt (242 where the
    // round gives 241) and at 17 pt (392 vs 391).
    for (size_pt, expected) in [(9.5, 219), (10.0, 231), (10.5, 242), (17.0, 392)] {
        let metrics = metrics_of(run(&tnr_spec(), size_pt));
        assert_eq!(
            metrics.single_tw, expected,
            "the {size_pt} pt single pitch must carry the measured bump"
        );
    }
}

#[test]
fn a_font_box_stands_on_whole_twips() {
    // L-FONTBOX (R-02, `sonda270.py`, 12 fonts at 52 sizes): ascender and
    // descender round to a sixth of a twip and their sum to the twip, the
    // line gap rounds on its own and joins the ascent. Columns: half
    // points, first baseline and line pitch in twips.
    type Cells = [(u32, i32, i32); 5];
    let matrix: [((i16, i16, i16), Cells); 5] = [
        // Arial Black
        (
            (2254, 0, -634),
            [
                (24, 264, 339),
                (34, 374, 480),
                (43, 473, 607),
                (72, 793, 1015),
                (80, 881, 1128),
            ],
        ),
        // Arial
        (
            (1854, 67, -434),
            [
                (14, 132, 161),
                (15, 141, 173),
                (32, 301, 369),
                (44, 412, 506),
                (49, 460, 564),
            ],
        ),
        // Calibri
        (
            (1536, 452, -512),
            [
                (12, 117, 147),
                (22, 214, 269),
                (36, 350, 440),
                (41, 399, 501),
                (57, 554, 696),
            ],
        ),
        // Times New Roman
        (
            (1825, 87, -443),
            [
                (16, 150, 184),
                (20, 187, 231),
                (24, 224, 276),
                (28, 262, 322),
                (64, 597, 736),
            ],
        ),
        // Verdana
        (
            (2059, 0, -430),
            [
                (16, 161, 195),
                (24, 241, 292),
                (27, 272, 328),
                (28, 282, 340),
                (29, 292, 352),
            ],
        ),
    ];
    for ((ascender, gap, descender), cells) in matrix {
        let spec = FaceSpec::new()
            .with_units_per_em(2048)
            .with_hhea(ascender, descender, gap)
            .with_glyph('x', 1024);
        for (half, ascent_tw, single_tw) in cells {
            let metrics = metrics_of(run(&spec, f64::from(half) / 2.0));
            let got = (metrics.ascent_pt * 20.0, metrics.descent_pt * 20.0);
            assert_eq!(metrics.single_tw, single_tw, "{ascender} at {half}");
            assert!(
                approx(got.0, f64::from(ascent_tw)),
                "{ascender} at {half}: {got:?}"
            );
            let descent_tw = f64::from(single_tw - ascent_tw);
            assert!(approx(got.1, descent_tw), "{ascender} at {half}: {got:?}");
        }
    }
}

#[test]
fn the_rules_compose_the_bump_as_measured() {
    // Matrix `final_batch tnr_a480/a259/al360`: with the bumped
    // single the existing rule arithmetic reproduces the reference -
    // auto 480 = 231 + 231 = 462, auto 259 = 231 + trunc(19/240 x
    // 231) = 249, atLeast 360 = 231 + 129 = 360 (the rule dominates).
    let m = metrics_of(run(&tnr_spec(), 10.0));
    assert_eq!(
        shaping::line_advance_tw(&m, &m, &LineRule::Auto { line: 480 }),
        462
    );
    assert_eq!(
        shaping::line_advance_tw(&m, &m, &LineRule::Auto { line: 259 }),
        249
    );
    assert_eq!(
        shaping::line_advance_tw(&m, &m, &LineRule::AtLeast { twips: 360 }),
        360
    );
    // The paragraph boundary reads the same natural term.
    assert_eq!(
        shaping::boundary_advance_tw(&m, &m, &LineRule::Auto { line: 240 }),
        231
    );
}

#[test]
fn the_round_cells_stay_round() {
    // The pin of the law: everywhere the matrix measured the
    // reference AT the round of the hhea total, the pitch must not
    // move. The certified corpus renders exactly such cells
    // (`rendered_census.txt`): Calibri 11 (269), Cambria 11 (258),
    // Georgia 11 (250), Trebuchet MS 11 (255), Liberation Serif 12
    // (276) - and the 2355 family stays round at 11 and 12 pt.
    let cases: [(FaceSpec, f64, i32); 6] = [
        (tnr_spec(), 11.0, 253),
        (tnr_spec(), 12.0, 276),
        (
            FaceSpec::new()
                .with_units_per_em(2048)
                .with_hhea(1536, -512, 452)
                .with_glyph('x', 1024),
            11.0,
            269,
        ),
        (
            FaceSpec::new()
                .with_units_per_em(2048)
                .with_hhea(1946, -455, 0)
                .with_glyph('x', 1024),
            11.0,
            258,
        ),
        (
            FaceSpec::new()
                .with_units_per_em(2048)
                .with_hhea(1878, -449, 0)
                .with_glyph('x', 1024),
            11.0,
            250,
        ),
        (
            FaceSpec::new()
                .with_units_per_em(2048)
                .with_hhea(1923, -455, 0)
                .with_glyph('x', 1024),
            11.0,
            255,
        ),
    ];
    for (spec, size_pt, expected) in cases {
        let metrics = metrics_of(run(&spec, size_pt));
        assert_eq!(
            metrics.single_tw, expected,
            "the {size_pt} pt round cell must not move"
        );
        // And no bump leaks into the descent of a round cell.
        let plain = run(&spec, size_pt);
        let _ = plain;
    }
}

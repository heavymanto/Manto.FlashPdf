// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the line metrics (task T10, interface I-05, rule
//! R-02): hermetic fixtures — the reference numbers of the rule
//! itself, rebuilt with the in-memory face builder (Cambria hhea
//! at 11 pt) and with literal metrics for the pure advance
//! arithmetic.
//!
//! Fast lane: no corpus, no bench, no I/O beyond the in-memory font
//! bytes.

mod support;

use shaping::{LineMetrics, LineRule, ShapeRun, Shaper};
use support::{FaceSpec, face};

/// R-02 par. 7 (Cambria): upm 2048, hhea ascender 1946, descender
/// -455, line gap 0.
const CAMBRIA_UNITS: u16 = 2048;
const CAMBRIA_ASCENDER: i16 = 1946;
const CAMBRIA_DESCENDER: i16 = -455;
const CAMBRIA_GAP: i16 = 0;
/// Cambria body size of the R-02 par. 8 example.
const CAMBRIA_SIZE: f64 = 11.0;

fn approx(value: f64, expected: f64) -> bool {
    (value - expected).abs() < 1e-9
}

/// The metrics of the single line of `runs` on a thread that holds
/// everything.
fn metrics_of(runs: Vec<ShapeRun>) -> LineMetrics {
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    let lines = shaped.break_lines(1000.0);
    assert_eq!(lines.len(), 1, "the thread must hold the whole sample");
    lines.into_iter().next().expect("one line").metrics
}

/// The R-02 reference line: Cambria hhea at 11 pt.
fn cambria_metrics() -> LineMetrics {
    let spec = FaceSpec::new()
        .with_units_per_em(CAMBRIA_UNITS)
        .with_hhea(CAMBRIA_ASCENDER, CAMBRIA_DESCENDER, CAMBRIA_GAP)
        .with_glyph('x', 1024);
    metrics_of(vec![ShapeRun {
        text: "xx".to_string(),
        face: face(&spec),
        size_pt: CAMBRIA_SIZE,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }])
}

#[test]
fn line_metrics_carry_the_hhea_reference_numbers() {
    // R-02 par. 4.1/4.2 (D1, D2) and L-FONTBOX: the metric is hhea, the
    // gap goes into the ascent and both stand on whole twips: 209 and 49,
    // the 10,45 and 2,45 pt of par. 7.
    let metrics = cambria_metrics();
    assert!(
        approx(metrics.ascent_pt, 10.45),
        "ascent: {}",
        metrics.ascent_pt
    );
    assert!(
        approx(metrics.descent_pt, 2.45),
        "descent: {}",
        metrics.descent_pt
    );
    assert_eq!(metrics.single_tw, 258);
}

#[test]
fn a_mixed_line_takes_the_max_of_each_metric() {
    // R-02 par. 4.2/4.4 (D3, D5, verification M18): max of the
    // ascents, max of the descents, max of the singles - not the
    // dominant run, not an average. upm 1000, hhea 800/-200/0:
    // 10 pt -> 8.0/2.0/200, 20 pt -> 16.0/4.0/400.
    let spec = FaceSpec::new().with_glyph('a', 100).with_glyph('b', 100);
    let small = ShapeRun {
        text: "aa".to_string(),
        face: face(&spec),
        size_pt: 10.0,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let large = ShapeRun {
        text: "bb".to_string(),
        face: face(&spec),
        size_pt: 20.0,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let metrics = metrics_of(vec![small, large]);
    assert!(
        approx(metrics.ascent_pt, 16.0),
        "ascent: {}",
        metrics.ascent_pt
    );
    assert!(
        approx(metrics.descent_pt, 4.0),
        "descent: {}",
        metrics.descent_pt
    );
    assert_eq!(metrics.single_tw, 400);
}

#[test]
fn a_whitespace_only_run_contributes_no_line_metrics() {
    // T30c (the letter 013749590's sz-23 highlighted space, probe
    // `TMP\t30\letter_p1_baselines.py`): a run whose entire text is
    // spaces does NOT inflate the line box - the golden master
    // keeps the 10 pt Verdana pitch (243 tw) on a line whose only
    // larger run is an 11.5 pt space. The max law of R-02 reads
    // the runs with TEXT; a whitespace-only run rides the box.
    let spec = FaceSpec::new().with_glyph('a', 100).with_glyph(' ', 50);
    let text = ShapeRun {
        text: "aa".to_string(),
        face: face(&spec),
        size_pt: 10.0,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let space = ShapeRun {
        text: " ".to_string(),
        face: face(&spec.clone()),
        size_pt: 20.0,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let metrics = metrics_of(vec![text, space]);
    assert!(
        approx(metrics.ascent_pt, 8.0),
        "the text run's ascent: {}",
        metrics.ascent_pt
    );
    assert!(
        approx(metrics.descent_pt, 2.0),
        "the text run's descent: {}",
        metrics.descent_pt
    );
    assert_eq!(metrics.single_tw, 200);
}

#[test]
fn an_all_whitespace_line_keeps_its_metrics() {
    // The guard of the law above: a line made ONLY of whitespace
    // runs still carries metrics (the fallback pass) - never the
    // negative-infinity seeds. L-SPACETAB-ROOM errata (G3, lotto
    // 17, measured 11 Dec 2026): this fallback is NOT the golden
    // master's law - LibreOffice keeps the plain body box on a
    // tab post of only big spaces (probe matrix 7,
    // `TMP\g3\spacetab\`: LO 13.5 pt vs MC 16.2 pt). Zero park
    // carriers (census_fallback.py, all three corpora 0), so the
    // divergence stays pinned as-is: a declared lacuna, not a law.
    // The faithful fix needs the body font at this seat, which the
    // shaper does not know.
    let spec = FaceSpec::new().with_glyph(' ', 50);
    let space = ShapeRun {
        text: "  ".to_string(),
        face: face(&spec),
        size_pt: 20.0,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let metrics = metrics_of(vec![space]);
    assert!(
        metrics.ascent_pt.is_finite() && metrics.ascent_pt > 0.0,
        "the fallback ascent: {}",
        metrics.ascent_pt
    );
    assert!(
        metrics.descent_pt.is_finite() && metrics.descent_pt > 0.0,
        "the fallback descent: {}",
        metrics.descent_pt
    );
    assert_eq!(metrics.single_tw, 400);
}

#[test]
fn line_advance_tw_reproduces_the_r02_example() {
    // R-02 par. 8: Cambria 11, auto. L = 240 -> 258 tw;
    // L = 360 -> 258 + trunc(0.5 x 258) = 387 tw. The corpus
    // default L = 276 -> 258 + trunc(0.15 x 258) = 296 tw.
    let metrics = cambria_metrics();
    let single = LineRule::Auto { line: 240 };
    assert_eq!(shaping::line_advance_tw(&metrics, &metrics, &single), 258);
    let one_and_a_half = LineRule::Auto { line: 360 };
    assert_eq!(
        shaping::line_advance_tw(&metrics, &metrics, &one_and_a_half),
        387
    );
    let corpus_default = LineRule::Auto { line: 276 };
    assert_eq!(
        shaping::line_advance_tw(&metrics, &metrics, &corpus_default),
        296
    );
}

#[test]
fn line_advance_at_least_never_shrinks_below_the_natural_step() {
    // R-02 par. 4.6 (D7): the comparison is with the single of the
    // arriving line; a smaller N leaves the natural step.
    let metrics = LineMetrics {
        ascent_pt: 10.45,
        ambient_ascent_pt: 0.0,
        descent_pt: 2.45,
        single_tw: 258,
        blank_single_tw: 0,
    };
    let tighter = LineRule::AtLeast { twips: 200 };
    assert_eq!(shaping::line_advance_tw(&metrics, &metrics, &tighter), 258);
    let looser = LineRule::AtLeast { twips: 300 };
    assert_eq!(shaping::line_advance_tw(&metrics, &metrics, &looser), 300);
}

#[test]
fn line_advance_exact_is_exact_even_below_the_natural_step() {
    // R-02 par. 4.7 (D8): the step is N, the extra may be
    // negative - no clamp.
    let metrics = LineMetrics {
        ascent_pt: 10.45,
        ambient_ascent_pt: 0.0,
        descent_pt: 2.45,
        single_tw: 258,
        blank_single_tw: 0,
    };
    let reference = LineRule::Exact { twips: 280 };
    assert_eq!(
        shaping::line_advance_tw(&metrics, &metrics, &reference),
        280
    );
    let tight = LineRule::Exact { twips: 200 };
    assert_eq!(shaping::line_advance_tw(&metrics, &metrics, &tight), 200);
}

#[test]
fn line_advance_uses_the_ascent_of_the_arriving_line() {
    // R-02 par. 4.3 (D4): the natural term is D_i + A_{i+1} - the
    // ascent belongs to the line that arrives. round_twips(2.45 +
    // 16.0) = 369 tw, auto single so no extra.
    let above = LineMetrics {
        ascent_pt: 10.45,
        ambient_ascent_pt: 0.0,
        descent_pt: 2.45,
        single_tw: 258,
        blank_single_tw: 0,
    };
    let below = LineMetrics {
        ascent_pt: 16.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 4.0,
        single_tw: 400,
        blank_single_tw: 0,
    };
    let single = LineRule::Auto { line: 240 };
    assert_eq!(shaping::line_advance_tw(&above, &below, &single), 369);
}

#[test]
fn a_face_with_an_east_asian_code_page_stands_taller() {
    // L-CJKLINE (R-02): ascender and descender grow by 1.27, the gap
    // does not. SimSun: 220/-36/36 on 256 units; any of bits 17-21.
    let at_a_hundred = |ranges: Option<u32>| {
        let mut spec = FaceSpec::new()
            .with_units_per_em(256)
            .with_hhea(220, -36, 36)
            .with_glyph('H', 128);
        spec.code_pages = ranges;
        metrics_of(vec![ShapeRun {
            text: "H".to_string(),
            face: face(&spec),
            size_pt: 100.0,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])
    };
    // 2183 tw of ascender and 281 of gap, out of a 2821 line.
    let (plain, tall) = (100.0, 123.2);
    for bit in 17..=21 {
        let metrics = at_a_hundred(Some(1 | 1 << bit));
        assert!(
            approx(metrics.ascent_pt, tall),
            "bit {bit}: {}",
            metrics.ascent_pt
        );
        assert!(approx(metrics.ambient_ascent_pt, tall));
        assert!(approx(metrics.descent_pt, 17.85));
        assert_eq!(metrics.single_tw, 2821);
    }
    for other in [None, Some(0), Some(1 | 1 << 16 | 1 << 22)] {
        let metrics = at_a_hundred(other);
        assert!(approx(metrics.ascent_pt, plain), "{other:?}");
        assert_eq!(metrics.single_tw, 2281);
    }
}

#[test]
fn an_inner_blank_keeps_its_single_apart() {
    // L-BLANKLEAD: a blank between two texts tells its own single, the
    // blanks that close the line do not.
    let run = |text: &str, size_pt: f64| ShapeRun {
        text: text.to_string(),
        face: face(&FaceSpec::new().with_glyph('a', 100).with_glyph(' ', 50)),
        size_pt,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let inner = metrics_of(vec![run("a", 10.0), run(" ", 20.0), run("a", 10.0)]);
    assert_eq!((inner.single_tw, inner.blank_single_tw), (200, 400));
    let last = metrics_of(vec![run("aa", 10.0), run(" ", 20.0)]);
    assert_eq!((last.single_tw, last.blank_single_tw), (200, 0));
}

#[test]
fn an_east_asian_box_grows_after_its_rounding() {
    // `sonda276.py`, six faces at 52 sizes: the whole-twip box of
    // L-FONTBOX times 1.27, cut to the twip. MS Gothic, 220/-36 on 256
    // units: size, first baseline, pitch.
    for (size_pt, ascent_tw, single_tw) in [
        (10.0, 218, 254),
        (10.5, 229, 266),
        (11.0, 240, 279),
        (12.0, 261, 304),
        (14.0, 306, 355),
        (15.0, 327, 381),
    ] {
        let mut spec = FaceSpec::new()
            .with_units_per_em(256)
            .with_hhea(220, -36, 0)
            .with_glyph('H', 128);
        spec.code_pages = Some(1 << 17);
        let metrics = metrics_of(vec![ShapeRun {
            text: "H".to_string(),
            face: face(&spec),
            size_pt,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }]);
        let measured = (metrics.ascent_pt * 20.0).round() as i32;
        assert_eq!(
            (measured, metrics.single_tw),
            (ascent_tw, single_tw),
            "{size_pt} pt"
        );
    }
}

#[test]
fn fonts_of_different_shape_make_one_box() {
    // L-MIXBOX (R-02, `sonda288.py`): the single of a mixed line is the
    // highest ascent plus the lowest descent, higher than either font.
    // At 10 pt: 180 + 20 and 120 + 80 twips.
    let run = |letter: char, ascender: i16, descender: i16| {
        let spec = FaceSpec::new()
            .with_hhea(ascender, descender, 0)
            .with_glyph(letter, 100);
        ShapeRun {
            text: letter.to_string(),
            face: face(&spec),
            size_pt: 10.0,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }
    };
    let metrics = metrics_of(vec![run('a', 900, -100), run('b', 600, -400)]);
    assert!(approx(metrics.ascent_pt, 9.0) && approx(metrics.descent_pt, 4.0));
    assert_eq!(metrics.single_tw, 260);
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the auto-below-single line box (tasks T28s/T28s-bis,
//! rule R-02 errata "percent box", interface I-05 amendment):
//! hermetic fixtures, no faces, no corpus, no I/O. Fast lane.
//!
//! The law under test (measured black-box on the golden master,
//! `TMP\t28\t28s-passo0\verbale-passo0.md` and the T28s-bis
//! refinement `TMP\t28\t28s-bis\intra-vs-boundary.txt`): a line of
//! a paragraph with `lineRule = auto { line: N }` and N < 240 sits
//! in a box whose height is the **integer-percent truncation** of
//! the single (`pct = round(N * 100 / 240)`,
//! `H = trunc(single * pct / 100)`) with the baseline at 80% of
//! the box (`B = floor(0.8 * H)`, `D = H - B`). Those INTEGER box
//! parts replace the font parts in the anchor, the boundary
//! natural term, the fit test and the render box; the INTRA step
//! instead reads the **fractional** parts rounded per pair -
//! `round((0.2*single_prev + 0.8*single_next) * pct / 100)` - the
//! measured wobble of the real multi-line paragraphs (DDS1 p1
//! pitches 200/201 averaging H_frac 200.83; the mixed 9->10 pt
//! pitch 219; the synthetic N=224 intra 193 vs its boundary 192).
//! The rule contributes no extra in either direction. N >= 240
//! keeps the historical law (font parts + trunc extra), verified
//! unchanged by the same probes.
//!
//! The fixture metrics are Arial 9 pt: A = 169 tw (8.45 pt),
//! D = 38 tw (1.9 pt), single = 207 tw. Measured boxes:
//! N=200 -> H 171 / B 136, N=208 -> 180/144, N=216 -> 186/148,
//! N=224 -> 192/153, N=232 -> 200/160; 12 pt confirmation
//! (single 276): N=232 -> H 267 / B 213.
//!
//! RED stage: compile-time - `auto_box_tw` does not exist at HEAD
//! (the T28s GREEN was rolled back for the trunc-intra regression;
//! this suite pins the refined law).

use shaping::{LineMetrics, LineRule, auto_box_tw, boundary_advance_tw, line_advance_tw};

/// Arial 9 pt font parts: A 169 tw, D 38 tw, single 207 tw.
fn arial9() -> LineMetrics {
    LineMetrics {
        ascent_pt: 8.45,
        ambient_ascent_pt: 0.0,
        descent_pt: 1.9,
        single_tw: 207,
        blank_single_tw: 0,
    }
}

/// Arial 10 pt font parts: A 188 tw, D 42 tw, single 230 tw.
fn arial10() -> LineMetrics {
    LineMetrics {
        ascent_pt: 9.37,
        ambient_ascent_pt: 0.0,
        descent_pt: 2.11,
        single_tw: 230,
        blank_single_tw: 0,
    }
}

fn auto(line: i32) -> LineRule {
    LineRule::Auto { line }
}

// --- the percent box ------------------------------------------------

#[test]
fn auto_box_tw_measures_the_percent_box() {
    // pct = round(N*100/240), H = trunc(single*pct/100),
    // B = floor(0.8*H), D = H - B (measured, verbale T28s).
    assert_eq!(auto_box_tw(207, 232), (160, 40));
    assert_eq!(auto_box_tw(207, 224), (153, 39));
    assert_eq!(auto_box_tw(207, 216), (148, 38));
    assert_eq!(auto_box_tw(207, 208), (144, 36));
    assert_eq!(auto_box_tw(207, 200), (136, 35));
    // 12 pt confirmation: single 276 -> H = trunc(276*0.97) = 267,
    // B = floor(213.6) = 213.
    assert_eq!(auto_box_tw(276, 232), (213, 54));
}

// --- the intra-paragraph step ----------------------------------------

#[test]
fn auto_below_single_intra_step_rounds_the_fractional_parts() {
    // N=232: round(207*0.97) = round(200.79) = 201 - the real
    // DDS1 wobble averages 200.8 (pitches 200/201); the old font
    // law also gave 201, the T28s trunc box gave 200 (the
    // regression).
    let m = arial9();
    assert_eq!(line_advance_tw(&m, &m, &auto(232)), 201);
}

#[test]
fn auto_below_single_intra_step_pct_points() {
    // round(single*pct/100) per pair: 208 -> 180, 216 -> 186,
    // 224 -> 193 (the measured synthetic intra of
    // intra-vs-boundary.txt), 200 -> 172 (its boundary is 171 -
    // the fractional rounding is the intra law, the trunc parts
    // are the boundary law).
    let m = arial9();
    assert_eq!(line_advance_tw(&m, &m, &auto(200)), 172);
    assert_eq!(line_advance_tw(&m, &m, &auto(208)), 180);
    assert_eq!(line_advance_tw(&m, &m, &auto(216)), 186);
    assert_eq!(line_advance_tw(&m, &m, &auto(224)), 193);
}

#[test]
fn auto_below_single_intra_step_mixed_sizes_read_both_singles() {
    // The mixed 9->10 pt transition of the real DDS1 p1 ¶[3]:
    // round((0.2*207 + 0.8*230)*0.97) = round(218.62) = 219 (the
    // measured pitch), and the reverse 10->9:
    // round((0.2*230 + 0.8*207)*0.97) = round(205.34) = 205 (the
    // measured 205).
    let m9 = arial9();
    let m10 = arial10();
    assert_eq!(line_advance_tw(&m9, &m10, &auto(232)), 219);
    assert_eq!(line_advance_tw(&m10, &m9, &auto(232)), 205);
}

#[test]
fn auto_below_single_intra_step_is_idempotent_on_boxed_parts() {
    // The callers that already box the parts (layout
    // `effective_metrics`) must get the same step: the intra law
    // derives from `single_tw`, which the box preserves.
    let m = arial9();
    let boxed = LineMetrics {
        ascent_pt: 160.0 / 20.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 40.0 / 20.0,
        single_tw: 207,
        blank_single_tw: 0,
    };
    assert_eq!(line_advance_tw(&boxed, &boxed, &auto(232)), 201);
    assert_eq!(line_advance_tw(&m, &boxed, &auto(232)), 201);
    assert_eq!(line_advance_tw(&boxed, &m, &auto(232)), 201);
}

#[test]
fn auto_at_or_above_single_keeps_the_extra_law() {
    // N >= 240 is the historical law, pinned unchanged: the natural
    // term plus the truncated extra (golden probes a240/a248/a276).
    let m = arial9();
    assert_eq!(line_advance_tw(&m, &m, &auto(240)), 207);
    assert_eq!(line_advance_tw(&m, &m, &auto(248)), 213);
    assert_eq!(line_advance_tw(&m, &m, &auto(276)), 238);
}

// --- the paragraph boundary ------------------------------------------

#[test]
fn boundary_departing_auto_below_single_reads_the_box_descent() {
    // Departing an auto-232 line into a single line: the departing
    // descent is the box D = 40 (the font law gives
    // round(38+169)-6 = 201, the golden master gives 209).
    let m = arial9();
    assert_eq!(boundary_advance_tw(&m, &m, &auto(232)), 209);
}

#[test]
fn boundary_arriving_auto_below_single_reads_the_box_ascent() {
    // The arriving side must arrive pre-boxed (the caller owns the
    // arriving rule): B = 160 -> round(38 + 160) = 198, the golden
    // heading->nota-body boundary of DDS1 p3.
    let m = arial9();
    let boxed = LineMetrics {
        ascent_pt: 160.0 / 20.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 40.0 / 20.0,
        single_tw: 207,
        blank_single_tw: 0,
    };
    assert_eq!(boundary_advance_tw(&m, &boxed, &auto(240)), 198);
}

#[test]
fn boundary_at_or_above_single_keeps_the_extra_law() {
    let m = arial9();
    // Departing auto-276 into single: 207 + trunc(0.15*207) = 238.
    assert_eq!(boundary_advance_tw(&m, &m, &auto(276)), 238);
    // Departing single into single: the plain natural term.
    assert_eq!(boundary_advance_tw(&m, &m, &auto(240)), 207);
}

#[test]
fn auto_box_tw_at_single_is_the_font_split() {
    // N = 240 stays on the font path (single); the helper is only
    // defined for the below-single domain but must not invent a
    // 80/20 box there: the callers guard with `line < 240` and the
    // law pins the single rule to the font parts. We assert the
    // guard domain explicitly: 240 maps to the single height.
    assert_eq!(auto_box_tw(207, 240).0 + auto_box_tw(207, 240).1, 207);
}

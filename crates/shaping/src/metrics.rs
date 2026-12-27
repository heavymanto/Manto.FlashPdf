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

//! The line advance (I-05, R-02 par. 4.3-4.7): the vertical steps
//! in twips between lines - within a paragraph and across the
//! paragraph boundary (R-04 section 4.1 errata).

use crate::types::{LineMetrics, LineRule};

/// `round_twips` (R-02 par. 4.3): nearest twip, half away from zero
/// (`f64::round`); the rule records no measured point landing on a tie.
fn round_twips(points: f64) -> i32 {
    (points * 20.0).round() as i32
}

/// The line box of an `auto { line: N }` rule with N < 240 (T28s /
/// T28s-bis, R-02 errata "percent box"): the golden master
/// quantizes the proportion to an **integer percent** -
/// `pct = round(N * 100 / 240)` - truncates the box -
/// `H = trunc(single * pct / 100)` - and places the baseline at
/// 80% of it: `B = floor(0.8 * H)`, `D = H - B`. Measured on Arial
/// 9 pt (single 207): N = 200, 208, 216, 224, 232 -> H = 171, 180,
/// 186, 192, 200 with B = 136, 144, 148, 153, 160; confirmed at
/// 12 pt (N = 232 -> H 267, B 213). The same split as the `exact`
/// box of height H (T12a). N >= 240 keeps the historical law
/// (font parts plus truncated extra) and never reads this helper:
/// the callers guard with `line < 240`.
///
/// These INTEGER parts serve the anchor, the boundary natural
/// term, the fit test and the render box. The INTRA step does NOT
/// read them: it rounds the fractional parts per pair (the T28s-bis
/// refinement - the real multi-line paragraphs wobble at H_frac =
/// 200.83 with pitches 200/201, the synthetic N=224 intra measures
/// 193 against its own boundary 192).
pub fn auto_box_tw(single_tw: i32, line: i32) -> (i32, i32) {
    let pct = auto_percent(line);
    let height = ((single_tw as f64) * (pct as f64) / 100.0).trunc() as i32;
    let ascent = (height as f64 * 0.8).floor() as i32;
    (ascent, height - ascent)
}

/// The percent of the single line an `auto` rule below 240 asks for,
/// never less than half of it (law L-LINEFLOOR, R-19 par. 6).
fn auto_percent(line: i32) -> i32 {
    ((line as f64 * 100.0 / 240.0).round() as i32).max(50)
}

/// The vertical step between the line `prev` and the line that arrives
/// `next` (I-05). The natural term uses the descent of the line above
/// and the **ascent of the arriving line** (R-02 D4); `extra` follows
/// the paragraph's `LineRule` and is always computed on the arriving
/// line.
///
/// - `auto { line: L }` with L >= 240 - `floor(single(next) * pct / 100)`
///   minus `single(next)`, with `pct = round_half_up(L * 100 / 240)` added to
///   the natural step (240 = single spacing);
/// - `auto { line: L }` with L < 240 - the T28s-bis percent box: the
///   step is the FRACTIONAL box rounded per pair,
///   `round((0.2*single(prev) + 0.8*single(next)) * pct / 100)` - the
///   measured intra wobble of the real acts (N = 232: 201, matching
///   the old font-law value that never regressed; the mixed 9->10 pt
///   transition: 219); the extra is zero because the box carries
///   the rule;
/// - `atLeast { twips: N }` - `max(0, N - single(next))` added: a
///   smaller N leaves the natural step (D7);
/// - `exact { twips: N }` - the step is N, the extra may be negative,
///   no clamp (D8).
pub fn line_advance_tw(prev: &LineMetrics, next: &LineMetrics, rule: &LineRule) -> i32 {
    match *rule {
        LineRule::Auto { line } if line < 240 => {
            let pct = f64::from(auto_percent(line));
            let step = (0.2 * prev.single_tw as f64 + 0.8 * next.single_tw as f64) * pct / 100.0;
            step.round() as i32
        }
        LineRule::Auto { line } => {
            let natural = round_twips(prev.descent_pt + next.ascent_pt);
            natural + auto_multiple_extra_tw(next.single_tw, line)
        }
        LineRule::AtLeast { twips } => {
            let natural = round_twips(prev.descent_pt + next.ascent_pt);
            natural + (twips - next.single_tw).max(0)
        }
        LineRule::Exact { twips } => twips,
    }
}

/// Extra of an `auto { line: L }` rule with L >= 240 over the single
/// step: `floor(single * pct / 100) - single` with
/// `pct = floor(L * 100 / 240 + 0.5)` (round half up). Measured on
/// LibreOffice 26.2.6.3, 22 values of the corpus census on Arial 12
/// pt (22/22 agree; the truncated law agreed on 1/22).
fn auto_multiple_extra_tw(single_tw: i32, line: i32) -> i32 {
    let pct = (line as f64 * 100.0 / 240.0 + 0.5).floor() as i32;
    let step = (single_tw as f64 * pct as f64 / 100.0).floor() as i32;
    step - single_tw
}

/// The vertical step of a line on a document grid (`w:docGrid
/// w:type="lines"`, L-GRIDLAW): the natural step rounded UP to a whole
/// number of grid cells. `natural = descent(prev) + ascent(next)`,
/// the same term `line_advance_tw` carries (R-02 D4). Measured on
/// LibreOffice 26.2.6.3 over 72 cells (pitch 312/360/480 x body
/// 10..24 x Times/Arial/Calibri): 72 of 72 agree. A `pitch` of zero
/// leaves the grid inert and returns the natural step unchanged.
pub fn grid_line_advance_tw(prev: &LineMetrics, next: &LineMetrics, pitch: i32) -> i32 {
    let natural = round_twips(prev.descent_pt + next.ascent_pt);
    if pitch <= 0 {
        return natural;
    }
    let cells = (natural + pitch - 1) / pitch;
    cells.max(1) * pitch
}

/// The space a cell keeps below its last line under `auto line`, above the
/// single spacing (L-CELLTAIL, R-02): the size of the style times 1.15, times
/// a whole percentage taken from hundredths of a millimetre, cut to the twip.
/// A height that no size gives keeps the plain product.
pub fn cell_tail_lead_tw(line: i32, style_single_tw: i32) -> i32 {
    let (line, single) = (i64::from(line), i64::from(style_single_tw));
    // The size, in half points, behind `2355 / 2048` em.
    let size = (2 * single + 11) / 23;
    if line <= 240 || (2355 * 10 * size + 1024) / 2048 != single {
        return ((line - 240) as f64 / 240.0 * single as f64).trunc() as i32;
    }
    let mm100 = (line * 127 + 36) / 72;
    let percent = (mm100 * 200 + 423) / 846 - 100;
    let product = size * percent;
    // Where the product is a whole number of twips the reference loses one
    // for some values, the same ones at every power of two.
    let mut step = product / 200;
    while step >= 32 {
        step /= 2;
    }
    while (1..16).contains(&step) {
        step *= 2;
    }
    let lost = product % 200 == 0 && (21..=28).contains(&step);
    (product * 23 / 200 - i64::from(lost)) as i32
}

/// The vertical step between the LAST line of one paragraph and
/// the FIRST line of the next (I-05 amendment of 11 Nov 2026, R-04
/// section 4.1 errata): the font-metric part only - the paragraph
/// spacing `max(after, before)` and the bottom border are layout
/// concerns that add on top of this value.
///
/// The natural term is the same as `line_advance_tw` (descent of
/// the departing line, ascent of the arriving one, R-02 D4); the
/// rule extra is the DEPARTING paragraph's, computed on the single
/// of its own last line (probe5b: the corpus body never
/// distinguishes the two singles, the mixed 26/11 pt transitions
/// do - Q02->Q03 vs Q03->Q04).
///
/// - `auto { line: L }` with L >= 240 - `floor(single(prev) * pct / 100)
///   - single(prev)` with `pct = round_half_up(L * 100 / 240)` added to the natural step;
/// - `auto { line: L }` with L < 240 - the T28s-bis percent box: the
///   departing descent is the INTEGER box part (`auto_box_tw` on the
///   departing single) and the extra is zero (the box carries the
///   rule). The arriving ascent must arrive **pre-boxed** when the
///   arriving paragraph is itself auto-below-single: the caller
///   owns the arriving rule (the layout `effective_metrics` does
///   it; the engine mirrors read the font parts - declared gap,
///   zero occurrences in corpus, campaign and DOCK-ADV);
/// - `atLeast { twips: N }` - `max(0, N - single(prev))` added;
/// - `exact` - no extra at the boundary (declared reading: the
///   rule pins the intra-paragraph step, and the errata measured
///   auto and atLeast only - `exact` has zero occurrences in the
///   corpus; recorded as a declared gap in the T11 report).
pub fn boundary_advance_tw(prev: &LineMetrics, next: &LineMetrics, rule_prev: &LineRule) -> i32 {
    match *rule_prev {
        LineRule::Auto { line } if line < 240 => {
            let (_, d_prev) = auto_box_tw(prev.single_tw, line);
            round_twips(d_prev as f64 / 20.0 + next.ascent_pt)
        }
        LineRule::Auto { line } => {
            let natural = round_twips(prev.descent_pt + next.ascent_pt);
            // L-BLANKLEAD: the blanks inside the line count here only.
            let single = prev.single_tw.max(prev.blank_single_tw);
            natural + auto_multiple_extra_tw(single, line)
        }
        LineRule::AtLeast { twips } => {
            let natural = round_twips(prev.descent_pt + next.ascent_pt);
            let box_tw = if prev.single_tw == 0 {
                round_twips(prev.ascent_pt + prev.descent_pt)
            } else {
                prev.single_tw
            };
            natural + (twips - box_tw).max(0)
        }
        LineRule::Exact { .. } => round_twips(prev.descent_pt + next.ascent_pt),
    }
}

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

/// The vertical step between the line `prev` and the line that arrives
/// `next` (I-05). The natural term uses the descent of the line above
/// and the **ascent of the arriving line** (R-02 D4); `extra` follows
/// the paragraph's `LineRule` and is always computed on the arriving
/// line.
///
/// - `auto { line: L }` - `trunc((L - 240) / 240 * single(next))`
///   added to the natural step (240 = single spacing);
/// - `atLeast { twips: N }` - `max(0, N - single(next))` added: a
///   smaller N leaves the natural step (D7);
/// - `exact { twips: N }` - the step is N, the extra may be negative,
///   no clamp (D8).
pub fn line_advance_tw(prev: &LineMetrics, next: &LineMetrics, rule: &LineRule) -> i32 {
    let natural = round_twips(prev.descent_pt + next.ascent_pt);
    match *rule {
        LineRule::Auto { line } => {
            let ratio = (line - 240) as f64 / 240.0;
            natural + (ratio * next.single_tw as f64).trunc() as i32
        }
        LineRule::AtLeast { twips } => natural + (twips - next.single_tw).max(0),
        LineRule::Exact { twips } => twips,
    }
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
/// - `auto { line: L }` - `trunc((L - 240) / 240 * single(prev))`
///   added to the natural step;
/// - `atLeast { twips: N }` - `max(0, N - single(prev))` added;
/// - `exact` - no extra at the boundary (declared reading: the
///   rule pins the intra-paragraph step, and the errata measured
///   auto and atLeast only - `exact` has zero occurrences in the
///   corpus; recorded as a declared gap in the T11 report).
pub fn boundary_advance_tw(prev: &LineMetrics, next: &LineMetrics, rule_prev: &LineRule) -> i32 {
    let natural = round_twips(prev.descent_pt + next.ascent_pt);
    match *rule_prev {
        LineRule::Auto { line } => {
            let ratio = (line - 240) as f64 / 240.0;
            natural + (ratio * prev.single_tw as f64).trunc() as i32
        }
        LineRule::AtLeast { twips } => natural + (twips - prev.single_tw).max(0),
        LineRule::Exact { .. } => natural,
    }
}

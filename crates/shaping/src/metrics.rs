// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The line advance (I-05, R-02 par. 4.3-4.7): the vertical step in
//! twips between two consecutive lines of the same paragraph.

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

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

//! L1 tests of the paragraph-boundary advance (task T11, I-05
//! amendment of 11 Nov 2026, rule R-04 section 4.1 errata): the
//! vertical step in twips between the LAST line of one paragraph and
//! the FIRST line of the next - the font-metric part only, the
//! spacing (`max(after, before)`) and the bottom border are layout
//! concerns and add on top of this value.
//!
//! The law (probe5b, 15/15 boundaries exact): the natural term uses
//! the descent of the departing line and the ascent of the arriving
//! line; the rule extra is the departing paragraph's, computed on
//! the single of its own last line (NOT the arriving line's single -
//! the corpus body never distinguishes them, mixed 26<->11 pt
//! transitions do, Q02->Q03 vs Q03->Q04).
//!
//! Hermetic: literal `LineMetrics`, no faces, no I/O. Fast lane.

use shaping::{LineMetrics, LineRule, boundary_advance_tw};

/// A 10 pt ascent / 5 pt descent line (200/100 twips).
fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 300,
        blank_single_tw: 0,
    }
}

#[test]
fn natural_term_is_departing_descent_plus_arriving_ascent() {
    // R-02 D4 through the boundary: the natural step keeps the
    // descent of the line above and the ascent of the line that
    // arrives. round_twips((5.0 + 20.0) pt) = 500.
    let prev = body();
    let next = LineMetrics {
        ascent_pt: 20.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 6.0,
        single_tw: 400,
        blank_single_tw: 0,
    };
    assert_eq!(
        boundary_advance_tw(&prev, &next, &LineRule::Auto { line: 240 }),
        500
    );
}

#[test]
fn auto_extra_is_the_departing_single_not_the_arriving_one() {
    // The errata discriminator (probe5b Q02->Q03 / Q03->Q04): the
    // extra at the boundary belongs to the departing paragraph and
    // is computed on ITS last line's single. Here the departing
    // single is 240 (extra trunc(0.15 x 240) = 36); the arriving
    // single is 480 (which would give 72 and is rejected).
    let prev = LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 240,
        blank_single_tw: 0,
    };
    let next = LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 480,
        blank_single_tw: 0,
    };
    assert_eq!(
        boundary_advance_tw(&prev, &next, &LineRule::Auto { line: 276 }),
        300 + 36
    );
}

#[test]
fn single_rule_adds_no_extra_at_the_boundary() {
    assert_eq!(
        boundary_advance_tw(&body(), &body(), &LineRule::Auto { line: 240 }),
        300
    );
}

#[test]
fn at_least_extra_is_the_slack_of_the_departing_single() {
    // R-02 D7 through the boundary: a larger minimum adds the slack
    // on the departing single, a smaller one leaves the natural
    // step.
    assert_eq!(
        boundary_advance_tw(&body(), &body(), &LineRule::AtLeast { twips: 400 }),
        300 + 100
    );
    assert_eq!(
        boundary_advance_tw(&body(), &body(), &LineRule::AtLeast { twips: 200 }),
        300
    );
}

#[test]
fn exact_rule_contributes_no_extra_at_the_boundary() {
    // Declared reading (R-04 section 4.1 errata measures auto and
    // atLeast only; `exact` has zero occurrences in the corpus): the
    // exact rule pins the intra-paragraph step, at the boundary the
    // natural term stands and the spacing adds on top. Recorded as a
    // declared gap in the T11 report.
    assert_eq!(
        boundary_advance_tw(&body(), &body(), &LineRule::Exact { twips: 500 }),
        300
    );
}

#[test]
fn an_inner_blank_leads_the_next_paragraph() {
    // L-BLANKLEAD (`sonda211.py`, `sonda212.py`): the proportional part
    // after the last line reads its tallest blank too, not the steps
    // inside the paragraph, nor a rule of one line or less.
    let last = LineMetrics {
        blank_single_tw: 400,
        ..body()
    };
    let boundary = |line| boundary_advance_tw(&last, &body(), &LineRule::Auto { line });
    let plain = |line| boundary_advance_tw(&body(), &body(), &LineRule::Auto { line });
    assert_eq!(boundary(360), 300 + 200);
    assert_eq!(boundary(240), plain(240));
    assert_eq!(boundary(200), plain(200));
    let rule = LineRule::Auto { line: 360 };
    assert_eq!(
        shaping::line_advance_tw(&body(), &last, &rule),
        shaping::line_advance_tw(&body(), &body(), &rule)
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Law measured on LibreOffice 26.2.6.3 (Arial 12 pt, single 276 tw):
// the extra of `auto` L >= 240 is floor(single * pct / 100) - single,
// pct = round-half-up(L * 100 / 240).
use shaping::{LineMetrics, LineRule, line_advance_tw};

fn metrics(single_tw: i32) -> LineMetrics {
    LineMetrics {
        ascent_pt: 0.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 0.0,
        single_tw,
        blank_single_tw: 0,
    }
}

#[test]
fn auto_259_steps_like_libreoffice() {
    let p = metrics(276);
    let n = metrics(276);
    let base = line_advance_tw(&p, &n, &LineRule::Auto { line: 240 });
    assert_eq!(
        line_advance_tw(&p, &n, &LineRule::Auto { line: 259 }) - base,
        22
    );
}

#[test]
fn auto_243_and_330_follow_the_half_up_percentage() {
    let p = metrics(276);
    let n = metrics(276);
    let base = line_advance_tw(&p, &n, &LineRule::Auto { line: 240 });
    assert_eq!(
        line_advance_tw(&p, &n, &LineRule::Auto { line: 243 }) - base,
        2
    );
    assert_eq!(
        line_advance_tw(&p, &n, &LineRule::Auto { line: 330 }) - base,
        104
    );
}

#[test]
fn auto_270_is_the_half_tie_rounded_up() {
    let p = metrics(276);
    let n = metrics(276);
    let base = line_advance_tw(&p, &n, &LineRule::Auto { line: 240 });
    assert_eq!(
        line_advance_tw(&p, &n, &LineRule::Auto { line: 270 }) - base,
        35
    );
}

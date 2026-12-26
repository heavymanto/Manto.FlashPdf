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

//! L1 suite of the line breaker (task T10, interface I-05, rule
//! R-03): hermetic fixtures — an in-memory TrueType face where every
//! character advances a known width — so every opportunity and
//! threshold below is arithmetic, not typography.
//!
//! Fast lane: no corpus, no bench, no I/O beyond the in-memory font
//! bytes. The L2 golden gate lives in `golden_lines.rs` behind the
//! `bench` feature.

mod support;

use fonts::FontFace;
use shaping::{BreakKind, K_HYPHEN_DIVISION, Line, ShapeRun, Shaper};
use support::{FaceSpec, face};

/// Body size of every shaped run unless a test says otherwise.
const SIZE: f64 = 10.0;

/// A face where every character of `text` advances `units` font
/// units (upem 1000, so 100 units = 1 pt at `SIZE`).
fn uniform_face(text: &str, units: u16) -> FontFace {
    let mut spec = FaceSpec::new();
    for character in text.chars() {
        spec = spec.with_glyph(character, units);
    }
    face(&spec)
}

/// One run of `text`, every character 1 pt wide, broken on a thread
/// of `width_pt` points.
fn break_uniform(text: &str, width_pt: f64) -> Vec<Line> {
    let runs = vec![ShapeRun {
        text: text.to_string(),
        face: uniform_face(text, 100),
        size_pt: SIZE,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }];
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    shaped.break_lines(width_pt)
}

/// The comparable projection of a line list: text and break kind.
fn projection(lines: &[Line]) -> Vec<(String, BreakKind)> {
    lines
        .iter()
        .map(|line| (line.text.clone(), line.break_kind))
        .collect()
}

#[test]
fn space_breaks_close_on_the_rightmost_opportunity_that_fits() {
    // "aaa bbb" is 7 pt (the inner space counts); "aaa bbb ccc"
    // would be 11. The rightmost fitting opportunity wins (D2).
    let lines = break_uniform("aaa bbb ccc", 7.0);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "aaa bbb");
    assert_eq!(lines[0].break_kind, BreakKind::Space);
    assert_eq!(lines[0].width_pt, 7.0);
    assert_eq!(lines[1].text, "ccc");
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);
}

#[test]
fn hyphen_division_is_used_within_the_threshold() {
    // R-03 par. 4.3/4.5, the par. 8 transition rebuilt with a
    // programmable face: piece "aaaa-" is 5 pt, the first letter
    // run of the rest ("bb") is 2 pt, c = K x SIZE. The division
    // is eligible iff slack <= run + c (D3, D5).
    let tail = "d".repeat(24);
    let text = format!("aaaa-bb.cc{tail}");
    let threshold = 5.0 + 2.0 + K_HYPHEN_DIVISION * SIZE;
    let lines = break_uniform(&text, threshold - 0.5);
    assert_eq!(lines[0].text, "aaaa-");
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
}

#[test]
fn hyphen_division_beyond_the_threshold_falls_back_to_emergency_cut() {
    // The other side of the R-03 par. 8 transition: slack above
    // run + c makes the division ineligible, there is no
    // opportunity to the left, so the word is cut at the last
    // character that fits (D4) - exactly the golden behaviour of
    // the W = 110 reference case.
    let tail = "d".repeat(24);
    let text = format!("aaaa-bb.cc{tail}");
    let threshold = 5.0 + 2.0 + K_HYPHEN_DIVISION * SIZE;
    let lines = break_uniform(&text, threshold + 0.5);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, format!("aaaa-bb.cc{}", "d".repeat(16)));
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
    assert_eq!(lines[1].text, "d".repeat(8));
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);
}

#[test]
fn hyphen_division_takes_the_rightmost_hyphen() {
    // probe5 V5: with two hyphens the greedy picks the rightmost
    // one whose piece fits ("aa-bb-" is 6 pt, "aa-bb-cc" is 8).
    let lines = break_uniform("aa-bb-cc", 6.5);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "aa-bb-");
    assert_eq!(lines[0].break_kind, BreakKind::HyphenDivision);
    assert_eq!(lines[1].text, "cc");
}

#[test]
fn nbsp_is_never_a_break_opportunity() {
    // R-03 par. 4.6: U+00A0 is not an opportunity; in overflow the
    // word is cut mid-way and the NBSP is not lost. The thread is
    // 4.0 so the emergency cut lands after the 'b' - at the last
    // glyph that fits (par. 4.4); the RED said 3.0, which cuts at
    // "aa\u{a0}" (GREEN amendment: the expected text was 4 pt wide).
    let lines = break_uniform("aa\u{a0}bb", 4.0);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "aa\u{a0}b");
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
    assert_eq!(lines[1].text, "b");
}

/// T31t (the 07725 garbage-box law, measured on the golden master):
/// LibreOffice breaks MID-TOKEN after `!` and `?` - the parametric
/// probe (`TMP\t31\t7725\punct_probe.py`) shows the chain
/// `aaaa!bbbb!...` breaking after the rightmost `!` that fits, the
/// mark staying on the line; `?` behaves the same. The corpus and
/// the campaign carry ZERO mid-token `!`/`?` (the census
/// `punct_census.py`) - the extension is structurally immune; the
/// `:` and `;` cases are measured too but deferred (43+12 corpus
/// instances, declared lacuna).
#[test]
fn exclamation_and_question_offer_mid_token_breaks() {
    // The thread fits 11 pt: the emergency cut would land at
    // "aaaa!bbbb!c" (11 glyphs); the rightmost `!` opportunity
    // breaks earlier, the mark riding the line.
    let lines = break_uniform("aaaa!bbbb!cccc", 11.5);
    assert_eq!(lines.len(), 2, "one break");
    assert_eq!(lines[0].text, "aaaa!bbbb!");
    assert_eq!(lines[0].break_kind, BreakKind::Punctuation);
    assert_eq!(lines[0].width_pt, 10.0);
    assert_eq!(lines[1].text, "cccc");
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);

    let lines = break_uniform("aaaa?bbbb?cccc", 11.5);
    assert_eq!(lines[0].text, "aaaa?bbbb?");
    assert_eq!(lines[0].break_kind, BreakKind::Punctuation);
}

/// N2-7a (the campaign DOCX-NEW2 residual, `TMP\docx-new2\verbale-n2-7.md`,
/// fixed-geometry matrix evidence - no LibreOffice source read):
/// `:` and `;` are NEVER mid-token break opportunities. LibreOffice
/// prefers the EMERGENCY CUT over a colon break in every measured
/// context (table cells at a known thread, body paragraphs, both
/// fonts), and the golden audits show zero mid-token colon breaks
/// (07725, 27 pages: `[tab:llm_browser_tools_model]` stays whole
/// where we used to split it). The T31t-bis twins law was an
/// artifact of the minimal-docx parametric probe (the same lesson
/// as N2-6); this abrogates it.
#[test]
fn colon_and_semicolon_are_never_mid_token_breaks() {
    // The thread fits 11 glyphs: no colon opportunity exists, so the
    // word overflows and the emergency cut lands at the last glyph
    // that fits (R-03 par. 4.4) - not at the colon.
    let lines = break_uniform("aaaa:bbbb:cccc", 11.5);
    assert_eq!(lines.len(), 2, "one break");
    assert_eq!(lines[0].text, "aaaa:bbbb:c");
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
    assert_eq!(lines[1].text, "ccc");
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);

    let lines = break_uniform("aaaa;bbbb;cccc", 11.5);
    assert_eq!(lines[0].text, "aaaa;bbbb;c");
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
}

/// The punctuation break needs no division threshold (it is not a
/// hyphen split): even a 40-glyph tail after the `!` breaks there,
/// where a hyphen division would be rejected by the slack rule.
#[test]
fn the_punctuation_break_has_no_threshold() {
    let tail = "d".repeat(40);
    let text = format!("aaaa!bbbb{tail}");
    let lines = break_uniform(&text, 11.5);
    assert_eq!(lines[0].text, "aaaa!");
    assert_eq!(lines[0].break_kind, BreakKind::Punctuation);
    assert!(lines.len() > 1, "the tail fills more lines");
    assert!(
        lines[1].text.starts_with("bbbb"),
        "the tail starts after the mark: {}",
        lines[1].text
    );
}

#[test]
fn dot_is_never_a_break_opportunity() {
    // R-03 par. 4.1: the dot never breaks inside a word (the slash
    // arm of the old test moves to its own N2-7a laws below).
    let lines = break_uniform("aa.bb/cc", 4.0);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "aa.b");
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
    assert_eq!(lines[1].text, "b/cc");
}

/// N2-7a (errata of the R-03 par. 4.1 S series): the slash IS a
/// mid-token break opportunity - LibreOffice breaks after `/` in
/// table cells and body paragraphs, in both measured fonts (the
/// fixed-geometry matrix families S and the verbatim `dc` row; the
/// old "never" came from the minimal-docx probe methodology).
/// The mark rides the line like the other punctuation breaks.
#[test]
fn slash_is_a_break_opportunity() {
    // The thread fits the piece `aaaa/` plus one character of the
    // remainder (the one-char law below), so the slash break wins
    // over the emergency cut.
    let lines = break_uniform("aaaa/bbbb", 6.5);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "aaaa/");
    assert_eq!(lines[0].break_kind, BreakKind::Punctuation);
    assert_eq!(lines[1].text, "bbbb");
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);
}

/// N2-7a (the last-resort law, `TMP\docx-new2\verbale-n2-7.md`, the
/// leg-06/08 legal paragraphs and the 07725 golden p1 pandoc block):
/// a punctuation division NEVER competes with a fitting SPACE break.
/// LibreOffice moves the whole `www.normattiva-esempio.it` token
/// to the next line when a space break fits, and takes the mark only
/// when the line holds the token alone (the matrix cells, the E1
/// probes, the verbatim namespace rows). The hyphen divisions are
/// not last-resort (the T4 probe: `aaaaa-` divides with spaces
/// around, R-03 governs them).
#[test]
fn slash_never_competes_with_a_fitting_space_break() {
    // The space after "ww" fits easily, so the slash division is
    // ineligible however much slack it has - the line closes at the
    // space and the whole token moves down.
    let tail = "d".repeat(40);
    let text = format!("ww aa/bb.cc{tail}");
    let lines = break_uniform(&text, 30.0);
    assert_eq!(lines[0].text, "ww");
    assert_eq!(lines[0].break_kind, BreakKind::Space);
}

/// N2-7a (the last-resort law, the other side): when NO space break
/// fits - the token opens the line and overflows it - the slash
/// division is back in play even with words following the token.
#[test]
fn slash_break_stands_when_no_space_fits() {
    // The token `aaaa/bbbb` opens the line and overflows the 6.5 pt
    // thread; the space before "cccc" does not fit, so the slash is
    // the last resort (and the one-char law passes: `aaaa/` + `b`).
    let lines = break_uniform("aaaa/bbbb cccc", 6.5);
    assert_eq!(lines[0].text, "aaaa/");
    assert_eq!(lines[0].break_kind, BreakKind::Punctuation);
}

/// N2-7a (the last-resort law on the `!` mark, the golden p1 shape):
/// the pandoc block of 07725 keeps `colframe=cyan!75!black,` whole
/// on the next line because the space break before it fits - the
/// mark never competes with the space.
///
/// ERRATA (L-EMERGCUT-SLASH, G3 batch 15): the original assertion
/// had the LANDED line divide at `aaaa!` - the N2-7a reading of
/// "the mark is the last resort when no space fits" conflated the
/// landed line with the home line. The regime machine measures
/// otherwise: a word MOVED by a space break is ATOMIC on the line
/// it lands on (char-fill, refusals up to 0.945 of the thread -
/// probes P2/D3L2/L133-23 of `TMP\g3\emergcut\verbale.md`), and
/// only the char-fill continuation re-arms the division. The
/// line-1 assertion stands: the 5-character piece is refused by
/// the PREFIX gate and the line closes at the space.
#[test]
fn bang_never_competes_with_a_fitting_space_break() {
    // The space after "ww" fits the 8.5 pt thread, so the `!`
    // division is ineligible and the line closes at the space.
    let lines = break_uniform("ww aaaa!bbbb", 8.5);
    assert_eq!(lines[0].text, "ww");
    assert_eq!(lines[0].break_kind, BreakKind::Space);
    // The landed remainder is ATOMIC: the char-fill crosses the
    // mark ("aaaa!bbb", 8 glyphs) instead of dividing at it.
    assert_eq!(lines[1].text, "aaaa!bbb");
    assert_eq!(lines[1].break_kind, BreakKind::EmergencyCut);
    assert_eq!(lines[2].text, "b");
    assert_eq!(lines[2].break_kind, BreakKind::ParagraphEnd);
}

/// N2-7a (the one-char law, L-ONECHAR): a punctuation break whose
/// piece fits is ELIGIBLE only when at least one character of the
/// remainder fits beyond the piece - the break never sits on the
/// overflow frontier. Measured on the fixed-geometry matrix (family
/// W: slack below one `i` refused, family V: slack above the first
/// remainder character taken) and on the verbatim `dc` row
/// (`.../elements/` refused because the following `1` does not
/// fit; LibreOffice retreats to `.../dc/`).
#[test]
fn slash_one_char_ineligibility_retreats_left() {
    // The rightmost slash piece `aa/bb/` (6 pt) fits a 6.5 pt
    // thread but leaves no room for the following `c` - ineligible.
    // The next opportunity left (`aa/`, 3 pt plus one `b`) is
    // eligible, so the line closes there.
    let lines = break_uniform("aa/bb/cc", 6.5);
    assert!(lines.len() >= 2, "at least one break");
    assert_eq!(lines[0].text, "aa/");
    assert_eq!(lines[0].break_kind, BreakKind::Punctuation);
}

#[test]
fn emergency_cut_leaves_a_single_character_on_the_next_line() {
    // R-03 par. 4.4: no minimum width for the remainder - one
    // character below is fine.
    let lines = break_uniform("aaaaaa", 5.0);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "aaaaa");
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
    assert_eq!(lines[1].text, "a");
    assert_eq!(lines[1].break_kind, BreakKind::ParagraphEnd);
}

#[test]
fn emergency_cut_degenerates_to_one_glyph_lines_below_one_glyph() {
    // I-05: a thread thinner than the first glyph degenerates into
    // one-glyph lines - a line always has at least one glyph.
    let lines = break_uniform("aaa", 0.5);
    assert_eq!(projection(&lines).len(), 3);
    for line in &lines {
        assert!(!line.text.is_empty(), "no line may be empty");
        assert_eq!(line.text, "a");
    }
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
    assert_eq!(lines[1].break_kind, BreakKind::EmergencyCut);
    assert_eq!(lines[2].break_kind, BreakKind::ParagraphEnd);
}

#[test]
fn a_huge_thread_yields_one_paragraph_end_line() {
    let lines = break_uniform("aaa bbb", 1000.0);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text, "aaa bbb");
    assert_eq!(lines[0].break_kind, BreakKind::ParagraphEnd);
}

#[test]
fn breaking_is_deterministic() {
    // I-05: same runs and thread, same lines, glyph for glyph.
    let text = "aaa bbb ccc dd-ee ff";
    let first = break_uniform(text, 7.3);
    let second = break_uniform(text, 7.3);
    assert_eq!(projection(&first), projection(&second));
}

#[test]
fn lines_recompose_the_paragraph_text() {
    // I-05 conservation: joining the line texts - a space after
    // every space break, nothing after a hyphen division or an
    // emergency cut - rebuilds the paragraph, NBSP included.
    let text = "one-two three\u{a0}four five";
    let lines = break_uniform(text, 11.3);
    let mut rebuilt = String::new();
    for (index, line) in lines.iter().enumerate() {
        rebuilt.push_str(&line.text);
        if index + 1 < lines.len() && line.break_kind == BreakKind::Space {
            rebuilt.push(' ');
        }
    }
    assert_eq!(rebuilt, text);
}

#[test]
fn full_text_returns_the_runs_in_order() {
    let text = "ab\u{a0}cd";
    let face = uniform_face(text, 100);
    let runs = vec![
        ShapeRun {
            text: "ab".to_string(),
            face: face.clone(),
            size_pt: SIZE,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        },
        ShapeRun {
            text: "\u{a0}cd".to_string(),
            face,
            size_pt: SIZE,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        },
    ];
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    assert_eq!(shaped.full_text(), "ab\u{a0}cd");
}

#[test]
fn empty_runs_are_transparent_to_the_line_law() {
    // Plan rule 8 (the empty edge case) and I-05 principle 2: a run
    // with no text contributes no glyphs, no metrics and no width -
    // breaking the same paragraph with and without an empty run
    // between two real runs must produce the very same lines. The
    // two real runs carry different sizes so a misattributed
    // RunInfo index would show in the line metrics.
    let text = "aaaabbbb";
    let face = uniform_face(text, 100);
    let with_empty = vec![
        ShapeRun {
            text: "aaaa".to_string(),
            face: face.clone(),
            size_pt: 20.0,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        },
        ShapeRun {
            text: String::new(),
            face: face.clone(),
            size_pt: SIZE,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        },
        ShapeRun {
            text: "bbbb".to_string(),
            face: face.clone(),
            size_pt: SIZE,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        },
    ];
    let control = vec![
        ShapeRun {
            text: "aaaa".to_string(),
            face: face.clone(),
            size_pt: 20.0,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        },
        ShapeRun {
            text: "bbbb".to_string(),
            face,
            size_pt: SIZE,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        },
    ];
    let broken_with = Shaper::new()
        .shape(&with_empty)
        .expect("shaping must succeed")
        .break_lines(100.0);
    let broken_without = Shaper::new()
        .shape(&control)
        .expect("shaping must succeed")
        .break_lines(100.0);

    assert_eq!(broken_with.len(), broken_without.len());
    for (with, without) in broken_with.iter().zip(&broken_without) {
        assert_eq!(with.text, without.text);
        assert_eq!(with.width_pt, without.width_pt);
        assert_eq!(with.break_kind, without.break_kind);
        assert_eq!(with.metrics, without.metrics);
    }
    assert_eq!(broken_with[0].text, text);
}

/// One run of `text`, every character 1 pt wide, the FIRST line
/// broken on `first_width_pt` and the following lines on
/// `rest_width_pt` (T18a: a paragraph's first line can own its own
/// thread, R-05 par. 4.3 - the hanging zone widens it, a `firstLine`
/// narrows it).
fn break_uniform_with(text: &str, first_width_pt: f64, rest_width_pt: f64) -> Vec<Line> {
    let runs = vec![ShapeRun {
        text: text.to_string(),
        face: uniform_face(text, 100),
        size_pt: SIZE,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }];
    let shaped = Shaper::new().shape(&runs).expect("shaping must succeed");
    shaped.break_lines_with(first_width_pt, rest_width_pt)
}

#[test]
fn first_line_breaks_against_its_own_wider_thread() {
    // T18a (the hanging side): the first line owns a wider thread.
    // "aaa bbb ccc ddd" with first 7 / rest 3: line 0 takes
    // "aaa bbb" (7 pt), the remainder breaks at 3 pt per line.
    let lines = break_uniform_with("aaa bbb ccc ddd", 7.0, 3.0);
    assert_eq!(
        projection(&lines),
        vec![
            ("aaa bbb".to_string(), BreakKind::Space),
            ("ccc".to_string(), BreakKind::Space),
            ("ddd".to_string(), BreakKind::ParagraphEnd),
        ]
    );
}

#[test]
fn first_line_breaks_against_its_own_narrower_thread() {
    // T18a (the firstLine side): a narrower first thread. First 3 /
    // rest 7: line 0 "aaa", then "bbb ccc" (7 pt) and "ddd".
    let lines = break_uniform_with("aaa bbb ccc ddd", 3.0, 7.0);
    assert_eq!(
        projection(&lines),
        vec![
            ("aaa".to_string(), BreakKind::Space),
            ("bbb ccc".to_string(), BreakKind::Space),
            ("ddd".to_string(), BreakKind::ParagraphEnd),
        ]
    );
}

#[test]
fn equal_widths_match_break_lines() {
    // I-05 amendment, invariance: `break_lines_with(w, w)` is
    // `break_lines(w)` - the frozen L2 golden and the L3 gates do
    // not move for paragraphs without first-line geometry.
    let text = "aaa bbb ccc dd-ee ff";
    assert_eq!(
        projection(&break_uniform_with(text, 7.3, 7.3)),
        projection(&break_uniform(text, 7.3))
    );
}

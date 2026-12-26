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

//! L1 suite of L-EMERGCUT-SLASH (G3 batch 15, verbale
//! `TMP\g3\emergcut\verbale.md`): the mid-token punctuation break
//! regime machine, hermetic fixtures — an in-memory TrueType face
//! where every character advances 1 pt, so every threshold below is
//! arithmetic, not typography.
//!
//! The law (measured black-box on LibreOffice 26.2.6.3, 13 probe
//! rounds on mutations of the real L1-017): the break after `/`,
//! `!` and `?` obeys a per-line regime decided by the word's
//! position and history:
//!
//! - HOME (the word opens the line, or the line continues a
//!   char-filled word): no further gate, the rightmost fitting
//!   opportunity wins — it may beat a fitting space break;
//! - PREFIX (the line already has content before the word): the
//!   break is eligible only when the word-piece counts at least
//!   `K_PUNCT_PREFIX_CHARS` characters (the 65/66 razor, in
//!   CHARACTERS — a 43-char piece of wide glyphs is refused, a
//!   71-char piece of narrow ones is taken), otherwise the word
//!   moves whole to the next line;
//! - LANDED (the word opens the line because a space break moved
//!   it there): the SAME character gate as PREFIX (the golden
//!   L4-093: a moved 82-character URL piece divides at the last
//!   slash; below the gate the landed line char-fills), and the
//!   char-fill continuation re-arms the HOME regime (Ccont45: a
//!   47-character piece taken on a continuation line).
//!
//! Fast lane: no corpus, no bench, no I/O beyond the in-memory font
//! bytes.

mod support;

use shaping::{BreakKind, Line, ShapeRun, Shaper};
use support::{FaceSpec, face};

/// Body size of every shaped run (the probe face advances 1 pt per
/// character at this size).
const SIZE: f64 = 10.0;

/// A face where every character of `text` advances 1 pt.
fn uniform_face(text: &str) -> fonts::FontFace {
    let mut spec = FaceSpec::new();
    for character in text.chars() {
        spec = spec.with_glyph(character, 100);
    }
    face(&spec)
}

/// One run of `text`, every character 1 pt wide, broken on a thread
/// of `width_pt` points.
fn break_uniform(text: &str, width_pt: f64) -> Vec<Line> {
    let runs = vec![ShapeRun {
        text: text.to_string(),
        face: uniform_face(text),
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

/// L-EMERGCUT-SLASH, the L1-017 core: a word whose mid-token `/`
/// piece counts less than `K_PUNCT_PREFIX_CHARS` characters does
/// NOT divide the line it overflows — the space break before it
/// wins (PREFIX regime), the word lands on the next line and the
/// gate refuses the division there too (LANDED reads the same
/// character count): char-fill, no slash break.
///
/// The probe geometry mirrors the real portator: the golden fills
/// the landed line to the filo ('https://…Unified_Navigati' at
/// 534.2 of a 540 filo) where the old law broke at the last '/'
/// ('…175885339/' at 259.8).
#[test]
fn prefix_short_piece_moves_the_word_and_lands_atomic() {
    // "M " + "aaaa/" + 10 x "d": the slash piece "M aaaa/" (7 pt)
    // fits the 12 pt thread with room for one character, but the
    // word-piece "aaaa/" counts 5 characters - the PREFIX gate
    // refuses, the line closes at the space after "M".
    let text = format!("M aaaa/{}", "d".repeat(10));
    let lines = break_uniform(&text, 12.0);
    let got = projection(&lines);
    assert_eq!(
        got[0],
        ("M".to_string(), BreakKind::Space),
        "the PREFIX gate refuses the short piece"
    );
    // The landed line reads the same gate: the char-fill crosses
    // the slash (12 glyphs: "aaaa/" + 7 d) instead of breaking.
    assert_eq!(
        got[1],
        (format!("aaaa/{}", "d".repeat(7)), BreakKind::EmergencyCut),
        "the landed word char-fills below the gate"
    );
    assert_eq!(got[2], ("ddd".to_string(), BreakKind::ParagraphEnd));
    assert_eq!(got.len(), 3, "the whole projection: {got:?}");
}

/// L-EMERGCUT-SLASH, the 65/66 razor's high side: a word-piece of
/// exactly `K_PUNCT_PREFIX_CHARS` characters IS eligible — and an
/// eligible punctuation break BEATS a fitting space break (the
/// abrogated N2-7a last-resort law: probe Q2, the line closed at
/// the slash with the marker riding it).
#[test]
fn prefix_66_char_piece_beats_the_fitting_space() {
    // "M " + 65 x "a" + "/" + 20 x "b": the piece "M a…a/" is 68 pt
    // on a 70 pt thread, one character of room beyond it; the
    // space after "M" also fits. The word-piece counts 66
    // characters: the break is eligible and rightmost - the line
    // closes at the slash, not at the space.
    let text = format!("M {}/{}", "a".repeat(65), "b".repeat(20));
    let lines = break_uniform(&text, 70.0);
    let got = projection(&lines);
    assert_eq!(
        got[0],
        (format!("M {}/", "a".repeat(65)), BreakKind::Punctuation),
        "the 66-char piece takes the mark over the fitting space"
    );
    assert_eq!(got[1], ("b".repeat(20), BreakKind::ParagraphEnd));
    assert_eq!(got.len(), 2);
}

/// L-EMERGCUT-SLASH, the razor's low side (the B1/C7 razor,
/// identical-marker probes P468-64/65): a word-piece one character
/// shorter moves the whole word - the gate is a character count,
/// not a width (the 43-char wide-glyph piece of Pw42 is refused,
/// the 71-char narrow one of Pi70 is taken).
#[test]
fn prefix_65_char_piece_moves_the_word() {
    let text = format!("M {}/{}", "a".repeat(64), "b".repeat(20));
    let lines = break_uniform(&text, 70.0);
    let got = projection(&lines);
    assert_eq!(
        got[0],
        ("M".to_string(), BreakKind::Space),
        "one character short of the gate, the word moves"
    );
    // The landed remainder is atomic: char-fill, not the slash.
    let landed = &got[1];
    assert_eq!(
        landed.1,
        BreakKind::EmergencyCut,
        "the landed line char-fills: {landed:?}"
    );
}

/// L-EMERGCUT-SLASH, the LANDED regime reads the same 66-character
/// gate as PREFIX (errata of the first reading - the atomicity was
/// an artifact of probe tokens whose pieces never reached the gate:
/// every measured landed refusal counted 57 characters or less).
/// The golden L4-093 supplies the missing point: its moved URLs
/// ('…attachment_data/file/551130/' + 'List_of_…pdf', three
/// occurrences) DIVIDE on the landed line at the last slash - an
/// 82-character word-piece, above the gate.
#[test]
fn landed_word_divides_when_the_piece_reaches_the_gate() {
    // "M " + 70 x "a" + "/" + 60 x "b" on a 72.5 pt thread: the
    // 71-character piece with its prefix (73 pt) does not fit the
    // line the word overflows, so the space break moves it; the
    // LANDED line then breaks at the slash - the piece (71
    // characters, 71 pt) passes the gate and fits with one
    // character of room (72 <= 72.5).
    let text = format!("M {}/{}", "a".repeat(70), "b".repeat(60));
    let lines = break_uniform(&text, 72.5);
    let got = projection(&lines);
    assert_eq!(
        got[0],
        ("M".to_string(), BreakKind::Space),
        "the piece does not fit the layout line, the word moves"
    );
    assert_eq!(
        got[1],
        (format!("{}/", "a".repeat(70)), BreakKind::Punctuation),
        "the landed word divides above the gate: {got:?}"
    );
    assert_eq!(got[2], ("b".repeat(60), BreakKind::ParagraphEnd));
    assert_eq!(got.len(), 3);
}

/// L-EMERGCUT-SLASH, the re-arm (probe MOVED2): the landed word
/// char-fills below the gate on the line it lands on, and the
/// CONTINUATION of that char-fill splits again at the next `/` - the
/// gate never applies to a line that starts mid-word (Ccont45: a
/// 47-character piece taken on a continuation).
#[test]
fn landed_char_fill_rearms_on_continuation() {
    // "M " + "aaa/" + 7 x "b" + "/" + 20 x "c" on an 8 pt thread:
    // line 1 = "M" (the 4-char piece is refused by the PREFIX
    // gate), line 2 = the landed char-fill "aaa/bbbb" (8 glyphs,
    // atomic), line 3 = the continuation "bbb/" - the word spans
    // the line start, the HOME regime has no gate, the slash
    // piece (4 pt) plus one "c" fits.
    let text = format!("M aaa/{}/{}", "b".repeat(7), "c".repeat(20));
    let lines = break_uniform(&text, 8.0);
    let got = projection(&lines);
    assert_eq!(got[0], ("M".to_string(), BreakKind::Space));
    assert_eq!(
        got[1],
        (format!("aaa/{}", "b".repeat(4)), BreakKind::EmergencyCut),
        "the landed word char-fills whole"
    );
    assert_eq!(
        got[2],
        ("bbb/".to_string(), BreakKind::Punctuation),
        "the continuation re-arms the slash: {got:?}"
    );
}

/// L-EMERGCUT-SLASH, the HOME regime has no gate (probe p1 of
/// s13: a token opening the paragraph splits at its only slash
/// however small the piece is - the earlier "home-line fraction
/// gate" chases were whole-fit artifacts, see the verbale's
/// lessons).
#[test]
fn home_line_takes_a_small_piece_without_gates() {
    // "aaaa/" + 40 x "d" opens the paragraph on a 12 pt thread:
    // the 5 pt piece plus one character fits, the word opens the
    // line - the break stands.
    let text = format!("aaaa/{}", "d".repeat(40));
    let lines = break_uniform(&text, 12.0);
    assert_eq!(lines[0].text, "aaaa/");
    assert_eq!(lines[0].break_kind, BreakKind::Punctuation);
}

/// L-EMERGCUT-SLASH, the separators: `\` is never a break
/// opportunity (probe Q6: the char-fill crosses it, matching
/// UAX#14 where the break before a prefix character is never
/// offered after it).
#[test]
fn backslash_is_never_a_break_opportunity() {
    let lines = break_uniform("aaaa\\bbbb", 6.5);
    assert_eq!(lines[0].text, "aaaa\\b");
    assert_eq!(lines[0].break_kind, BreakKind::EmergencyCut);
    assert_eq!(lines[1].text, "bbb");
}

/// L-EMERGCUT-SLASH errata (G3 batch 15, the misura-50 bisect
/// `TMP\g3\m50-bisect\verbale.md`, L5-226 A→D): the PREFIX gate
/// PRESUMES the whole-move fallback — "below the gate the word
/// moves whole" hands the line to the word's preceding space
/// break. When that break does not exist, the gate must not fire:
/// UAX#14 LB13 («× EX», «× SY») prohibits the break BEFORE `?`,
/// `!` and `/` even after a space, so a token OPENING with one of
/// those marks can never move — the punct division is the line's
/// only opportunity and LibreOffice takes the rightmost fitting
/// one ungated.
///
/// The measured portator: L5-226's Courier alignment matrix —
/// `Malawania ` + a 58-character `?`/digit token. The golden
/// breaks at the rightmost transition (`…?0?????????`, 46 chars,
/// ink 64 pt before the filo — a division, not a fill); the
/// gated engine refused every piece (46 < 66) and char-filled to
/// the filo (54 chars), losing the two matrix lines (righe 100 →
/// 92.3, M1_recall 98.94 < 99.5 → class D).
#[test]
fn prefix_gate_needs_the_whole_move_fallback_the_lb13_family() {
    // "M " + "?1??" + 5 x "d" on a 7 pt thread. The space before
    // the token is NOT a break opportunity (LB13 prohibits the
    // break before '?'), so the token cannot move: the punct
    // divisions (after '?'(2) before '1', after '?'(5) before
    // 'd') are the line's only opportunities. The rightmost
    // fitting one wins - "M ?1??" (6 pt, one character of room)
    // closes the line as a division, NOT a char-fill.
    let text = format!("M ?1??{}", "d".repeat(5));
    let lines = break_uniform(&text, 7.0);
    let got = projection(&lines);
    assert_eq!(
        got[0],
        ("M ?1??".to_string(), BreakKind::Punctuation),
        "no whole-move fallback, the below-gate piece divides: {got:?}"
    );
    assert_eq!(got[1], ("d".repeat(5), BreakKind::ParagraphEnd));
    assert_eq!(got.len(), 2, "the whole projection: {got:?}");
}

/// The SY twin of the lb13 family: a token opening with `/`
/// (L4-130's `/api/text-to-charpentier/library` shape) loses its
/// preceding space break the same way («× SY») — the rightmost
/// fitting slash division is taken below the gate.
#[test]
fn prefix_gate_needs_the_fallback_the_slash_opening_token() {
    // "M " + "/a/" + "b" + 5 x "c" on a 7 pt thread: the rightmost
    // division "M /a/" (5 pt, one character of room) beats the
    // leftmost "M /" and the char-fill "M /a/bc".
    let text = format!("M /a/b{}", "c".repeat(5));
    let lines = break_uniform(&text, 7.0);
    let got = projection(&lines);
    assert_eq!(
        got[0],
        ("M /a/".to_string(), BreakKind::Punctuation),
        "the slash-opening token divides at the rightmost mark: {got:?}"
    );
    assert_eq!(
        got[1],
        (format!("b{}", "c".repeat(5)), BreakKind::ParagraphEnd)
    );
    assert_eq!(got.len(), 2, "the whole projection: {got:?}");
}

/// The control of the errata: the SAME shape with a token opening
/// with an ordinary letter keeps the gate — the space break before
/// the word exists («x» does not prohibit it), the whole-move
/// fallback is real and the below-gate word moves (the fix must
/// not un-gate the law's measured PREFIX behavior).
#[test]
fn prefix_breakable_space_keeps_the_gate_the_control() {
    // "M " + "x??" + 5 x "d" on a 7 pt thread: the space before
    // "x??" IS an opportunity, the 3-character piece is below the
    // gate - the word moves whole and the landed line char-fills.
    let text = format!("M x??{}", "d".repeat(5));
    let lines = break_uniform(&text, 7.0);
    let got = projection(&lines);
    assert_eq!(
        got[0],
        ("M".to_string(), BreakKind::Space),
        "a breakable space keeps the PREFIX gate: {got:?}"
    );
    assert_eq!(
        got[1],
        (format!("x??{}", "d".repeat(4)), BreakKind::EmergencyCut),
        "the landed word char-fills below the gate"
    );
    assert_eq!(got[2], ("d".to_string(), BreakKind::ParagraphEnd));
    assert_eq!(got.len(), 3, "the whole projection: {got:?}");
}

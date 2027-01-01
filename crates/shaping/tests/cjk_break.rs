// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Law L-CJKBREAK (R-03): where Chinese and Japanese lines close. The
//! numbers are LibreOffice 26.2.7.3's (`sonda188.py`, `sonda189.py`).

mod support;

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

/// Ten ideographs of 10 pt each open every probe.
const TEN: &str = "一丁七万丈三上下不与";

/// The lines of `text`: ideographs and full-width marks 10 pt wide, the
/// ASCII characters 5 pt.
fn lines(text: &str, width_pt: f64) -> Vec<String> {
    let mut spec = FaceSpec::new();
    for character in text.chars() {
        spec = spec.with_glyph(character, if character.is_ascii() { 500 } else { 1000 });
    }
    let shaped = Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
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
        }])
        .expect("shaping must succeed");
    shaped
        .break_lines(width_pt)
        .iter()
        .map(|line| line.text.clone())
        .collect()
}

/// How many characters the first line takes when `mark` is the first one
/// that does not fit after ten ideographs.
fn first_line(mark: char, rest: &str) -> usize {
    lines(&format!("{TEN}{mark}{rest}"), 106.0)[0]
        .chars()
        .count()
}

#[test]
fn a_line_breaks_between_two_ideographs() {
    assert_eq!(lines(&format!("{TEN}丐丑"), 106.0), [TEN, "丐丑"]);
    // Next to Latin text too: the words stay whole.
    assert_eq!(lines("上下 IAA不与丐丑", 46.0), ["上下 IAA", "不与丐丑"]);
    assert_eq!(lines("上下不IAA与丐", 42.0), ["上下不", "IAA与丐"]);
}

#[test]
fn a_full_stop_or_a_comma_hangs_past_the_margin() {
    for mark in "。、，．".chars() {
        assert_eq!(first_line(mark, "丐丑"), 11, "{mark}");
        assert_eq!(first_line(mark, "あい"), 11, "{mark}");
    }
    // At the end of the paragraph as well.
    assert_eq!(first_line('。', ""), 11);
    // One mark at most.
    assert_eq!(lines(&format!("{TEN}。。丐"), 106.0)[0], &TEN[..27]);
}

#[test]
fn the_other_full_width_marks_hang_in_chinese_only() {
    for mark in "！？：；".chars() {
        assert_eq!(first_line(mark, "丐丑"), 11, "{mark}");
        assert_eq!(first_line(mark, "あい"), 9, "{mark}");
    }
}

#[test]
fn a_closing_mark_takes_an_ideograph_down() {
    for mark in "）」』】〕》〉々".chars() {
        assert_eq!(first_line(mark, "丐丑"), 9, "{mark}");
    }
    // An opening one never closes a line.
    assert_eq!(
        lines(&format!("{}（丐丑", &TEN[..27]), 106.0)[0],
        &TEN[..27]
    );
}

#[test]
fn an_ellipsis_or_a_chinese_percent_sign_may_open_a_line() {
    assert_eq!(first_line('…', "丐丑"), 10);
    assert_eq!(first_line('…', "あい"), 10);
    assert_eq!(first_line('％', "丐丑"), 10);
    assert_eq!(first_line('％', "あい"), 9);
}

#[test]
fn korean_breaks_at_its_spaces() {
    assert_eq!(lines("한국어 문장은", 45.0), ["한국어", "문장은"]);
}

#[test]
fn a_line_breaks_outside_the_curly_quotes() {
    // After a closing quote and before an opening one, never inside.
    let nine = &TEN[..27];
    assert_eq!(
        lines(&format!("{nine}”丐丑"), 106.0),
        [format!("{nine}”"), "丐丑".to_string()]
    );
    assert_eq!(lines(&format!("{TEN}“丐丑”"), 116.0), [TEN, "“丐丑”"]);
    assert_eq!(lines(&format!("{TEN}”丐"), 106.0), [nine, "与”丐"]);
    // Latin words keep theirs.
    assert_eq!(lines("aa bb”cc", 32.0), ["aa", "bb”cc"]);
}

#[test]
fn an_ideograph_keeps_a_fifth_of_an_em_from_a_letter() {
    // L-SCRIPTGAP (R-03, `sonda359.py`, `sonda360.py`): 2 pt on each side of
    // the word at 10 pt. The one after the word leaves with the line.
    assert_eq!(lines("上下IAA不与", 37.0), ["上下IAA", "不与"]);
    assert_eq!(lines("上下IAA不与", 36.9), ["上下", "IAA不", "与"]);
    assert_eq!(lines("上下IAA不与", 49.0), ["上下IAA不", "与"]);
    assert_eq!(lines("上下IAA不与", 48.9), ["上下IAA", "不与"]);
    // Digits and the prolonged sound mark too.
    assert_eq!(lines("ー12", 22.0), ["ー12"]);
    assert_eq!(lines("ー12", 21.9), ["ー", "12"]);
}

#[test]
fn marks_and_spaces_take_no_automatic_space() {
    for text in ["上，IAA", "上(IA)", "上 IAA", "上（IAA", "上ＡＢ"] {
        let natural: f64 = text
            .chars()
            .map(|character| if character.is_ascii() { 5.0 } else { 10.0 })
            .sum();
        assert_eq!(lines(text, natural), [text], "{text}");
    }
}

#[test]
fn enclosed_raised_and_roman_numbers_take_no_automatic_space() {
    // L-SCRIPTGAP (R-03, `sonda670.py`).
    for text in [
        "上①下",
        "上⑳下",
        "上Ⓐ下",
        "上❶下",
        "上Ⅲ下",
        "上ⅷ下",
        "上²下",
    ] {
        assert_eq!(lines(text, 30.0), [text], "{text}");
    }
    assert_eq!(lines("上½下", 30.0), ["上½", "下"]);
}

#[test]
fn a_mark_behind_a_latin_word_does_not_hang() {
    // L-LATINHANG (R-03, `sonda686.py`): nine ideographs and a word of two
    // digits fill the line, 2 pt of script gap included.
    let nine = &TEN[..27];
    for mark in "。、，；".chars() {
        assert_eq!(
            lines(&format!("{nine}13{mark}丐丑"), 106.0)[0],
            nine,
            "{mark}"
        );
    }
    assert_eq!(lines(&format!("{nine}IV，丐丑"), 106.0)[0], nine);
    // A bracket between them changes nothing.
    let eight = &TEN[..24];
    assert_eq!(lines(&format!("{eight}13）。丐"), 106.0)[0], eight);
    assert_eq!(
        lines(&format!("{nine}）。丐"), 106.0)[0],
        format!("{nine}）。")
    );
}

#[test]
fn a_chinese_line_opens_with_no_vertical_colon_nor_middle_dot() {
    for mark in "︰·".chars() {
        let nine = &TEN[..27];
        assert_eq!(lines(&format!("{TEN}{mark}丐丑"), 106.0)[0], nine, "{mark}");
    }
    assert_eq!(first_line('︰', "あい"), 10);
}

#[test]
fn a_line_breaks_inside_a_double_dash() {
    for dash in ["──", "——"] {
        let nine = &TEN[..27];
        let first = &lines(&format!("{nine}{dash}丐丑"), 106.0)[0];
        assert_eq!(first.chars().count(), 10, "{dash}");
    }
    // Between Latin words the dashes stay as they were.
    assert_eq!(lines("aaaa──bb", 32.0).len(), 1 + 1);
}

#[test]
fn a_line_breaks_between_a_word_and_a_full_width_bracket() {
    assert_eq!(lines("上下 VT 19（1979）", 56.0)[0], "上下 VT 19");
    assert_eq!(lines("上下IV（丐）", 36.0)[0], "上下IV");
}

#[test]
fn a_latin_sign_lets_go_of_a_full_width_bracket() {
    // L-SIGNBRACKET (R-03, `sonda703.py`, `sonda704.py`).
    for sign in "~*%#$&+=@\\^_<>".chars() {
        let word = format!("上下IV{sign}");
        assert_eq!(lines(&format!("{word}（丐）"), 42.0)[0], word, "{sign}");
    }
    for sign in "-.,:{}()[]!?;".chars() {
        let text = format!("上下IV{sign}（丐）");
        assert_ne!(lines(&text, 42.0)[0], format!("上下IV{sign}"), "{sign}");
    }
}

#[test]
fn a_vertical_colon_opens_the_line_behind_a_latin_mark() {
    // L-LATINCOLON (R-03, `sonda703.py`): the sign before it belongs to a
    // Latin word or to a number.
    let eight = &TEN[..24];
    for mark in "︰·".chars() {
        let text = format!("{eight}13）{mark}丐丑");
        assert_eq!(lines(&text, 106.0)[0], format!("{eight}13）"), "{mark}");
        let text = format!("{eight}五）{mark}丐丑");
        assert_ne!(lines(&text, 106.0)[0], format!("{eight}五）"), "{mark}");
    }
}

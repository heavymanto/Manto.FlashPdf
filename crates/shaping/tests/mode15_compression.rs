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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the MODE-15 errata of T28x-e (verbale
//! `TMP\g3\mode15\verbale.md`, 9 Dec 2026): the justified-compression
//! budget of a `compatibilityMode >= 15` document is NOT a flat
//! per-space fraction - LibreOffice reads three measured regimes,
//! all penna-exact on the flip curves:
//!
//! 1. **the wide end** (L-WIDEEND): a remainder whose glyphs are wider
//!    than 0.577 em on average closes the paragraph at its natural width.
//!    The dotted L1-001 module is one: it was read as an ellipsis law
//!    of its own until `sonda615.py`;
//! 2. **the paragraph end** (the remainder closes the paragraph as
//!    ONE line - the T30d territory): `squeeze <= 1/4 x
//!    space_advance_sum` (measured 0.25 exact on V-words, 0.244-0.246
//!    on P-A; the 13% razor of the letter 013749590 stays inside);
//! 3. **mid-paragraph** (a space break followed by more text):
//!    `squeeze <= min(1/4 x space_advance_sum, 1/2 x stretch)` where
//!    the stretch is the filo minus the natural width of the piece
//!    WITHOUT its last word (the alternative line the wrap would
//!    produce). The real letter's critical line (squeeze 4.39,
//!    stretch 25.4) stays admitted; the L1-001 body cases B/C
//!    (squeeze 9.2 vs stretch ~2.5) wrap like the golden.
//!
//! The fixtures replicate the measured geometries on the
//! programmable face (TNR-12-like: `...` = 1 em, space = 1/4 em, so
//! the dotted shapes carry the exact 13.1/13.7 ratios of the
//! verbale's census).

mod support;

use shaping::{K_JUSTIFY_COMPRESSION, ShapeRun, Shaper};
use support::{FaceSpec, face};

const SIZE_PT: f64 = 12.0;

/// TNR-12-like: letters 500 units (6 pt), the space 250 (3 pt), the
/// ellipsis 1000 (12 pt = 1 em) - the verbale's cliff arithmetic
/// (`24 ... / 7 spaces = 13.7` wraps, `23 ... / 7 = 13.1`
/// compresses) reproduces exactly on this face.
fn tnr_face() -> FaceSpec {
    let letters: Vec<(char, u16)> = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
        .chars()
        .map(|c| (c, 500))
        .collect();
    FaceSpec {
        glyphs: letters,
        ..FaceSpec::new()
    }
    .with_glyph(' ', 250)
    .with_glyph('\u{2026}', 1000)
}

fn shape_one(spec: &FaceSpec, text: &str) -> shaping::ShapedText {
    Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
            face: face(spec),
            size_pt: SIZE_PT,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])
        .expect("the fixture face shapes")
}

/// The dotted module of L1-001 (case A of the verbale's section 3):
/// 8 words, 7 spaces, `...` runs of `long`, 9 and 1 - 24 dots over
/// 21 pt of spaces, ratio 13.7 (past the cliff), natural 2.2 pt
/// over the thread.
fn dotted(long: usize) -> String {
    format!(
        "AB {} CD {} EF {} GH KLMN",
        "\u{2026}".repeat(long),
        "\u{2026}".repeat(9),
        "\u{2026}"
    )
}

#[test]
fn a_dotted_paragraph_end_wraps_and_a_dotted_line_squeezes() {
    // L-WIDEEND (`sonda615.py`): the dots of the L1-001 module make its end
    // wide, and nothing else about them counts. 2.2 pt over the thread, with
    // 21 pt of spaces: the end wraps, the same line squeezes when more text
    // follows it, however many the dots.
    for long in [13, 14, 30] {
        let natural = shape_one(&tnr_face(), &dotted(long)).break_lines(f64::INFINITY)[0].width_pt;
        let room = natural - 2.2;
        let broken = |tail: &str| {
            shape_one(&tnr_face(), &format!("{}{tail}", dotted(long))).break_lines_justify_with(
                room,
                room,
                K_JUSTIFY_COMPRESSION,
            )
        };
        let end = broken("");
        assert_eq!(end.len(), 2, "{long} dots");
        assert!(end[0].text.ends_with("GH"), "line 1: {}", end[0].text);
        assert_eq!(end[1].text, "KLMN");
        let inside = broken(" ABCD ABCD");
        assert!(inside[0].text.ends_with("KLMN"), "{long} dots inside");
        assert!(inside[0].compressed);
    }
}

#[test]
fn the_paragraph_end_budget_is_a_quarter_of_the_spaces() {
    // The V-words flip (verbale section 2.2): 12 four-letter words,
    // 11 spaces = 33 pt, natural 321. The measured paragraph-end
    // budget is exactly 1/4 x 33 = 8.25 pt - an 8.0 pt deficit
    // still closes the paragraph as ONE compressed line, an 8.5 pt
    // one wraps. The old flat 0.22 (7.26) wrapped BOTH.
    let text: Vec<&str> = vec!["ABCD"; 12];
    let text = text.join(" ");
    let shaped = shape_one(&tnr_face(), &text);

    let keeps = shaped.break_lines_justify_with(313.0, 313.0, K_JUSTIFY_COMPRESSION);
    assert_eq!(keeps.len(), 1, "8.0 <= 8.25: the quarter keeps the line");
    assert_eq!(
        keeps[0].break_kind,
        shaping::BreakKind::ParagraphEndCompressed
    );

    let wraps = shaped.break_lines_justify_with(312.5, 312.5, K_JUSTIFY_COMPRESSION);
    assert_eq!(wraps.len(), 2, "8.5 > 8.25: beyond the quarter");
    assert_eq!(wraps[0].text.chars().filter(|c| *c == ' ').count(), 10);
    assert_eq!(wraps[1].text, "ABCD");
}

/// The letter-shaped mid-paragraph fixture (the 014036635 critical
/// line): the candidate piece ends with a LONG word, so the
/// alternative wrap leaves plenty of stretch - squeeze 10 against
/// half-stretch 11.5. Admitted, as the golden master admits the
/// letter's 19-word line (squeeze 4.39 vs half-stretch 12.7).
fn letter_shape() -> String {
    format!("{}ABCDE X Y", "ABCD ".repeat(18))
}

/// The L1-001 case-B shape: the candidate ends with a SHORT word,
/// the alternative wrap leaves almost no room - squeeze 10 against
/// half-stretch 2.5. Refused: the golden breaks the line earlier.
fn case_b_shape() -> String {
    format!("{}AB X Y", "ABCD ".repeat(18))
}

#[test]
fn the_mid_paragraph_admission_reads_half_the_alternative_stretch() {
    // The letter shape: 19-word piece natural 516 over a 506 thread
    // (squeeze 10); the alternative 18-word piece measures 483, so
    // the wrap would stretch 23 - half of it (11.5) covers the
    // squeeze. The line is admitted overfull (the compression flag
    // rides it: the render squeezes it to the filo).
    let shaped = shape_one(&tnr_face(), &letter_shape());
    let broken = shaped.break_lines_justify_with(506.0, 506.0, K_JUSTIFY_COMPRESSION);
    assert_eq!(broken.len(), 2);
    assert!(
        broken[0].text.ends_with("ABCDE"),
        "the long word rides the line: {}",
        broken[0].text
    );
    assert_eq!(broken[0].break_kind, shaping::BreakKind::Space);
    assert!(
        broken[0].width_pt > 506.0,
        "the admission is overfull: {}",
        broken[0].width_pt
    );
    assert_eq!(broken[1].text, "X Y");
}

#[test]
fn the_mid_paragraph_refusal_breaks_at_the_previous_word() {
    // The case-B shape: the 19-word piece (18 ABCD + AB) measures
    // 498 over a 488 thread (squeeze 10), but the alternative
    // 18-word piece measures 483 - the wrap would stretch only 5,
    // half of it (2.5) does NOT cover the squeeze. The old flat
    // budget (0.22 x 54 = 11.88) admitted this line; the measured
    // law refuses it and the break retreats one word earlier, like
    // the golden master's «...integralmente tutte le / previsioni;».
    let shaped = shape_one(&tnr_face(), &case_b_shape());
    let broken = shaped.break_lines_justify_with(488.0, 488.0, K_JUSTIFY_COMPRESSION);
    assert_eq!(broken.len(), 2);
    assert!(
        broken[0].text.ends_with("ABCD"),
        "the short word wraps: {}",
        broken[0].text
    );
    assert!(
        broken[0].width_pt <= 488.0,
        "the kept line fits naturally: {}",
        broken[0].width_pt
    );
    assert_eq!(broken[1].text, "AB X Y");
}

#[test]
fn a_mid_paragraph_squeeze_is_weighed_space_by_space() {
    // L-SPACEWEIGH (R-03, `sonda309.py` and `sonda310.py`): the squeezed
    // space against the stretched one of the shorter line. The piece of 19
    // words is 498 pt with 18 spaces, the one of 18 is 483 with 17.
    let shaped = shape_one(&tnr_face(), &case_b_shape());
    let keeps = |width_pt: f64| {
        let lines = shaped.break_lines_justify_with(width_pt, width_pt, K_JUSTIFY_COMPRESSION);
        lines[0].text.ends_with("AB")
    };
    // 5.4 pt over with 9.6 to stretch: more than a half, and it holds.
    assert!(keeps(492.6));
    assert!(!keeps(492.2), "5.8 over, 9.2 to stretch");
    // A deep squeeze weighs more: ten spaces, seven letters at the end.
    let deep = shape_one(&tnr_face(), &format!("{}ABCDEFG X Y", "AB ".repeat(10)));
    let keeps = |width_pt: f64| {
        let lines = deep.break_lines_justify_with(width_pt, width_pt, K_JUSTIFY_COMPRESSION);
        lines[0].text.ends_with("ABCDEFG")
    };
    // 192 pt, 147 without the word: the quarter of the spaces rules.
    assert!(keeps(184.6));
    assert!(!keeps(184.4));
}

#[test]
fn a_line_whose_alternative_is_one_word_keeps_its_space() {
    // L-SPACEWEIGH (`sonda322.py`): one word alone has no space to stretch,
    // and the line of two never squeezes; three words do.
    let kept = |text: &str, over_pt: f64| {
        let shaped = shape_one(&tnr_face(), text);
        let line = &shaped.break_lines(f64::INFINITY)[0];
        let rest = shape_one(&tnr_face(), " ABCDEFGHIJ").break_lines(f64::INFINITY)[0].width_pt;
        let width_pt = line.width_pt - rest - over_pt;
        let lines = shaped.break_lines_justify_with(width_pt, width_pt, K_JUSTIFY_COMPRESSION);
        lines[0].text.trim_end().split(' ').count()
    };
    assert_eq!(kept("AB AB ABCDEFGHIJ", 0.2), 1);
    assert_eq!(kept("AB AB AB ABCDEFGHIJ", 0.2), 3);
}

#[test]
fn a_last_word_in_its_own_portion_is_not_weighed() {
    // L-SPACEWEIGH (`sonda311.py`, `sonda312.py`): the last word is 15 pt
    // with its space, 10 over the thread. Only the quarter of the spaces
    // (13.5) limits it when it opens a portion, with its space or without.
    let run = |text: &str| ShapeRun {
        text: text.to_string(),
        face: face(&tnr_face()),
        size_pt: SIZE_PT,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let words = "ABCD ".repeat(17);
    let keeps = |parts: [String; 2]| {
        let shaped = Shaper::new()
            .shape(&parts.map(|part| run(&part)))
            .expect("the fixture face shapes")
            .with_portions(&[true, true]);
        let lines = shaped.break_lines_justify_with(488.0, 488.0, K_JUSTIFY_COMPRESSION);
        lines[0].text.ends_with("AB")
    };
    assert!(keeps([format!("{words}ABCD "), "AB X Y".to_owned()]));
    assert!(keeps([format!("{words}ABCD"), " AB X Y".to_owned()]));
    // The word before is in the same portion: weighed, and refused.
    assert!(!keeps([words.clone(), "ABCD AB X Y".to_owned()]));
}

#[test]
fn zero_compression_keeps_the_natural_retreat() {
    // The off control (ragged lines, pre-15 modes): the same case-B
    // geometry with the budget off breaks at the previous word in
    // every engine - the plain R-03 law.
    let shaped = shape_one(&tnr_face(), &case_b_shape());
    let plain = shaped.break_lines(488.0);
    let off = shaped.break_lines_justify_with(488.0, 488.0, 0.0);
    assert_eq!(plain.len(), off.len());
    for (a, b) in plain.iter().zip(off.iter()) {
        assert_eq!(a.text, b.text);
    }
    assert!(off[0].text.ends_with("ABCD"));
}

/// Eight two-letter words, then a hyphenated one: 120 pt up to the
/// word, 117 without the last space, eight spaces (budget 6 pt).
fn hyphen_line(word: &str, width_pt: f64, compression: f64) -> shaping::Line {
    let spec = tnr_face().with_glyph('-', 333);
    let text = format!("AB CD EF GH IJ KL MN OP {word} AB CD EF GH AB CD EF GH");
    shape_one(&spec, &text)
        .break_lines_justify_with(width_pt, width_pt, compression)
        .remove(0)
}

#[test]
fn a_hyphen_division_leans_on_the_same_budget() {
    // L-HYPHENSQUEEZE (`sonda172.py`): the piece up to the hyphen is
    // 148 pt; 4 pt over is inside the quarter, 7 pt over is not.
    let line = hyphen_line("QRST-UVWXYZ", 144.0, K_JUSTIFY_COMPRESSION);
    assert!(line.text.ends_with("QRST-"), "line: {}", line.text);
    assert_eq!(line.break_kind, shaping::BreakKind::HyphenDivision);
    let line = hyphen_line("QRST-UVWXYZ", 141.0, K_JUSTIFY_COMPRESSION);
    assert!(line.text.ends_with("OP"), "line: {}", line.text);
    // A ragged line never squeezes.
    let line = hyphen_line("QRST-UVWXYZ", 144.0, 0.0);
    assert!(line.text.ends_with("OP"), "line: {}", line.text);
}

#[test]
fn the_hyphen_squeeze_is_capped_by_half_the_stretch() {
    // The piece is 130 pt. At 126 the stretch is 9 (half 4.5), at
    // 125 it is 8 (half 4, against a squeeze of 5).
    let line = hyphen_line("Q-UVWXYZ", 126.0, K_JUSTIFY_COMPRESSION);
    assert!(line.text.ends_with("Q-"), "line: {}", line.text);
    let line = hyphen_line("Q-UVWXYZ", 125.0, K_JUSTIFY_COMPRESSION);
    assert!(line.text.ends_with("OP"), "line: {}", line.text);
}

#[test]
fn a_fitting_hyphen_is_the_alternative_of_the_whole_word() {
    // The whole word is 160 pt, 5 over the thread; the division
    // leaves 7 pt of stretch, so only 3.5 pt may be squeezed
    // (L-SPACEWEIGH, `sonda172.py`).
    let line = hyphen_line("QRST-UV", 155.0, K_JUSTIFY_COMPRESSION);
    assert!(line.text.ends_with("QRST-"), "line: {}", line.text);
    // More thread: 3.7 over, 4.1 allowed.
    let line = hyphen_line("QRST-UV", 156.3, K_JUSTIFY_COMPRESSION);
    assert!(line.text.ends_with("QRST-UV"), "line: {}", line.text);
}

#[test]
fn a_space_of_another_font_counts_as_the_latin_one() {
    // L-JUSTLATIN (`sonda214.py`): four words and three spaces, 57 pt.
    // A quarter of the declared width per space, not of the 3 pt drawn.
    let lines = |compression_space_pt: Option<f64>, width_pt: f64| {
        let run = ShapeRun {
            text: "AB CD EF GH".to_string(),
            face: face(&tnr_face()),
            size_pt: SIZE_PT,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt,
        };
        let shaped = Shaper::new().shape(&[run]).expect("the fixture shapes");
        shaped
            .break_lines_justify_with(width_pt, width_pt, K_JUSTIFY_COMPRESSION)
            .len()
    };
    assert_eq!((lines(None, 55.5), lines(Some(1.0), 55.5)), (1, 2));
    assert_eq!((lines(None, 54.5), lines(Some(4.0), 54.5)), (2, 1));
}

#[test]
fn the_end_of_a_paragraph_is_weighed_too() {
    // L-SPACEWEIGH at the paragraph end (`sonda597.py`; L5-144): 20 words of
    // two letters, 19 spaces = 57 pt, natural 297. Without its last word the
    // line stretches by 15 - x: the weighed bound is x = 5.4, far below the
    // quarter of the spaces (14.25).
    let shaped = shape_one(&tnr_face(), &["AB"; 20].join(" "));
    let lines = |width_pt: f64| {
        let broken = shaped.break_lines_justify_with(width_pt, width_pt, K_JUSTIFY_COMPRESSION);
        broken.len()
    };
    assert_eq!(lines(297.0 - 4.0), 1);
    assert_eq!(lines(297.0 - 8.0), 2);
}

/// The words of the first line when `parts`, capitals `wide` thousandths of an
/// em, close a paragraph `over_pt` past the thread.
fn kept_words(wide: u16, parts: &[&str], over_pt: f64) -> usize {
    let mut spec = tnr_face();
    for glyph in &mut spec.glyphs {
        if glyph.0.is_ascii_uppercase() {
            glyph.1 = if glyph.0 > 'M' { 400 } else { wide };
        }
    }
    let run = |text: &&str| ShapeRun {
        text: (*text).to_string(),
        face: face(&spec),
        size_pt: SIZE_PT,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    };
    let runs: Vec<ShapeRun> = parts.iter().map(run).collect();
    let shaped = Shaper::new()
        .shape(&runs)
        .expect("the fixture face shapes")
        .with_portions(&vec![true; runs.len()]);
    let room = shaped.break_lines(f64::INFINITY)[0].width_pt - over_pt;
    let lines = shaped.break_lines_justify_with(room, room, K_JUSTIFY_COMPRESSION);
    lines[0].text.split_whitespace().count()
}

#[test]
fn a_wide_paragraph_end_never_squeezes() {
    // L-WIDEEND (R-03, `sonda616.py`, `sonda617.py`): a thread that gives
    // every glyph of the last line half the height of a line, a quarter of
    // the spaces included, leaves them natural.
    let text = ["ABCD"; 12].join(" ");
    let half_pt = f64::from(
        shape_one(&tnr_face(), "A").break_lines(100.0)[0]
            .metrics
            .single_tw,
    ) / 40.0;
    // 48 letters and 11 spaces, 5 pt over the thread: 33 - 5 + 33 / 4.
    let limit = (59.0 * half_pt - 36.25) / 48.0 / 12.0 * 1000.0;
    assert_eq!(kept_words(limit as u16 - 2, &[&text], 5.0), 12);
    assert_eq!(kept_words(limit as u16 + 2, &[&text], 5.0), 11);
}

#[test]
fn the_blanks_that_close_a_paragraph_weigh_nothing() {
    // L-TAILBLANK (R-03, `sonda630.py`): the last line squeezes with blanks
    // behind it as without them.
    let shaped = |tail: &str| shape_one(&tnr_face(), &format!("{}{tail}", letter_shape()));
    let whole = shaped("").break_lines(f64::INFINITY)[0].width_pt;
    let count = |tail: &str, over_pt: f64| {
        let room = whole - over_pt;
        let lines = shaped(tail).break_lines_justify_with(room, room, K_JUSTIFY_COMPRESSION);
        (
            lines.len(),
            lines[0].compressed,
            (lines[0].width_pt * 100.0).round(),
        )
    };
    for tenth in 1..120 {
        let over_pt = f64::from(tenth) / 10.0;
        let bare = count("", over_pt);
        for tail in [" ", "   "] {
            assert_eq!(count(tail, over_pt), bare, "{tail:?} past {over_pt}");
        }
    }
}

#[test]
fn only_the_last_portion_makes_a_paragraph_end_wide() {
    // L-WIDEEND (`sonda618.py`): capitals past M are narrow here.
    let wide = ["ABCD"; 6].join(" ");
    let narrow = ["RSTU"; 6].join(" ");
    let parts = |first: &str, last: &str| kept_words(900, &[&format!("{first} "), last], 5.0);
    assert_eq!(parts(&wide, &narrow), 12);
    assert_eq!(parts(&narrow, &wide), 11);
    // A last portion of one word asks the text before it too.
    let long = |words: &str| [words; 3].join(" ");
    assert_eq!(parts(&long(&narrow), "ABCDABCD"), 19);
    assert_eq!(parts(&long(&wide), "ABCDABCD"), 18);
}

#[test]
fn the_quarter_counts_the_space_of_the_last_portion() {
    // L-LASTSPACE (R-03, `sonda614.py`): every space of the line weighs as
    // much as one of the text that closes it.
    let shaped = |sizes: [f64; 2]| {
        let run = |(text, size_pt): (&str, f64)| ShapeRun {
            text: text.to_string(),
            face: face(&tnr_face()),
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
        let head = "ABCD ".repeat(5);
        Shaper::new()
            .shape(&[
                run((&head, sizes[0])),
                run(("ABCD ABCD ABCD ABCDEFGHIJ", sizes[1])),
            ])
            .expect("the fixture face shapes")
            .with_portions(&[true, true])
    };
    let one_line = |sizes: [f64; 2], over_pt: f64| {
        let room = 11.25 * sizes[0] + 11.75 * sizes[1] - over_pt;
        shaped(sizes)
            .break_lines_justify_with(room, room, K_JUSTIFY_COMPRESSION)
            .len()
            == 1
    };
    // Eight spaces: a quarter is 6 pt at 12 pt and 8 pt at 16 pt.
    assert!(one_line([16.0, 12.0], 5.9));
    assert!(!one_line([16.0, 12.0], 6.1));
    assert!(one_line([12.0, 16.0], 7.9));
    assert!(!one_line([12.0, 16.0], 8.1));
}

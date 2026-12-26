// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-SLANTFIT (R-03): from compatibility mode 15 on, a line whose last
//! visible letter is italic keeps a twelfth of the letter's natural
//! line height free, in whole twips.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The text width of the fixture page, in twips.
const PAGE_TW: i32 = 10466;
/// "ABAB ABAB" at 11 pt: eight letters of 110 tw and a space of 56.
const TWO_WORDS_TW: i32 = 936;
/// The space is the first glyph of the probe face.
const SPACE_ID: u16 = 1;
/// A twelfth of the 220 tw line, rounded down.
const ROOM_TW: i32 = 18;

const ITALIC: &str = r#"<w:rPr><w:i/></w:rPr>"#;

/// How many letters each line of `runs` holds in a room of `room_tw`.
fn lines(mode: &str, runs: &str, room_tw: i32) -> Vec<usize> {
    lines_with(mode, "", runs, room_tw)
}

/// [`lines`] in a paragraph with the given extra properties.
fn lines_with(mode: &str, ppr: &str, runs: &str, room_tw: i32) -> Vec<usize> {
    let dir = TempDir::new("italic-room");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut italic = FaceSpec::probe();
    italic.subfamily = "Italic".to_string();
    dir.write("ProbeItalic.ttf", &ttf(&italic));
    let body = format!(
        r#"<w:p><w:pPr><w:ind w:right="{}"/>{ppr}</w:pPr>{runs}</w:p>"#,
        PAGE_TW - room_tw
    );
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let settings = format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting"#,
            r#" w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word""#,
            r#" w:val="{}"/></w:compat></w:settings>"#
        ),
        support::W_NS,
        mode
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_settings(&settings)
        .with_extra_body(&body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let letters = |line: &pdf_out::RenderLine| {
        let glyphs = line.runs.iter().flat_map(|run| &run.glyphs);
        // The two letters of the fixture against the space, whose width a
        // justified line changes.
        glyphs.filter(|glyph| glyph.id != SPACE_ID).count()
    };
    composed.document.pages[0]
        .lines
        .iter()
        .map(letters)
        .collect()
}

fn run(rpr: &str, text: &str) -> String {
    format!(r#"<w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

#[test]
fn an_upright_line_fills_its_room() {
    let text = run("", "ABAB ABAB");
    assert_eq!(lines("15", &text, TWO_WORDS_TW), [8]);
    assert_eq!(lines("15", &text, TWO_WORDS_TW - 1), [4, 4]);
}

#[test]
fn an_italic_last_line_keeps_the_room() {
    let text = run(ITALIC, "ABAB ABAB");
    assert_eq!(lines("15", &text, TWO_WORDS_TW + ROOM_TW), [8]);
    assert_eq!(lines("15", &text, TWO_WORDS_TW + ROOM_TW - 1), [4, 4]);
}

#[test]
fn an_italic_line_closed_by_a_space_keeps_the_room() {
    let text = run(ITALIC, "ABAB ABAB ABAB");
    assert_eq!(lines("15", &text, TWO_WORDS_TW + ROOM_TW), [8, 4]);
    assert_eq!(lines("15", &text, TWO_WORDS_TW + ROOM_TW - 1), [4, 4, 4]);
}

#[test]
fn only_the_last_letter_counts() {
    let upright_end = run(ITALIC, "ABAB ") + &run("", "ABAB");
    assert_eq!(lines("15", &upright_end, TWO_WORDS_TW), [8]);
    let italic_end = run("", "ABAB ") + &run(ITALIC, "ABAB");
    assert_eq!(lines("15", &italic_end, TWO_WORDS_TW), [4, 4]);
}

#[test]
fn a_justified_italic_line_needs_the_room_too() {
    // `sonda267.py`, `sonda269.py`. Five words of 440 tw and four spaces
    // of 55 tw, a quarter of which can go: 55 tw. The upright text needs
    // one twip more than its 2420 to fit.
    let five_tw = 5 * 440 + 4 * 55 + 1;
    let justified = |text: &str, room_tw: i32| {
        let ppr = r#"<w:jc w:val="both"/>"#;
        lines_with("15", ppr, &run(ITALIC, text), room_tw)
    };
    let six = "ABAB ABAB ABAB ABAB ABAB ABAB";
    assert_eq!(justified(six, five_tw + ROOM_TW), [20, 4]);
    // The letters fit and the room does not: nothing is squeezed.
    assert_eq!(justified(six, five_tw + ROOM_TW - 1), [16, 8]);
    assert_eq!(justified(six, five_tw + 1), [16, 8]);
    // The letters overflow: the squeeze pays for the room as well.
    assert_eq!(justified(six, five_tw - 55 + ROOM_TW), [20, 4]);
    assert_eq!(justified(six, five_tw - 56 + ROOM_TW), [16, 8]);
    // The last line squeezes in both cases.
    let five = "ABAB ABAB ABAB ABAB ABAB";
    assert_eq!(justified(five, five_tw + 1), [20]);
    assert_eq!(justified(five, five_tw - 55 + ROOM_TW), [20]);
    assert_eq!(justified(five, five_tw - 56 + ROOM_TW), [16, 4]);
}

#[test]
fn an_older_mode_keeps_no_room() {
    let text = run(ITALIC, "ABAB ABAB");
    assert_eq!(lines("14", &text, TWO_WORDS_TW), [8]);
}

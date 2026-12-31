// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! A symbol the run's font does not carry comes from the first font of the
//! measured ladder that does (law L-SYMFALL, R-38): LibreOffice probe
//! `TMP\confronto\sonde\sonda75.py`, carriers L4-093 and L4-106. The line
//! keeps the box of the run's own font.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// A tall face carrying only `symbols`.
fn symbols(family: &str, symbols: &str) -> Vec<u8> {
    let mut face = FaceSpec {
        family: family.to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 1000,
        hhea: (2000, -900, 0),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        postscript_name: None,
    };
    for symbol in symbols.chars() {
        face = face.with_glyph(symbol, 700);
    }
    ttf(&face)
}

/// `font` with its cmap declared as the Windows symbol encoding (3, 0),
/// the only one the real Wingdings carries besides the Macintosh one.
fn symbol_cmap(mut font: Vec<u8>) -> Vec<u8> {
    let header = [0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12];
    let at = font
        .windows(header.len())
        .position(|bytes| bytes == header)
        .expect("the face has one Unicode cmap");
    font[at + 7] = 0;
    font
}

fn compose(texts: &[&str]) -> Composed {
    let dir = TempDir::new("symbol-fallback");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("OpenSymbol.ttf", &symbols("OpenSymbol", "✓"));
    dir.write("Gothic.ttf", &symbols("MS Gothic", "✓☐\u{a8}"));
    dir.write("Dingbats.ttf", &symbols("Dingbats", "\u{f0a8}"));
    dir.write("Wing.ttf", &symbol_cmap(symbols("Wing", "\u{f0a8}")));
    dir.write("YaHei.ttf", &symbols("Microsoft YaHei", "中文"));
    dir.write("Emoji.ttf", &symbols("Segoe UI Emoji", "✨中"));
    dir.write("Myanmar.ttf", &symbols("Myanmar Text", "\u{1017}"));
    let body: String = texts
        .iter()
        .map(|text| format!(r#"<w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#))
        .collect();
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
                .with_styles(&styles()),
        ),
    );
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

/// The fonts that draw the first line.
fn fonts(text: &str) -> Vec<String> {
    let composed = compose(&[text]);
    composed.document.pages[0].lines[0]
        .runs
        .iter()
        .filter(|run| !run.glyphs.is_empty())
        .map(|run| composed.document.fonts[run.font].name.clone())
        .collect()
}

#[test]
fn a_missing_symbol_comes_from_the_first_font_that_has_it() {
    let own = fonts("ab").remove(0);
    let drawn = fonts("a✓b");
    assert_eq!(
        (drawn[0].as_str(), drawn[2].as_str()),
        (own.as_str(), own.as_str())
    );
    assert!(drawn[1].starts_with("OpenSymbol"), "{drawn:?}");
    let drawn = fonts("☐");
    assert!(drawn[0].contains("Gothic"), "{drawn:?}");
}

#[test]
fn a_symbol_no_font_has_stays_with_the_run() {
    assert_eq!(fonts("a★"), fonts("ab"));
}

#[test]
fn a_borrowed_symbol_leaves_the_line_box_alone() {
    let baselines = |texts: &[&str]| -> Vec<i32> {
        compose(texts).document.pages[0]
            .lines
            .iter()
            .map(|line| line.baseline_tw.get())
            .collect()
    };
    let plain = baselines(&["ab", "ab", "ab"]);
    assert_eq!(baselines(&["a☐", "☐ b", "ab"]), plain);
    assert_eq!(baselines(&["☐", "☐", "ab"]), plain);
}

#[test]
fn a_missing_letter_comes_from_the_ladder_too() {
    for (text, family) in [("中文", "YaHei"), ("✨", "Emoji"), ("\u{1017}", "Myanmar")] {
        let drawn = fonts(&format!("a{text}"));
        assert_eq!(drawn.len(), 2, "{drawn:?}");
        assert!(drawn[1].contains(family), "{drawn:?}");
    }
}

#[test]
fn an_invisible_character_borrows_no_font() {
    for text in ["a\u{200b}b", "a\u{ad}b", "a\u{feff}b"] {
        assert!(!fonts(text).iter().any(|font| font.contains("Gothic")));
    }
}

#[test]
fn a_symbol_font_keeps_the_characters_of_its_private_page() {
    // L4-080: Wingdings maps U+00A8 at U+F0A8 only.
    for family in ["Dingbats", "Wing"] {
        let drawn = fonts(&format!(
            r#"a</w:t></w:r><w:r><w:rPr><w:rFonts w:ascii="{family}" w:hAnsi="{family}"/></w:rPr><w:t>¨"#
        ));
        assert!(drawn[1].contains(family), "{drawn:?}");
    }
}

/// The gaps between the lines of the first page, in twips.
fn gaps(text: &str) -> Vec<i32> {
    let composed = compose(&[text, "a"]);
    let lines = &composed.document.pages[0].lines;
    lines
        .windows(2)
        .map(|pair| pair[1].baseline_tw.get() - pair[0].baseline_tw.get())
        .collect()
}

#[test]
fn every_wrapped_line_of_borrowed_symbols_keeps_the_box_of_the_run() {
    // `sonda679.py`: only blanks stand beside the symbols, on every line.
    let text = gaps(&"aaaaaa ".repeat(40));
    let symbols = gaps(&"✓✓✓✓✓✓ ".repeat(40));
    assert!(symbols.len() > 2, "the symbols wrap");
    assert!(symbols.iter().all(|gap| *gap == text[0]), "{symbols:?}");
}

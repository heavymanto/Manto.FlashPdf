// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, law L-BTLR, stages 2-3 - the composition and the
//! placement, `TMP\g3\verbale-c3c-l5219.md`): the `btLr` cell
//! renders its text ROTATED.
//!
//! The measured golden (L5-219 p3): LibreOffice renders the
//! header cell's `Relative rate (θ)` on ONE vertical line - the
//! words flowing bottom-to-top at a fixed x (the rotated
//! baseline), one Tm `[0 1 -1 0 e f]` per glyph. The pre-law
//! engine ignored the direction, laid the text horizontally in
//! the 23 pt cell and the emergency cut shredded it one letter
//! per line (the 133 lost matrix words).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn rpr() -> &'static str {
    concat!(
        r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
    )
}

/// One two-cell row: a narrow (23.25 pt) `btLr` cell and a wide
/// plain cell (the L5-219 header shape).
fn compose_btlr(tag: &str, direction: Option<&str>) -> engine::Composed {
    let dir = match direction {
        Some(val) => format!(r#"<w:textDirection w:val="{val}"/>"#),
        None => String::new(),
    };
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="465"/><w:gridCol w:w="7535"/></w:tblGrid>"#,
            // The tall row: the merged header shape (2000 tw).
            r#"<w:tr><w:trPr><w:trHeight w:val="2000"/></w:trPr>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="465" w:type="dxa"/>{dir}"#,
            r#"<w:vAlign w:val="bottom"/></w:tcPr>"#,
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/>"#,
            r#"<w:jc w:val="left"/></w:pPr>"#,
            r#"<w:r>{r}<w:t>Relative rate</w:t></w:r></w:p></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="7535" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/>"#,
            r#"<w:jc w:val="left"/></w:pPr>"#,
            r#"<w:r>{r}<w:t>wide cell</w:t></w:r></w:p></w:tc>"#,
            r#"</w:tr></w:tbl>"#,
        ),
        dir = dir,
        r = rpr(),
    );
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The rendered lines of page 1: (text, x, baseline).
fn lines(composed: &engine::Composed) -> Vec<(String, i32, i32)> {
    let fonts = &composed.document.fonts;
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| {
            let mut text = String::new();
            for run in &line.runs {
                for glyph in &run.glyphs {
                    text.push_str(
                        &fonts[run.font]
                            .to_unicode
                            .get(&glyph.id)
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
            }
            (text, line.runs[0].x_tw.get(), line.baseline_tw.get())
        })
        .collect()
}

#[test]
fn the_btlr_cell_composes_one_line_not_per_letter() {
    // Stage 2 (the law): the btLr paragraph breaks against the
    // cell's HEIGHT (a tall merged header), never its 23 pt width -
    // 'Relative rate' stays ONE line (the pre-law engine shredded
    // it one letter per line through the emergency cut).
    let composed = compose_btlr("c3c-btlr-line", Some("btLr"));
    let found = lines(&composed);
    let rel: Vec<_> = found
        .iter()
        .filter(|(t, _, _)| t.contains("Relative"))
        .collect();
    assert_eq!(
        rel.len(),
        1,
        "the btLr text composes ONE line: {:?}",
        found.iter().map(|(t, _, _)| t.clone()).collect::<Vec<_>>()
    );
    assert!(
        rel[0].0.contains("rate"),
        "the whole phrase rides the line: {:?}",
        rel[0].0
    );
}

#[test]
fn the_plain_cell_still_wraps_the_narrow_box() {
    // The control: without the direction the narrow cell keeps
    // the ordinary horizontal wrap (the emergency cut shreds the
    // phrase - the pre-law behavior, pinned as the negative).
    let composed = compose_btlr("c3c-btlr-plain", None);
    let found = lines(&composed);
    let frags: Vec<_> = found
        .iter()
        .filter(|(t, _, _)| !t.contains("wide"))
        .collect();
    assert!(
        frags.len() > 1,
        "the plain narrow cell shreds through the cut (the control): {:?}",
        frags
    );
    assert!(
        frags
            .iter()
            .all(|(t, _, _)| !t.contains("rate") || !t.contains("Relative")),
        "no single line carries the whole phrase"
    );
}

/// L-BTLR-BOX: one row, the rotated cell (900 tw, no side margins
/// declared: 108 each) beside a plain one.
fn rotated(tag: &str, text: &str, jc: &str, v_align: &str, height: Option<i32>) -> Vec<Spot> {
    let paragraph = format!(
        r#"<w:p><w:pPr><w:jc w:val="{jc}"/></w:pPr><w:r>{r}<w:t>{text}</w:t></w:r></w:p>"#,
        r = rpr(),
    );
    rotated_cell(tag, &paragraph, v_align, height)
}

/// The same row with the given paragraphs in the rotated cell.
fn rotated_cell(tag: &str, paragraphs: &str, v_align: &str, height: Option<i32>) -> Vec<Spot> {
    let row = height.map_or(String::new(), |tw| {
        format!(r#"<w:trPr><w:trHeight w:val="{tw}"/></w:trPr>"#)
    });
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="2900" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="900"/><w:gridCol w:w="2000"/></w:tblGrid>"#,
            r#"<w:tr>{row}<w:tc><w:tcPr><w:tcW w:w="900" w:type="dxa"/>"#,
            r#"<w:textDirection w:val="btLr"/><w:vAlign w:val="{v_align}"/></w:tcPr>"#,
            r#"{paragraphs}</w:tc><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r>{r}<w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
            r#"<w:p><w:r>{r}<w:t>fine</w:t></w:r></w:p>"#,
        ),
        row = row,
        v_align = v_align,
        paragraphs = paragraphs,
        r = rpr(),
    );
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    lines(&engine.compose(&docx).expect("the fixture composes"))
}

/// The text, the x and the baseline of a drawn line.
type Spot = (String, i32, i32);

fn spot(lines: &[Spot], text: &str) -> (i32, i32) {
    let found = lines.iter().find(|(t, _, _)| t.trim() == text);
    let (_, x, y) = found.unwrap_or_else(|| panic!("{text:?} is not in {lines:?}"));
    (*x, *y)
}

#[test]
fn the_vertical_alignment_moves_the_rotated_text_across_the_cell() {
    let at = |v_align| spot(&rotated("btlr-va", "ab", "left", v_align, Some(2000)), "ab");
    let (top, center, bottom) = (at("top"), at("center"), at("bottom"));
    assert!(
        top.0 < center.0 && center.0 < bottom.0,
        "{top:?} {center:?} {bottom:?}"
    );
    assert!(
        (top.0 + bottom.0 - 2 * center.0).abs() <= 1,
        "the middle is the middle"
    );
    assert_eq!(
        (top.1, center.1),
        (bottom.1, bottom.1),
        "it starts at the floor"
    );
}

#[test]
fn the_paragraph_alignment_moves_the_rotated_text_along_the_cell() {
    let at = |jc| spot(&rotated("btlr-jc", "ab", jc, "top", Some(2000)), "ab");
    let (left, center, right) = (at("left"), at("center"), at("right"));
    assert!(
        left.1 > center.1 && center.1 > right.1,
        "{left:?} {center:?} {right:?}"
    );
    assert!(
        (left.1 + right.1 - 2 * center.1).abs() <= 1,
        "the middle is the middle"
    );
    assert_eq!((left.0, center.0), (right.0, right.0));
}

#[test]
fn the_rotated_text_wraps_at_the_height_of_the_cell() {
    let lines = rotated("btlr-wrap", "aaaa bbbb", "left", "top", Some(700));
    let (first, second) = (spot(&lines, "aaaa"), spot(&lines, "bbbb"));
    assert!(second.0 > first.0, "the second line stands to the right");
    assert_eq!(second.1, first.1, "both start at the floor");
}

#[test]
fn the_rotated_text_never_grows_its_row() {
    let floor = |text| spot(&rotated("btlr-row", text, "left", "top", None), "fine").1;
    assert_eq!(floor("a"), floor("a b a b a b a b a b"));
    // A line that starts past the edge of the cell is not drawn.
    let lines = rotated("btlr-row", "a b a b a b a b a b", "left", "top", None);
    let drawn = lines
        .iter()
        .filter(|(t, _, _)| t.trim().len() == 1 && t.trim() != "x");
    assert!((1..10).contains(&drawn.count()), "{lines:?}");
}

/// The x of every word, one paragraph each with the given spacing.
fn stacked(words: &[&str], spacing: &str, v_align: &str) -> Vec<Option<i32>> {
    let paragraph = |word: &&str| {
        format!(
            r#"<w:p><w:pPr><w:spacing {spacing}/></w:pPr><w:r>{r}<w:t>{word}</w:t></w:r></w:p>"#,
            r = rpr(),
        )
    };
    let paragraphs: String = words.iter().map(paragraph).collect();
    let lines = rotated_cell("btlr-stack", &paragraphs, v_align, Some(2000));
    let x = |word: &&str| {
        lines
            .iter()
            .find(|(t, _, _)| t.trim() == *word)
            .map(|l| l.1)
    };
    words.iter().map(x).collect()
}

#[test]
fn the_spacing_of_a_rotated_paragraph_is_mirrored() {
    const PLAIN: &str = r#"w:before="0" w:after="0""#;
    const AFTER: &str = r#"w:before="0" w:after="100""#;
    const BEFORE: &str = r#"w:before="100" w:after="0""#;
    const BOTH: &str = r#"w:before="60" w:after="40""#;
    let one = |spacing, v_align| stacked(&["ab"], spacing, v_align)[0].expect("it is drawn");
    // The space after stands left of the last paragraph...
    assert_eq!(one(AFTER, "top") - one(PLAIN, "top"), 100);
    assert_eq!(one(AFTER, "bottom"), one(PLAIN, "bottom"));
    // ... and the space before right of the first.
    assert_eq!(one(BEFORE, "top"), one(PLAIN, "top"));
    assert_eq!(one(PLAIN, "bottom") - one(BEFORE, "bottom"), 100);
    // Between two paragraphs both are there.
    let step = |spacing| {
        let x = stacked(&["ab", "cd"], spacing, "top");
        x[1].expect("the second is drawn") - x[0].expect("the first is drawn")
    };
    assert_eq!(step(BOTH) - step(PLAIN), 100);
}

#[test]
fn a_rotated_paragraph_without_room_past_its_spacing_is_not_drawn() {
    let x = stacked(&["ab", "cd"], r#"w:before="0" w:after="300""#, "top");
    assert!(x[0].is_some() && x[1].is_none(), "{x:?}");
}

#[test]
fn an_at_least_height_stands_before_every_rotated_line() {
    let at = |twips: i32| {
        let spacing = format!(r#"w:before="0" w:after="0" w:line="{twips}" w:lineRule="atLeast""#);
        let x = stacked(&["ab", "cd"], &spacing, "top");
        (
            x[0].expect("the first is drawn"),
            x[1].expect("the second is drawn"),
        )
    };
    let (low, high) = (at(250), at(300));
    assert_eq!((high.0 - low.0, high.1 - low.1), (50, 100));
}

#[test]
fn the_space_left_of_a_rotated_line_does_not_push_it_out() {
    // 684 tw of room: 600 after, then two lines - the second would
    // start inside without the space, so it is drawn.
    let spacing = r#"w:before="0" w:after="600""#;
    let paragraph = format!(
        r#"<w:p><w:pPr><w:spacing {spacing}/></w:pPr><w:r>{r}<w:t>aaaa bbbb</w:t></w:r></w:p>"#,
        r = rpr(),
    );
    let lines = rotated_cell("btlr-pushed", &paragraph, "top", Some(700));
    assert!(spot(&lines, "bbbb").0 > 864 + 684, "{lines:?}");
}

#[test]
fn the_pieces_of_a_rotated_line_are_drawn_in_reading_order() {
    // L5-219: the line runs up, so its last piece has the smallest y; the
    // page keeps the pieces in the order they are read.
    let piece = |text: &str, color: &str| {
        let r = rpr().replace(
            "</w:rPr>",
            &format!(r#"<w:color w:val="{color}"/></w:rPr>"#),
        );
        format!("<w:r>{r}<w:t>{text}</w:t></w:r>")
    };
    let paragraph = format!(
        "<w:p>{}{}</w:p>",
        piece("ab", "FF0000"),
        piece("cd", "0000FF")
    );
    let lines = rotated_cell("btlr-order", &paragraph, "top", Some(2000));
    let at = |text: &str| lines.iter().position(|(t, _, _)| t == text);
    assert!(at("ab").is_some() && at("ab") < at("cd"), "{lines:?}");
}

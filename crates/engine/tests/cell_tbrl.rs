// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TBRL (R-18): a cell with `w:textDirection w:val="tbRl"` turns its
//! upright text clockwise: the lines run down from the ceiling and stand
//! side by side from the right edge to the left (`sonda547.py`).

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

/// The text, the x and the baseline of a drawn line.
type Spot = (String, i32, i32);

fn spot(lines: &[Spot], text: &str) -> (i32, i32) {
    let found = lines.iter().find(|(t, _, _)| t.trim() == text);
    let (_, x, y) = found.unwrap_or_else(|| panic!("{text:?} is not in {lines:?}"));
    (*x, *y)
}

fn par(ppr: &str, text: &str) -> String {
    format!(
        "<w:p><w:pPr>{ppr}</w:pPr><w:r>{}<w:t>{text}</w:t></w:r></w:p>",
        rpr()
    )
}

/// One row: the turned cell (900 tw) with the given paragraphs beside a
/// plain one that says "x", and a paragraph below.
fn turned(paragraphs: &str, v_align: &str, height: i32) -> Vec<Spot> {
    turned_in(&FaceSpec::probe(), paragraphs, v_align, height)
}

fn turned_in(face: &FaceSpec, paragraphs: &str, v_align: &str, height: i32) -> Vec<Spot> {
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="2900" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="900"/><w:gridCol w:w="2000"/></w:tblGrid>"#,
            r#"<w:tr><w:trPr><w:trHeight w:val="{}"/></w:trPr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="900" w:type="dxa"/><w:textDirection w:val="tbRl"/>"#,
            r#"<w:vAlign w:val="{}"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>{}"#,
        ),
        height,
        v_align,
        paragraphs,
        par("", "x"),
        par("", "fine"),
    );
    let dir = TempDir::new("tbrl");
    dir.write("Probe.ttf", &ttf(face));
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

#[test]
fn the_lines_run_down_and_follow_from_right_to_left() {
    let lines = turned(&par("", "aaaa bbbb"), "top", 700);
    let (first, second) = (spot(&lines, "aaaa"), spot(&lines, "bbbb"));
    assert!(second.0 < first.0, "the second line stands to the left");
    assert_eq!(first.1, second.1, "both start at the ceiling");
    let beside = spot(&lines, "x");
    assert!(first.0 < beside.0 && first.1 < beside.1, "{lines:?}");
}

#[test]
fn the_line_gap_of_the_font_does_not_count() {
    let step = |gap: i16| {
        let mut face = FaceSpec::probe();
        face.hhea = (800, -200, gap);
        let lines = turned_in(&face, &par("", "aaaa bbbb"), "top", 700);
        spot(&lines, "aaaa").0 - spot(&lines, "bbbb").0
    };
    assert_eq!((step(0), step(200)), (180, 180));
}

#[test]
fn the_alignments_turn_with_the_text() {
    let along = |jc: &str| {
        let ppr = format!(r#"<w:jc w:val="{jc}"/>"#);
        spot(&turned(&par(&ppr, "ab"), "top", 2000), "ab")
    };
    let (left, center, right) = (along("left"), along("center"), along("right"));
    assert!(
        left.1 < center.1 && center.1 < right.1,
        "from the ceiling down"
    );
    assert!((left.1 + right.1 - 2 * center.1).abs() <= 1);
    let across = |v_align| spot(&turned(&par("", "ab"), v_align, 2000), "ab").0;
    let (top, middle, bottom) = (across("top"), across("center"), across("bottom"));
    assert!(top > middle && middle > bottom, "from the right edge on");
    assert!((top + bottom - 2 * middle).abs() <= 1);
}

#[test]
fn the_spacing_reads_as_in_an_upright_cell() {
    let one = |spacing: &str, v_align| {
        let ppr = format!("<w:spacing {spacing}/>");
        spot(&turned(&par(&ppr, "ab"), v_align, 2000), "ab").0
    };
    const PLAIN: &str = r#"w:before="0" w:after="0""#;
    const BEFORE: &str = r#"w:before="100" w:after="0""#;
    const AFTER: &str = r#"w:before="0" w:after="100""#;
    assert_eq!(one(PLAIN, "top") - one(BEFORE, "top"), 100);
    assert_eq!(one(BEFORE, "bottom"), one(PLAIN, "bottom"));
    assert_eq!(one(AFTER, "top"), one(PLAIN, "top"));
    assert_eq!(one(AFTER, "bottom") - one(PLAIN, "bottom"), 100);
}

#[test]
fn a_line_that_starts_past_the_cell_is_not_drawn_and_the_row_keeps_its_height() {
    let many = par("", "a b a b a b a b a b a b");
    let lines = turned(&many, "top", 100);
    let drawn = lines.iter().filter(|(t, _, _)| "ab".contains(t.trim()));
    assert!((1..12).contains(&drawn.count()), "{lines:?}");
    let short = turned(&par("", "a"), "top", 100);
    assert_eq!(spot(&lines, "fine"), spot(&short, "fine"));
}

#[test]
fn a_paragraph_without_room_past_its_spacing_is_not_drawn() {
    let two = |after: i32| {
        let ppr = format!(r#"<w:spacing w:before="0" w:after="{after}"/>"#);
        let cell = par(&ppr, "ab") + &par(&ppr, "cd");
        let lines = turned(&cell, "top", 2000);
        lines.iter().any(|(t, _, _)| t.trim() == "cd")
    };
    // 684 tw of room: the second starts at 480, and 300 more pass the edge.
    assert_eq!((two(200), two(300)), (true, false));
}

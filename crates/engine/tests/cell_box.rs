// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-CELLBOX (R-26): the borders and the fill of a paragraph inside a
//! table cell. LibreOffice probe `TMP\\confronto\\sonde\\sonda535.py`.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

type Rect = (i32, i32, i32, i32);

struct Drawn {
    /// The baselines from the first one, the paragraph below the table last.
    lines: Vec<i32>,
    /// The strokes and the fills: x from the text left and from the text
    /// right, y from the top of the first line.
    strokes: Vec<Rect>,
    fills: Vec<Rect>,
    white: Vec<bool>,
}

fn paragraph(ppr: &str) -> String {
    format!(
        concat!(r#"<w:p><w:pPr>{}</w:pPr><w:r><w:t>AB</w:t></w:r></w:p>"#),
        ppr
    )
}

/// A borderless table of one cell, one paragraph per `ppr`, and a
/// paragraph below it. Every line is 220 tw tall, 176 above the baseline.
fn drawn(pprs: &[&str]) -> Drawn {
    let dir = TempDir::new("cell-box");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let content: String = pprs.iter().map(|ppr| paragraph(ppr)).collect();
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblCellMar><w:left w:w="200" w:type="dxa"/><w:right w:w="200" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc>"#,
            r#"<w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>{}"#
        ),
        content,
        paragraph("")
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_extra_body(&body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let document = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
    .document;
    let page = &document.pages[0];
    // The pen starts 2 tw inside the text left.
    let left = page.lines[0].runs[0].x_tw.get() - 2;
    let right = left + 3600;
    let first = page.lines[0].baseline_tw.get();
    let top = first - 176;
    let rect = |x0: i32, y0: i32, x1: i32, y1: i32| (x0 - left, y0 - top, x1 - right, y1 - top);
    let table = &page.tables[0];
    let level = table.horizontals.iter().map(|stroke| {
        let y0 = stroke.top_tw.get();
        rect(
            stroke.x0_tw.get(),
            y0,
            stroke.x1_tw.get(),
            y0 + stroke.thickness_tw.get(),
        )
    });
    let upright = table.verticals.iter().map(|stroke| {
        let x0 = stroke.x_tw.get() - stroke.thickness_tw.get() / 2;
        let x1 = x0 + stroke.thickness_tw.get();
        rect(x0, stroke.y0_tw.get(), x1, stroke.y1_tw.get())
    });
    Drawn {
        lines: page.lines[1..]
            .iter()
            .map(|line| line.baseline_tw.get() - first)
            .collect(),
        strokes: level.chain(upright).collect(),
        fills: table
            .fills
            .iter()
            .map(|fill| {
                rect(
                    fill.x0_tw.get(),
                    fill.y0_tw.get(),
                    fill.x1_tw.get(),
                    fill.y1_tw.get(),
                )
            })
            .collect(),
        white: page
            .lines
            .iter()
            .map(|line| line.runs[0].color.r > 0.9)
            .collect(),
    }
}

/// 4 eighths wide: 10 tw, with 20 tw of room above and below, 80 aside.
fn sides(names: &[&str]) -> String {
    let side = |name: &&str| {
        let space = if matches!(*name, "left" | "right") {
            4
        } else {
            1
        };
        format!(r#"<w:{name} w:val="single" w:sz="4" w:space="{space}" w:color="auto"/>"#)
    };
    let sides: String = names.iter().map(side).collect();
    format!("<w:pBdr>{sides}</w:pBdr>")
}

fn whole() -> String {
    sides(&["top", "left", "bottom", "right"])
}

const GREY: &str = r#"<w:shd w:val="clear" w:color="auto" w:fill="C0C0C0"/>"#;

#[test]
fn the_box_of_a_cell_paragraph_is_drawn_and_takes_room() {
    let page = drawn(&["", &whole(), ""]);
    assert_eq!(page.lines, [250, 500, 720]);
    assert_eq!(
        page.strokes,
        [
            (-90, 220, 90, 230),
            (-90, 490, 90, 500),
            (-90, 220, -3680, 500),
            (3680, 220, 90, 500),
        ]
    );
}

#[test]
fn a_box_that_opens_or_closes_the_cell_keeps_its_room() {
    let page = drawn(&[&whole()]);
    assert_eq!(page.lines, [250]);
    assert_eq!(page.strokes[0], (-90, -30, 90, -20));
    assert_eq!(page.strokes[1], (-90, 240, 90, 250));
    // One rule alone takes its own room, and stays as wide as the text.
    let page = drawn(&["", &sides(&["bottom"])]);
    assert_eq!(page.lines, [220, 470]);
    assert_eq!(page.strokes, [(0, 460, 0, 470)]);
}

#[test]
fn equal_neighbours_share_one_box() {
    let page = drawn(&["", &whole(), &whole(), ""]);
    assert_eq!(page.lines, [250, 470, 720, 940]);
    let level: Vec<_> = page.strokes.iter().filter(|r| r.3 - r.1 == 10).collect();
    assert_eq!(level, [&(-90, 220, 90, 230), &(-90, 710, 90, 720)]);
}

#[test]
fn the_larger_space_stays_outside_the_box() {
    let spaced = whole() + r#"<w:spacing w:before="120" w:after="240"/>"#;
    let page = drawn(&[r#"<w:spacing w:after="60"/>"#, &spaced, ""]);
    assert_eq!(page.lines, [370, 860, 1080]);
}

#[test]
fn the_fill_covers_the_paragraph_and_the_room_to_its_like() {
    let spaced = String::from(GREY) + r#"<w:spacing w:after="100"/>"#;
    let page = drawn(&["", &spaced, GREY, ""]);
    assert_eq!(page.lines, [220, 540, 760, 980]);
    assert_eq!(page.fills, [(0, 220, 0, 440), (0, 440, 0, 760)]);
    let page = drawn(&["", &(whole() + GREY)]);
    assert_eq!(page.fills, [(-90, 220, 90, 500)]);
}

#[test]
fn automatic_text_is_white_on_a_dark_fill() {
    let dark = r#"<w:shd w:val="clear" w:color="auto" w:fill="000080"/>"#;
    assert_eq!(drawn(&["", dark]).white, [false, true, false]);
}

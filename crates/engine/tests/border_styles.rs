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

//! The room and the pens of the border styles (law L-BSTYLE, R-19 par. 7),
//! LibreOffice probe `TMP\confronto\sonde\sonda77.py`, carriers L4-079
//! (a double paragraph rule) and L4-103 (`dashSmallGap` rows). Table rows
//! and paragraph rules follow the same law.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the T17e fixture, verbatim (T28k).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Grigliatabella">"#,
            r#"<w:name w:val="Table Grid"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("border-styles");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(body)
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

fn border(side: &str, style: &str, size: u32) -> String {
    format!(r#"<w:{side} w:val="{style}" w:sz="{size}" w:space="4" w:color="auto"/>"#)
}

/// The baselines of three paragraphs, the middle one ruled on `side`, and
/// the tops and heights of the rules.
fn ruled(side: &str, style: &str, size: u32) -> (Vec<i32>, Vec<(i32, i32)>) {
    let para = |borders: &str| {
        format!(
            r#"<w:p><w:pPr>{borders}<w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:t>ab</w:t></w:r></w:p>"#
        )
    };
    let rule = format!("<w:pBdr>{}</w:pBdr>", border(side, style, size));
    let composed = compose(&[para(""), para(&rule), para("")].concat());
    let page = &composed.document.pages[0];
    (
        page.lines
            .iter()
            .map(|line| line.baseline_tw.get())
            .collect(),
        page.rules
            .iter()
            .map(|rule| (rule.top_tw.get(), rule.thickness_tw.get()))
            .collect(),
    )
}

/// How far apart the rows of a table ruled by `style` stand.
fn row_pitch(style: &str, size: u32) -> i32 {
    let row = r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>ab</w:t></w:r></w:p></w:tc></w:tr>"#;
    let borders: String = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .iter()
        .map(|side| border(side, style, size))
        .collect();
    let composed = compose(&format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="2000" w:type="dxa"/><w:tblBorders>{borders}</w:tblBorders><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>{row}{row}</w:tbl>"#
    ));
    let lines = &composed.document.pages[0].lines;
    lines[1].baseline_tw.get() - lines[0].baseline_tw.get()
}

/// (style, `w:sz`, the plain `w:sz` of the same pen, pens of room).
const STYLES: [(&str, u32, u32, i32); 8] = [
    ("double", 4, 4, 3),
    ("triple", 4, 4, 3),
    ("dashDotStroked", 12, 12, 3),
    ("doubleWave", 4, 4, 3),
    ("thick", 4, 8, 1),
    ("thick", 12, 24, 1),
    ("dashSmallGap", 4, 8, 1),
    ("dashSmallGap", 12, 12, 1),
];

#[test]
fn a_paragraph_rule_takes_the_room_of_its_style() {
    for side in ["top", "bottom"] {
        for (style, size, plain, pens) in STYLES {
            let pen = plain as i32 * 5 / 2;
            let (own, rules) = ruled(side, style, size);
            let (single, line) = ruled(side, "single", plain);
            assert_eq!(
                own[2] - own[0],
                single[2] - single[0] + (pens - 1) * pen,
                "{side} {style} {size}"
            );
            let shift = if side == "top" { own[1] - single[1] } else { 0 };
            let first = line[0].0 + shift - if side == "top" { (pens - 1) * pen } else { 0 };
            let mut expected = vec![(first, pen)];
            if pens == 3 {
                expected.push((first + 2 * pen, pen));
            }
            assert_eq!(rules, expected, "{side} {style} {size}");
        }
    }
}

#[test]
fn a_table_row_takes_the_room_of_its_border_style() {
    for (style, size, plain, pens) in STYLES {
        let pen = plain as i32 * 5 / 2;
        assert_eq!(
            row_pitch(style, size),
            row_pitch("single", plain) + (pens - 1) * pen,
            "{style} {size}"
        );
    }
}

/// L-RELIEF (R-19): `outset` and `inset` take a dark line of 15 twips, a
/// gap and a light line, both the declared pen less 7 twips.
#[test]
fn a_table_row_takes_the_room_of_its_relief() {
    let bare = row_pitch("nil", 8);
    for style in ["outset", "inset"] {
        for (size, room) in [(2, 17), (3, 17), (4, 21), (8, 41), (12, 61), (24, 121)] {
            assert_eq!(row_pitch(style, size) - bare, room, "{style} {size}");
        }
    }
}

/// The two lines of a relief: the dark one has half the declared colour,
/// and an inner vertical turns the pair round.
#[test]
fn a_relief_draws_a_dark_line_and_a_light_one() {
    let cell = r#"<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>ab</w:t></w:r></w:p></w:tc>"#;
    for (style, dark_first) in [("outset", true), ("inset", false)] {
        let borders: String = ["top", "left", "bottom", "right", "insideH", "insideV"]
            .iter()
            .map(|side| border(side, style, 8).replace("auto", "C0C0C0"))
            .collect();
        let composed = compose(&format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/><w:tblBorders>{borders}</w:tblBorders><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid><w:tr>{cell}{cell}</w:tr></w:tbl>"#
        ));
        let table = &composed.document.pages[0].tables[0];
        let is_dark = |color: Option<pdf_out::Color>| color.expect("a colour").r < 0.5;
        let across: Vec<(i32, bool)> = table
            .horizontals
            .iter()
            .map(|line| (line.thickness_tw.get(), is_dark(line.color)))
            .collect();
        let pair = |dark: bool| {
            if dark {
                [(15, true), (13, false)]
            } else {
                [(13, false), (15, true)]
            }
        };
        assert_eq!(across, [pair(dark_first), pair(dark_first)].concat());
        let first = &table.horizontals[0];
        let second = &table.horizontals[1];
        assert_eq!(
            second.top_tw.get() + second.thickness_tw.get() - first.top_tw.get(),
            41
        );
        let mut down: Vec<(i32, i32, bool)> = table
            .verticals
            .iter()
            .map(|line| {
                (
                    line.x_tw.get(),
                    line.thickness_tw.get(),
                    is_dark(line.color),
                )
            })
            .collect();
        down.sort_unstable();
        let down: Vec<(i32, bool)> = down.into_iter().map(|line| (line.1, line.2)).collect();
        let wanted = [pair(dark_first), pair(!dark_first), pair(dark_first)].concat();
        assert_eq!(down, wanted, "{style}");
    }
}

/// Where two borders meet the relief weighs all the room it takes.
#[test]
fn a_relief_weighs_its_whole_room() {
    let table = |size: u32| {
        let row = |sides: &str| {
            format!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/><w:tcBorders>{sides}</w:tcBorders></w:tcPr><w:p><w:r><w:t>ab</w:t></w:r></w:p></w:tc></w:tr>"#
            )
        };
        let above = row(&border("bottom", "outset", 8));
        let below = row(&border("top", "single", size));
        let composed = compose(&format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="2000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>{above}{below}</w:tbl>"#
        ));
        composed.document.pages[0].tables[0].horizontals.len()
    };
    assert_eq!(table(12), 2, "the relief wins");
    assert_eq!(table(24), 1, "the thicker line wins");
}

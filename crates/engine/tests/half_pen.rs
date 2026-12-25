// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Law L-HALFPEN (R-39): a table steps aside by half the pen of its
//! first left border, and the text stands at the cell margin from the
//! border's centre - never closer than half that pen. Every expected
//! value is a LibreOffice measure (`TMP\confronto\sonde\sonda78.py`,
//! `sonda80.py` and `sonda81.py`), relative to the text column.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The text column: a 9638-twip column behind a 1134-twip margin.
const COLUMN: i32 = 1134;

/// The origin bias of every placed run (`place_line`).
const BIAS: i32 = 2;

/// Two cells of 3000 twips under borders of 1.5 pt (half a pen: 15).
struct Probe {
    /// `w:tblPr` children before the borders.
    props: &'static str,
    /// The left and right cell margins.
    margin: i32,
    /// `w:tcBorders` children of the first cell.
    first_cell: &'static str,
}

fn table(probe: &Probe) -> String {
    let edge = |side: &str| {
        format!(r#"<w:{side} w:val="single" w:sz="12" w:space="0" w:color="000000"/>"#)
    };
    let borders: String = ["top", "left", "bottom", "right", "insideH", "insideV"]
        .into_iter()
        .map(edge)
        .collect();
    let cell = |text: &str, own: &str| {
        format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/>"#,
                r#"<w:tcBorders>{}</w:tcBorders></w:tcPr>"#,
                r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/></w:rPr>"#,
                r#"<w:t>{}</w:t></w:r></w:p></w:tc>"#
            ),
            own, text
        )
    };
    // `w:tblInd` and `w:jc` precede the borders, `w:tblLayout` follows.
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{props}<w:tblBorders>{borders}</w:tblBorders>"#,
            r#"<w:tblLayout w:type="fixed"/><w:tblCellMar>"#,
            r#"<w:left w:w="{margin}" w:type="dxa"/><w:right w:w="{margin}" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>"#,
            r#"<w:tr>{first}{second}</w:tr></w:tbl>"#
        ),
        props = probe.props,
        borders = borders,
        margin = probe.margin,
        first = cell("A", probe.first_cell),
        second = cell("B", ""),
    )
}

/// The vertical borders and the text starts, from the column's edge.
fn measure(tag: &str, mode: u32, body: &str) -> (Vec<i32>, Vec<i32>) {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec {
        page: (11906, 16838),
        extra_body: body.to_string(),
        ..DocxSpec::a4(&[])
    }
    .with_sectpr(concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134""#,
        r#" w:header="300" w:footer="300" w:gutter="0"/></w:sectPr>"#
    ))
    .with_settings(&format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat>"#,
            r#"<w:compatSetting w:name="compatibilityMode""#,
            r#" w:uri="http://schemas.microsoft.com/office/word" w:val="{}"/>"#,
            r#"</w:compat></w:settings>"#
        ),
        support::W_NS,
        mode
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    let mut borders: Vec<i32> = page
        .tables
        .iter()
        .flat_map(|table| &table.verticals)
        .map(|stroke| stroke.x_tw.get() - COLUMN)
        .collect();
    borders.sort_unstable();
    borders.dedup();
    let mut texts: Vec<i32> = page
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .map(|run| run.x_tw.get() - COLUMN - BIAS)
        .collect();
    texts.sort_unstable();
    (borders, texts)
}

/// The first border and the first text of a probe, per mode.
fn check(name: &str, probe: &Probe, wanted: [(u32, i32, i32); 2]) {
    for (mode, border, text) in wanted {
        let (borders, texts) = measure(&format!("half-pen-{name}-{mode}"), mode, &table(probe));
        assert_eq!(
            borders,
            [border, border + 3000, border + 6000],
            "{name}, mode {mode}: borders"
        );
        assert_eq!(texts, [text, text + 3000], "{name}, mode {mode}: text");
    }
}

const WIDTH: &str = r#"<w:tblW w:w="6000" w:type="dxa"/>"#;

#[test]
fn a_table_in_flow_steps_aside_by_half_its_border() {
    let probe = Probe {
        props: WIDTH,
        margin: 108,
        first_cell: "",
    };
    check("flow", &probe, [(14, -15, 93), (15, 15, 123)]);
}

#[test]
fn a_declared_indent_keeps_the_legacy_table_in_place() {
    let probe = Probe {
        props: r#"<w:tblW w:w="6000" w:type="dxa"/><w:tblInd w:w="0" w:type="dxa"/>"#,
        margin: 108,
        first_cell: "",
    };
    check("indent", &probe, [(14, -108, 0), (15, 15, 123)]);
}

#[test]
fn a_declared_indent_places_the_legacy_text() {
    // `sonda84.py`: the text stands at the indent, the border steps
    // back by the margin or by half the pen, the larger.
    let probe = Probe {
        props: r#"<w:tblW w:w="6000" w:type="dxa"/><w:tblInd w:w="117" w:type="dxa"/>"#,
        margin: 0,
        first_cell: "",
    };
    check("indent-thin", &probe, [(14, 102, 117), (15, 132, 147)]);
}

#[test]
fn the_text_never_stands_on_a_thick_border() {
    let probe = Probe {
        props: WIDTH,
        margin: 0,
        first_cell: "",
    };
    check("thin-margin", &probe, [(14, -15, 0), (15, 15, 30)]);
}

#[test]
fn a_centred_table_does_not_move() {
    let probe = Probe {
        props: r#"<w:tblW w:w="6000" w:type="dxa"/><w:jc w:val="center"/>"#,
        margin: 108,
        first_cell: "",
    };
    check("centred", &probe, [(14, 1819, 1927), (15, 1819, 1927)]);
}

#[test]
fn a_float_steps_back_in_every_mode() {
    let probe = Probe {
        props: concat!(
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="300" w:tblpY="1"/>"#,
            r#"<w:tblW w:w="6000" w:type="dxa"/>"#
        ),
        margin: 108,
        first_cell: "",
    };
    check("float", &probe, [(14, 177, 285), (15, 285, 393)]);
}

#[test]
fn a_centred_float_does_not_move() {
    let probe = Probe {
        props: concat!(
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin""#,
            r#" w:tblpXSpec="center" w:tblpY="1"/><w:tblW w:w="6000" w:type="dxa"/>"#
        ),
        margin: 108,
        first_cell: "",
    };
    check(
        "centred-float",
        &probe,
        [(14, 1819, 1927), (15, 1819, 1927)],
    );
}

#[test]
fn a_float_without_an_anchor_stands_where_a_float_would() {
    // Too wide for text beside it: composed in flow, placed as a float.
    let wide = |mode| {
        let probe = Probe {
            props: concat!(
                r#"<w:tblpPr w:vertAnchor="text" w:tblpY="1"/>"#,
                r#"<w:tblW w:w="9600" w:type="dxa"/>"#
            ),
            margin: 108,
            first_cell: "",
        };
        let body = table(&probe).replace("3000", "4800");
        measure(&format!("half-pen-no-anchor-{mode}"), mode, &body)
    };
    let (borders, texts) = wide(14);
    assert_eq!((borders[0], texts[0]), (-123, -15));
    let (borders, texts) = wide(15);
    assert_eq!((borders[0], texts[0]), (-15, 93));
}

#[test]
fn only_the_first_cell_of_the_table_decides() {
    // The first cell drops its left border: nothing moves, and the
    // border between the cells pushes no text.
    let probe = Probe {
        props: WIDTH,
        margin: 0,
        first_cell: r#"<w:left w:val="nil"/>"#,
    };
    for mode in [14, 15] {
        let (borders, texts) = measure(&format!("half-pen-first-{mode}"), mode, &table(&probe));
        assert_eq!(borders, [3000, 6000], "mode {mode}: borders");
        assert_eq!(texts, [0, 3000], "mode {mode}: text");
    }
}

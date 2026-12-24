// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! Tabs inside table cells (law L-CELLTAB, R-34): the stops measure from
//! the cell's content edge and work as in the body.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (line 240 auto).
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

/// The content edge: the 720 margin and the default cell margin.
const CONTENT_LEFT_TW: i32 = 828;

/// One cell `width` wide: a reference paragraph, then one that reads
/// `text`, a `|` being a tab.
fn cell(width: i32, ppr: &str, text: &str) -> String {
    let tab = format!("<w:r>{RPR}<w:tab/></w:r>");
    let runs: Vec<String> = text
        .split('|')
        .map(|piece| {
            if piece.is_empty() {
                String::new()
            } else {
                format!(r#"<w:r>{RPR}<w:t xml:space="preserve">{piece}</w:t></w:r>"#)
            }
        })
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{0}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{0}"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="{0}" w:type="dxa"/></w:tcPr><w:p><w:r>{1}<w:t>A</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr>{2}</w:pPr>{3}</w:p></w:tc></w:tr></w:tbl><w:p/>"#
        ),
        width,
        RPR,
        ppr,
        runs.join(&tab)
    )
}

/// The last run of each line of the second paragraph: its left edge from
/// the content edge of the cell, and how many lines below the first.
fn at(name: &str, width: i32, ppr: &str, text: &str) -> Vec<(i32, i32)> {
    let dir = TempDir::new(name);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&cell(width, ppr, text))
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines: Vec<(i32, i32)> = composed.document.pages[0]
        .lines
        .iter()
        .filter_map(|line| {
            let run = line.runs.last()?;
            Some((run.x_tw.get(), line.baseline_tw.get()))
        })
        .collect();
    let top = lines[0].1;
    lines[1..]
        .iter()
        .map(|(x, y)| (x - CONTENT_LEFT_TW, (y - top) / 220 - 1))
        .collect()
}

fn stops(list: &[(&str, i32)]) -> String {
    let stops: String = list
        .iter()
        .map(|(val, pos)| format!(r#"<w:tab w:val="{val}" w:pos="{pos}"/>"#))
        .collect();
    format!("<w:tabs>{stops}</w:tabs>")
}

#[test]
fn a_declared_stop_serves_inside_a_cell() {
    // "BB" is 220 tw wide.
    for (val, x) in [("left", 2000), ("center", 1890), ("right", 1780)] {
        let ppr = stops(&[(val, 2000)]);
        assert_eq!(at("celltab-stop", 7000, &ppr, "A|BB"), [(x, 0)], "{val}");
    }
}

#[test]
fn the_nearest_stop_wins_whatever_its_kind() {
    let ppr = stops(&[("center", 2000), ("left", 5000)]);
    assert_eq!(at("celltab-near", 7000, &ppr, "|BB"), [(1890, 0)]);
    let ppr = stops(&[("center", 2000), ("right", 5000)]);
    assert_eq!(at("celltab-both", 7000, &ppr, "A|BB|CC"), [(4780, 0)]);
}

#[test]
fn a_tab_without_stops_reads_the_default_grid_from_the_content_edge() {
    assert_eq!(at("celltab-grid", 7000, "", "A|BB"), [(709, 0)]);
    let ppr = r#"<w:ind w:left="400"/>"#;
    assert_eq!(at("celltab-indent", 7000, ppr, "A|BB"), [(709, 0)]);
}

#[test]
fn a_text_with_no_room_after_the_tab_starts_the_next_line() {
    // The content is 784 wide: 75 are left past the grid stop. A line
    // without anchors snaps to the device grid, 2 tw to the right.
    assert_eq!(at("celltab-narrow", 1000, "", "|BB"), [(2, 1)]);
}

#[test]
fn a_stop_past_the_cell_keeps_the_text_visible() {
    // LibreOffice hides it under the edge of the cell: the text stays.
    let ppr = stops(&[("left", 2025)]);
    assert_eq!(at("celltab-out", 1500, &ppr, "A|B"), [(167, 0)]);
}

#[test]
fn a_stop_past_the_cell_leaves_the_nearer_ones_in_service() {
    // L4-120: the Header style brings stops wider than the cell.
    let ppr = stops(&[("center", 2000), ("right", 9360)]);
    assert_eq!(at("celltab-wide", 7000, &ppr, "|BB"), [(1890, 0)]);
}

#[test]
fn the_hanging_indent_is_a_stop() {
    let ppr = format!(
        r#"{}<w:ind w:left="600" w:hanging="600"/>"#,
        stops(&[("left", 1000)])
    );
    assert_eq!(at("celltab-hanging", 7000, &ppr, "A|BB"), [(600, 0)]);
    let ppr = r#"<w:ind w:left="1000" w:hanging="1000"/>"#;
    assert_eq!(at("celltab-mask", 7000, ppr, "A|BB"), [(1000, 0)]);
}

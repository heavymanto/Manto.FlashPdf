// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-SHORTROW (R-19): a table row that covers fewer columns than the grid,
//! `sonda405.py`.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// One horizontal stroke: left and right end.
type Across = (i32, i32);
/// One vertical stroke: x and thickness.
type Down = (i32, i32);

/// Three rows on a grid of three columns of 2000 twips; `middle` is the row
/// between two full ones. The borders of the table all differ: left 20,
/// right 60, inside 10 twips.
fn render(middle: &str) -> (Vec<Vec<Across>>, Vec<Down>, Vec<i32>) {
    let dir = TempDir::new("short-row");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles);
    let borders: String = [
        ("top", 4),
        ("left", 8),
        ("bottom", 4),
        ("right", 24),
        ("insideH", 4),
        ("insideV", 4),
    ]
    .iter()
    .map(|(side, size)| {
        format!(r#"<w:{side} w:val="single" w:sz="{size}" w:space="0" w:color="auto"/>"#)
    })
    .collect();
    let full = row("", 3);
    spec.extra_body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/><w:tblBorders>{}</w:tblBorders>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid>{}</w:tblGrid>{}{}{}</w:tbl><w:p/>"#
        ),
        borders,
        r#"<w:gridCol w:w="2000"/>"#.repeat(3),
        full,
        middle,
        full
    );
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let page = &composed.document.pages[0];
    let table = &page.tables[0];
    let mut tops: Vec<i32> = table.horizontals.iter().map(|s| s.top_tw.get()).collect();
    tops.sort_unstable();
    tops.dedup();
    let left = table.verticals[0].x_tw.get();
    let across = tops
        .iter()
        .map(|top| {
            let strokes = table.horizontals.iter().filter(|s| s.top_tw.get() == *top);
            strokes
                .map(|s| (s.x0_tw.get() - left, s.x1_tw.get() - left))
                .collect()
        })
        .collect();
    // What stands in the middle row, away from its two edges.
    let inside = (tops[1] + tops[2]) / 2;
    let down = table
        .verticals
        .iter()
        .filter(|v| v.y0_tw.get() < inside && v.y1_tw.get() > inside)
        .map(|v| {
            // The grid quantizes its columns: read them to ten twips.
            let x = v.x_tw.get() - left;
            ((x + 5) / 10 * 10, v.thickness_tw.get())
        })
        .collect();
    let mut lines: Vec<_> = page
        .lines
        .iter()
        .map(|l| (l.baseline_tw.get(), l))
        .collect();
    lines.sort_by_key(|(baseline, _)| *baseline);
    let middle = lines[3].0;
    let mut text: Vec<i32> = lines
        .iter()
        .filter(|(baseline, _)| *baseline == middle)
        .map(|(_, l)| l.runs[0].x_tw.get() - left)
        .collect();
    text.sort_unstable();
    (across, down, text)
}

fn row(properties: &str, cells: usize) -> String {
    let cell = concat!(
        r#"<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr>"#,
        "<w:p><w:r><w:t>AB</w:t></w:r></w:p></w:tc>"
    );
    format!("<w:tr>{properties}{}</w:tr>", cell.repeat(cells))
}

#[test]
fn columns_left_out_after_the_row_stay_open() {
    let after = r#"<w:trPr><w:gridAfter w:val="1"/><w:wAfter w:w="2000" w:type="dxa"/></w:trPr>"#;
    let (across, down, text) = render(&row(after, 2));
    // The last cell of the row takes the right border of the table; the full
    // rows above and below close over the empty place.
    assert_eq!(down, [(0, 20), (2000, 10), (4000, 60)]);
    assert_eq!(across[1], [(10, 5970)], "{across:?}");
    assert_eq!(across[2], [(10, 5970)], "{across:?}");
    assert_eq!(text.len(), 2);
}

#[test]
fn columns_left_out_before_the_row_push_its_cells() {
    let before =
        r#"<w:trPr><w:gridBefore w:val="1"/><w:wBefore w:w="2000" w:type="dxa"/></w:trPr>"#;
    let (across, down, text) = render(&row(before, 2));
    let (_, _, full) = render(&row("", 3));
    assert_eq!(down, [(2000, 20), (4000, 10), (6000, 60)]);
    assert_eq!(across[1], [(10, 5970)], "{across:?}");
    assert_eq!(
        text,
        full[1..],
        "the cells stand under the columns they skip to"
    );
}

#[test]
fn a_row_short_without_saying_so_widens_its_last_cell() {
    let (across, down, text) = render(&row("", 2));
    assert_eq!(down, [(0, 20), (2000, 10), (6000, 60)]);
    assert_eq!(across[1], [(10, 5970)], "{across:?}");
    assert_eq!(text.len(), 2);
}

#[test]
fn an_absurd_count_is_harmless() {
    let wild = r#"<w:trPr><w:gridBefore w:val="4000000000"/><w:gridAfter w:val="9"/></w:trPr>"#;
    let (_, down, _) = render(&row(wild, 2));
    assert_eq!(down.len(), 3, "{down:?}");
}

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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-VMERGE-PAGES (R-18, `sonda250.py`): the text of a vertically
//! merged cell runs beside the rows it covers. It never holds back its
//! first row, it stops where the rows of the page stop and resumes at
//! the top of the next page; the last covered row grows with it.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The exact line pitch of the fixtures.
const PITCH: i32 = 1000;

fn styles() -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="1000" w:lineRule="exact"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    )
}

fn lines(n: usize) -> String {
    "<w:p><w:r><w:t>riga</w:t></w:r></w:p>".repeat(n)
}

/// A two-column table: a merged cell of `host` lines beside rows of
/// the given line counts, closed by a paragraph in the first column.
fn table(host: usize, rows: &[usize], cant_split: bool) -> String {
    let cant = if cant_split { "<w:cantSplit/>" } else { "" };
    let rows: String = rows
        .iter()
        .enumerate()
        .map(|(ri, &n)| {
            let (merge, text) = if ri == 0 {
                (r#"<w:vMerge w:val="restart"/>"#, lines(host))
            } else {
                ("<w:vMerge/>", "<w:p/>".to_owned())
            };
            format!(
                concat!(
                    r#"<w:tr><w:trPr>{}</w:trPr>"#,
                    r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/>{}</w:tcPr>{}</w:tc>"#,
                    r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
                ),
                cant,
                merge,
                text,
                lines(n)
            )
        })
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblBorders><w:bottom w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
            r#"</w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>"#,
            r#"{}</w:tbl>"#,
        ),
        rows
    )
}

fn compose(tag: &str, body: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// For every page, the baselines of the first and of the second column.
fn columns(tag: &str, body: &str) -> Vec<(Vec<i32>, Vec<i32>)> {
    let pages = compose(tag, body).document.pages;
    let middle = pages[0].lines[0].runs[0].x_tw.get() + 1500;
    pages
        .iter()
        .map(|page| {
            let (mut a, mut b) = (Vec::new(), Vec::new());
            for line in page.lines.iter().filter(|line| !line.runs.is_empty()) {
                let column = if line.runs[0].x_tw.get() < middle {
                    &mut a
                } else {
                    &mut b
                };
                column.push(line.baseline_tw.get());
            }
            (a, b)
        })
        .collect()
}

fn counts(pages: &[(Vec<i32>, Vec<i32>)]) -> Vec<(usize, usize)> {
    pages.iter().map(|(a, b)| (a.len(), b.len())).collect()
}

/// The lines a page holds.
fn capacity(tag: &str) -> usize {
    columns(tag, &lines(40))[0].0.len()
}

#[test]
fn the_rows_run_beside_a_merged_cell_longer_than_the_page() {
    let page = capacity("vmp-cap-a");
    let pages = columns(
        "vmp-a",
        &(table(2 * page + 2, &[1, 1, 1], false) + &lines(1)),
    );
    // The last page: two merged lines and the paragraph after the table.
    assert_eq!(counts(&pages), [(page, 3), (page, 0), (3, 0)]);
    let last = &pages[2].0;
    assert_eq!(last[2] - last[1], PITCH, "the table ends with its text");
}

#[test]
fn a_covered_row_goes_on_beside_the_rest_of_the_merged_text() {
    let page = capacity("vmp-cap-b");
    let pages = columns("vmp-b", &table(page + 4, &[1, page + 2, 1], false));
    assert_eq!(counts(&pages), [(page, page), (4, 4)]);
    assert_eq!(pages[1].0[0], pages[1].1[0], "both resume at the page top");
}

#[test]
fn the_merged_text_stops_where_the_rows_of_the_page_stop() {
    // The second row moves whole: only the lines beside the first stay.
    let page = capacity("vmp-cap-c");
    let pages = columns("vmp-c", &table(page - 2, &[3, page - 1, 1], true));
    assert_eq!(counts(&pages)[..2], [(3, 3), (page - 5, page)]);
    assert_eq!(pages[1].0[0], pages[1].1[0], "both resume at the page top");
}

#[test]
fn the_cut_table_closes_under_its_last_merged_line() {
    let page = capacity("vmp-cap-d");
    let composed = compose("vmp-d", &table(page + 2, &[1, 1, 1], false));
    let gaps: Vec<i32> = composed
        .document
        .pages
        .iter()
        .map(|page| {
            let last = page.lines.iter().map(|l| l.baseline_tw.get()).max();
            let strokes = page.tables.iter().flat_map(|t| &t.horizontals);
            strokes.map(|s| s.top_tw.get()).max().unwrap() - last.unwrap()
        })
        .collect();
    assert_eq!(gaps.len(), 2);
    assert_eq!(gaps[0], gaps[1]);
}

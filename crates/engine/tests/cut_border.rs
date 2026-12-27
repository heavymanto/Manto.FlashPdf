// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-CUTBORDER (R-32): a table cut between two pages closes with the top
//! border of the table and opens again with the bottom one, `sonda397.py`.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The horizontal strokes (top, thickness) of every page.
fn strokes(row: impl Fn(usize) -> String, header: bool, count: usize) -> Vec<Vec<(i32, i32)>> {
    let rows: String = (0..count)
        .map(|i| {
            let heading = if header && i == 0 {
                "<w:trPr><w:tblHeader/></w:trPr>"
            } else {
                ""
            };
            format!("<w:tr>{heading}{}</w:tr>", cell(&row(i), "", "AB"))
        })
        .collect();
    let pages = render(&rows, 1).into_iter();
    pages
        .map(|page| page.into_iter().map(|s| (s.0, s.1)).collect())
        .collect()
}

fn cell(borders: &str, merge: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="2500" w:type="dxa"/>{}<w:tcBorders>{}</w:tcBorders>"#,
            r#"</w:tcPr><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:tc>"#
        ),
        merge, borders, text
    )
}

/// The horizontal strokes (top, thickness, left, right) of every page.
fn render(rows: &str, columns: usize) -> Vec<Vec<(i32, i32, i32, i32)>> {
    let dir = TempDir::new("cut-border");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles).with_sectpr(concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="5000"/>"#,
        r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
    ));
    spec.extra_body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="5000" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"</w:tblPr><w:tblGrid>{}</w:tblGrid>{}</w:tbl><w:p/>"#
        ),
        r#"<w:gridCol w:w="2500"/>"#.repeat(columns),
        rows
    );
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let pages = composed.document.pages.iter();
    pages
        .filter(|page| !page.tables.is_empty())
        .map(|page| {
            let strokes = page.tables[0].horizontals.iter();
            strokes
                .map(|s| {
                    let (x0, x1) = (s.x0_tw.get(), s.x1_tw.get());
                    (s.top_tw.get(), s.thickness_tw.get(), x0, x1)
                })
                .collect()
        })
        .collect()
}

fn border(side: &str, size: i32) -> String {
    format!(r#"<w:{side} w:val="single" w:sz="{size}" w:space="0" w:color="auto"/>"#)
}

/// The top border on the first row, the bottom one on the last.
fn ends(count: usize) -> impl Fn(usize) -> String {
    move |i| match i {
        0 => border("top", 8),
        i if i + 1 == count => border("bottom", 16),
        _ => String::new(),
    }
}

#[test]
fn the_cut_repeats_the_outer_borders() {
    let pages = strokes(ends(20), false, 20);
    assert_eq!(pages.len(), 2, "{pages:?}");
    let [top, close] = pages[0][..] else {
        panic!("{pages:?}");
    };
    assert_eq!(
        (top, close.1),
        ((1000, 20), 20),
        "the pen of the top border"
    );
    // Thirteen rows of 220 below the border; the pen straddles the edge.
    assert_eq!((close.0 + 10 - 1020) % 220, 0, "{close:?}");
    let [open, bottom] = pages[1][..] else {
        panic!("{pages:?}");
    };
    assert_eq!(
        (open, bottom.1),
        ((980, 40), 40),
        "the pen of the bottom one"
    );
}

#[test]
fn a_page_in_the_middle_stays_open() {
    let pages = strokes(ends(36), false, 36);
    assert_eq!(pages.len(), 3, "{pages:?}");
    assert_eq!((pages[0].len(), pages[2].len()), (2, 2));
    assert!(pages[1].is_empty(), "{pages:?}");
}

#[test]
fn a_border_of_the_row_wins() {
    let all = |i| border("top", if i == 0 { 8 } else { 4 }) + &border("bottom", 4);
    let pages = strokes(all, false, 20);
    assert_eq!(pages[0].last().map(|s| s.1), Some(10));
    assert_eq!(pages[1][0], (1000, 10));
}

#[test]
fn a_repeated_heading_keeps_its_own_border() {
    let pages = strokes(ends(20), true, 20);
    assert_eq!(pages[0].len(), 2, "{pages:?}");
    assert_eq!(pages[1][0], (1000, 20));
    assert_eq!(pages[1].len(), 2, "{pages:?}");
    // The page in the middle holds nothing but the heading's border.
    let pages = strokes(ends(36), true, 36);
    assert_eq!(pages.iter().map(Vec::len).collect::<Vec<_>>(), [2, 1, 2]);
}

#[test]
fn the_last_row_alone_keeps_the_pen_below_the_edge() {
    let pages = strokes(ends(14), false, 14);
    assert_eq!(pages.len(), 2, "{pages:?}");
    assert_eq!(pages[1][0], (1000, 40));
}

#[test]
fn a_merge_across_the_cut_opens_alone() {
    let borders = ends(20);
    let rows: String = (0..20)
        .map(|i| {
            let merge = match i {
                8 => r#"<w:vMerge w:val="restart"/>"#,
                9..=17 => "<w:vMerge/>",
                _ => "",
            };
            let text = if merge.is_empty() { "AB" } else { "" };
            let (first, second) = (cell(&borders(i), merge, text), cell(&borders(i), "", "AB"));
            format!("<w:tr>{first}{second}</w:tr>")
        })
        .collect();
    let pages = render(&rows, 2);
    let middle = pages[0][0].2 + 2500;
    let (close, open) = (pages[0][1], pages[1][0]);
    assert_eq!((close.1, close.2), (20, middle), "{pages:?}");
    assert_eq!((open.0, open.1, open.3), (980, 40, middle), "{pages:?}");
    assert_eq!((pages[0].len(), pages[1].len()), (2, 2), "{pages:?}");
}

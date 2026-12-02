// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the table render in the engine pipeline (task T17e,
//! campaign "50 uguali", I-07/I-08 amendments - ratifica differita
//! alla revisione di campagna): the placed fragments (T17d) become
//! strokes, fills and page lines. All the laws are pure geometry in
//! `engine::compose` (`render_table`); the numbers below are the
//! T17d pagination laws on the probe face:
//!
//! - boundary b0 = 1173 (body baseline 896 + D 44 + extra 33 +
//!   after 200), first cell baseline 1359, content bottom e0 = 1403,
//!   one-line row height 230, border bt = 10 (single sz=4), hb = 5;
//! - the table left edge L = 612 (text left 720 + tblInd 0 - the
//!   108 tw cell margin), so a 4000 tw grid ends at R = 4612;
//! - **horizontals**: top exterior at b0 spanning [L-hb, R+hb] =
//!   [607, 4617]; interior boundaries at e_k with per-column
//!   suppression (a vMerge Continue cell suppresses its columns,
//!   gridSpan never does); closing/cut/bottom at e_last - one law;
//! - **verticals**: outer j=0/n span [b_first, e_last+bt]; interior
//!   j spans from b_first+bt (or its first present boundary) to
//!   e_last (or the boundary below its last present band);
//! - **fills**: a cell with `w:shd` fills its own row band
//!   [X[start], X[end]] x [row.top, row.top + height], borders
//!   included, continue cells included, bt=0 included;
//! - **cell text**: the placed cell lines land in `page.lines`
//!   through `place_line`, sorted by baseline (body first on ties),
//!   with the cell fonts merged into the document table (dedup by
//!   bytes + face index, run references remapped).

mod support;

use docx_model::Color;
use engine::{Composed, Engine, EngineOptions};
use mantoconvert_units::Twips;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles: docDefaults (Probe 11 pt, after=200, line=276),
/// an empty default paragraph style and the table chain
/// `Grigliatabella` -> `Tabellanormale` (the T17c fixture, verbatim
/// from the campaign census).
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

/// One probe run at 11 pt.
fn run(text: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r>"#,
        ),
        text
    )
}

/// One probe run in the given family at 11 pt (the font-merge
/// fixtures).
fn family_run(family: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="{}" w:hAnsi="{}"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r>"#,
        ),
        family, family, text
    )
}

/// One cell paragraph with the probe run.
fn para(text: &str) -> String {
    format!("<w:p>{}</w:p>", run(text))
}

/// One cell paragraph with a family run.
fn family_para(family: &str, text: &str) -> String {
    format!("<w:p>{}</w:p>", family_run(family, text))
}

/// One cell: `w:tcW` and raw `w:tcPr` properties (vMerge, gridSpan,
/// shd) around its paragraph content.
fn cell(width: u32, props: &str, paragraphs: &str) -> String {
    format!(
        concat!(r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>{}</w:tcPr>{}</w:tc>"#,),
        width, props, paragraphs
    )
}

/// One row of cells.
fn row(cells: &str) -> String {
    format!("<w:tr>{cells}</w:tr>")
}

/// One Grigliatabella table with a fixed layout and the given grid.
fn table(grid: &[i32], rows: &str) -> String {
    let cols: String = grid
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid>{}</w:tblGrid>{}</w:tbl>"#,
        ),
        cols, rows
    )
}

/// The 8-word fixture text: two lines in a 4000 tw column.
fn wide_text() -> String {
    "aaaa bbbb cccc dddd eeee ffff gggg hhhh".to_string()
}

/// Composes a document whose body carries one paragraph ("Body text",
/// body[0]) and the raw `body` XML (body[1] on) against the corpus
/// styles, on a page `page` tw tall.
fn fixture(dir: &TempDir, page: (i32, i32), body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page,
            paragraphs: vec!["Body text".to_string()],
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: Vec::new(),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The horizontals of page `index`, decoded to plain tuples.
fn horizontals(composed: &Composed, index: usize) -> Vec<(i32, i32, i32, i32)> {
    composed.document.pages[index]
        .tables
        .iter()
        .flat_map(|table| &table.horizontals)
        .map(|stroke| {
            (
                stroke.x0_tw.get(),
                stroke.x1_tw.get(),
                stroke.top_tw.get(),
                stroke.thickness_tw.get(),
            )
        })
        .collect()
}

/// The verticals of page `index`, decoded to plain tuples.
fn verticals(composed: &Composed, index: usize) -> Vec<(i32, i32, i32, i32)> {
    composed.document.pages[index]
        .tables
        .iter()
        .flat_map(|table| &table.verticals)
        .map(|vertical| {
            (
                vertical.x_tw.get(),
                vertical.y0_tw.get(),
                vertical.y1_tw.get(),
                vertical.thickness_tw.get(),
            )
        })
        .collect()
}

/// The shd fills of page `index`, decoded to plain tuples.
fn fills(composed: &Composed, index: usize) -> Vec<(i32, i32, i32, i32)> {
    composed.document.pages[index]
        .tables
        .iter()
        .flat_map(|table| &table.fills)
        .map(|fill| {
            (
                fill.x0_tw.get(),
                fill.y0_tw.get(),
                fill.x1_tw.get(),
                fill.y1_tw.get(),
            )
        })
        .collect()
}

/// The baselines of every line of page `index` (body and cell lines
/// together, in render order).
fn baselines(composed: &Composed, index: usize) -> Vec<i32> {
    composed.document.pages[index]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn a_single_row_strokes_the_box() {
    // One one-line row: the top exterior at b0 = 1173 spanning
    // [607, 4617], the closing exterior at e0 = 1403 (one law for
    // closing/cut/bottom), the two outer verticals spanning
    // [b0, e0 + bt] = [1173, 1413].
    let dir = TempDir::new("render-single");
    let body = table(&[4000], &row(&cell(4000, "", &para("alpha"))));
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(
        horizontals(&composed, 0),
        vec![(607, 4617, 1173, 10), (607, 4617, 1403, 10)]
    );
    assert_eq!(
        verticals(&composed, 0),
        vec![(612, 1173, 1413, 10), (4612, 1173, 1413, 10)]
    );
    assert!(fills(&composed, 0).is_empty(), "no shd in the fixture");
}

#[test]
fn vmerge_suppresses_the_interior_horizontal_per_column() {
    // Grid [3000, 1000]: X[1] = 3612, R = 4612. The interior
    // boundary at e0 = 1403 is suppressed under the Continue cell
    // (column 0) and survives over column 1 alone:
    // [X[1] - hb, R - hb] = [3607, 4607]. The interior vertical at
    // X[1] is present in both bands (continue cells count): it
    // spans [b0 + bt, e_last] = [1183, 1633]. The outer verticals
    // span [1173, 1643].
    let dir = TempDir::new("render-vmerge");
    let restart = cell(3000, r#"<w:vMerge w:val="restart"/>"#, &para("alpha"));
    let normal = cell(1000, "", &para("beta"));
    let cont = cell(3000, r#"<w:vMerge w:val="continue"/>"#, &para("dropped"));
    let after = cell(1000, "", &para("gamma"));
    let body = table(
        &[3000, 1000],
        &(row(&(restart + &normal)) + &row(&(cont + &after))),
    );
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(
        horizontals(&composed, 0),
        vec![
            (607, 4617, 1173, 10),
            (3607, 4607, 1403, 10),
            (607, 4617, 1633, 10)
        ]
    );
    assert_eq!(
        verticals(&composed, 0),
        vec![
            (612, 1173, 1643, 10),
            (3612, 1183, 1633, 10),
            (4612, 1173, 1643, 10)
        ]
    );
}

#[test]
fn gridspan_never_suppresses_the_interior_horizontal() {
    // Grid [3000, 1000]: row 0 carries one span-2 cell, row 1 two
    // cells. The interior boundary at 1403 spans the full content
    // width [L + hb, R - hb] = [617, 4607] (gridSpan suppresses
    // nothing), and the interior vertical at X[1] = 3612 appears
    // only from row 1's boundary: [1403, 1633].
    let dir = TempDir::new("render-gridspan");
    let spanned = cell(4000, r#"<w:gridSpan w:val="2"/>"#, &para("alpha"));
    let narrow = cell(3000, "", &para("beta"));
    let plain = cell(1000, "", &para("gamma"));
    let body = table(&[3000, 1000], &(row(&spanned) + &row(&(narrow + &plain))));
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(
        horizontals(&composed, 0),
        vec![
            (607, 4617, 1173, 10),
            (617, 4607, 1403, 10),
            (607, 4617, 1633, 10)
        ]
    );
    assert_eq!(
        verticals(&composed, 0),
        vec![
            (612, 1173, 1643, 10),
            (3612, 1403, 1633, 10),
            (4612, 1173, 1643, 10)
        ]
    );
}

#[test]
fn a_row_split_boxes_both_fragments() {
    // Short page (text bottom 2280): rows 0..3 fit (row 3 at 1863,
    // content bottom 2093), row 4 moves whole to page 1 re-anchored
    // at 720 (first baseline 906, content bottom 950). Page 0: top
    // exterior at 1173, interiors at 1403/1633/1863 spanning
    // [617, 4607], closing at 2093; verticals [1173, 2103]. Page 1:
    // the re-opening top exterior at 720, the closing at 950;
    // verticals [720, 960].
    let dir = TempDir::new("render-split-row");
    let rows: String = (0..5)
        .map(|k| row(&cell(4000, "", &para(&format!("r{k}")))))
        .collect();
    let body = table(&[4000], &rows);
    let composed = fixture(&dir, (11906, 3000), &body);
    assert_eq!(composed.document.pages.len(), 2);
    assert_eq!(
        horizontals(&composed, 0),
        vec![
            (607, 4617, 1173, 10),
            (617, 4607, 1403, 10),
            (617, 4607, 1633, 10),
            (617, 4607, 1863, 10),
            (607, 4617, 2093, 10)
        ]
    );
    assert_eq!(
        verticals(&composed, 0),
        vec![(612, 1173, 2103, 10), (4612, 1173, 2103, 10)]
    );
    assert_eq!(
        horizontals(&composed, 1),
        vec![(607, 4617, 720, 10), (607, 4617, 950, 10)]
    );
    assert_eq!(
        verticals(&composed, 1),
        vec![(612, 720, 960, 10), (4612, 720, 960, 10)]
    );
}

#[test]
fn a_line_split_cuts_at_the_content_bottom() {
    // Short page, one row of five one-line paragraphs: lines 0..3
    // fit (line 3 at 2019, content bottom 2063), line 4 re-opens the
    // row on page 1. The cut is the fragment end - one law with the
    // closing: page 0 carries the exterior at 1173 and the cut at
    // 2063 (band [2063, 2073]); page 1 re-opens at 720 and closes at
    // 950.
    let dir = TempDir::new("render-split-line");
    let five = para("one") + &para("two") + &para("three") + &para("four") + &para("five");
    let body = table(&[4000], &row(&cell(4000, "", &five)));
    let composed = fixture(&dir, (11906, 3000), &body);
    assert_eq!(composed.document.pages.len(), 2);
    assert_eq!(
        horizontals(&composed, 0),
        vec![(607, 4617, 1173, 10), (607, 4617, 2063, 10)]
    );
    assert_eq!(
        verticals(&composed, 0),
        vec![(612, 1173, 2073, 10), (4612, 1173, 2073, 10)]
    );
    assert_eq!(
        horizontals(&composed, 1),
        vec![(607, 4617, 720, 10), (607, 4617, 950, 10)]
    );
    assert_eq!(
        verticals(&composed, 1),
        vec![(612, 720, 960, 10), (4612, 720, 960, 10)]
    );
}

#[test]
fn shd_fills_the_row_band_borders_included() {
    // A cell with `w:shd` fills its own row band: the full column
    // extent [X[0], X[1]] = [612, 3612] over the row fragment bands
    // [1173, 1403] and [1403, 1633] - the border bands are part of
    // the band (the reference shrinks right/bottom by 1 tw: we emit
    // exact, declared lacuna). A Continue cell with shd fills its own
    // band too (the simple rule; the shd x vMerge interaction is a
    // declared lacuna - the census found none combined), and the
    // band exists because the row is not continue-only: a row of
    // Continue cells alone is 0 tall (layout law L5), so the fixture
    // keeps a normal sibling column.
    let dir = TempDir::new("render-shd");
    let shd = r#"<w:shd w:val="clear" w:color="auto" w:fill="F2DCDB"/>"#;
    let restart = cell(
        3000,
        &format!(r#"<w:vMerge w:val="restart"/>{shd}"#),
        &para("alpha"),
    );
    let normal = cell(1000, "", &para("beta"));
    let cont = cell(
        3000,
        &format!(r#"<w:vMerge w:val="continue"/>{shd}"#),
        &para("dropped"),
    );
    let after = cell(1000, "", &para("gamma"));
    let body = table(
        &[3000, 1000],
        &(row(&(restart + &normal)) + &row(&(cont + &after))),
    );
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(
        fills(&composed, 0),
        vec![(612, 1173, 3612, 1403), (612, 1403, 3612, 1633)]
    );
    // The fill color travels the u8 -> unit law.
    let fill = &composed.document.pages[0].tables[0].fills[0];
    let expected = Color {
        r: 0xF2,
        g: 0xDC,
        b: 0xDB,
    };
    assert_eq!(
        (
            (fill.color.r * 255.0).round() as u8,
            (fill.color.g * 255.0).round() as u8,
            (fill.color.b * 255.0).round() as u8
        ),
        (expected.r, expected.g, expected.b)
    );
}

#[test]
fn cell_text_lands_in_the_page_lines_sorted_by_baseline() {
    // The two wrapped lines of the wide text anchor at 1359 and
    // 1579; the body line stays at 896. The cell lines land in
    // `page.lines` through the same `w:jc` placement (left-aligned:
    // the first glyph starts at the cell box left 720 plus the T22g
    // +2 bias).
    let dir = TempDir::new("render-cell-text");
    let body = table(&[4000], &row(&cell(4000, "", &para(&wide_text()))));
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(baselines(&composed, 0), vec![896, 1359, 1579]);
    let cell_line = &composed.document.pages[0].lines[1];
    assert_eq!(cell_line.runs.len(), 1);
    assert_eq!(cell_line.runs[0].x_tw, Twips::new(722));
    assert!(!cell_line.runs[0].glyphs.is_empty(), "the cell text shaped");
}

#[test]
fn cell_fonts_merge_into_the_document_table() {
    // The isolation law ends here: a face only used inside cells
    // (ProbeTwo) enters the document fonts through the merge, and
    // the cell runs reference it through the remap. Probe keeps
    // index 0 (the body walked first).
    let dir = TempDir::new("render-font-merge");
    let probe_two = FaceSpec {
        family: "ProbeTwo".to_string(),
        ..FaceSpec::probe()
    };
    dir.write("ProbeTwo.ttf", &ttf(&probe_two));
    let body = table(
        &[4000],
        &row(&cell(4000, "", &family_para("ProbeTwo", "alpha"))),
    );
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(composed.document.fonts.len(), 2);
    // L-PSNAME: the fixture's nameID 6 (builder convention).
    assert_eq!(composed.document.fonts[0].name, "Probe-Regular");
    assert_eq!(composed.document.fonts[1].name, "ProbeTwo-Regular");
    let cell_line = &composed.document.pages[0].lines[1];
    assert_eq!(cell_line.runs[0].font, 1, "the remap points at ProbeTwo");
}

#[test]
fn the_same_face_dedups_in_the_merge() {
    // A cell run in Probe (the body's own face): the merge dedups by
    // (bytes, face index) - one font in the document, the cell run
    // remapped onto index 0.
    let dir = TempDir::new("render-font-dedup");
    let body = table(&[4000], &row(&cell(4000, "", &para("alpha"))));
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(composed.document.fonts.len(), 1);
    // L-PSNAME: the fixture's nameID 6 (builder convention).
    assert_eq!(composed.document.fonts[0].name, "Probe-Regular");
    let cell_line = &composed.document.pages[0].lines[1];
    assert_eq!(cell_line.runs[0].font, 0);
}

#[test]
fn adjacent_tables_paint_their_own_exterior_strokes() {
    // Two one-row tables: each fragment paints its own exterior
    // strokes - the second's top exterior at 1403 doubles the
    // first's closing stroke (visually identical to the reference's
    // shared retreated stroke; declared lacuna).
    let dir = TempDir::new("render-adjacent");
    let body = table(&[4000], &row(&cell(4000, "", &para("a"))))
        + &table(&[4000], &row(&cell(4000, "", &para("b"))));
    let composed = fixture(&dir, (11906, 16838), &body);
    assert_eq!(
        horizontals(&composed, 0),
        vec![
            (607, 4617, 1173, 10),
            (607, 4617, 1403, 10),
            (607, 4617, 1403, 10),
            (607, 4617, 1633, 10)
        ]
    );
}

#[test]
fn a_borderless_table_renders_text_and_fills_only() {
    // A table whose chain carries no border (Tabellanormale only):
    // bt = 0, no strokes at all - but the cell text still lands in
    // the page lines.
    let dir = TempDir::new("render-borderless");
    let cols = r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#;
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"{}<w:tr>{}</w:tr></w:tbl>"#,
        ),
        cols,
        cell(4000, "", &para("alpha"))
    );
    let composed = fixture(&dir, (11906, 16838), &body);
    assert!(horizontals(&composed, 0).is_empty());
    assert!(verticals(&composed, 0).is_empty());
    // bt = 0: the content top is the boundary itself, so the first
    // cell baseline is 1173 + 176 = 1349.
    assert_eq!(baselines(&composed, 0), vec![896, 1349]);
}

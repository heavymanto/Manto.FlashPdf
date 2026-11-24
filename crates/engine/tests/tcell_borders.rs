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

//! L1 tests of the cell-level borders and margins through the
//! engine pipeline (task T28k, DOCK-ADV series, I-06/I-08
//! amendments - ratifica differita alla revisione di serie). The
//! laws come from the T28k passo 0 probes (`TMP\t28\t28k\passo0\
//! verbale-passo0.md`), on the probe-face numbers of the T17e
//! fixture (text left 720, L = 612, R = 4612, X1 = 2612, b0 =
//! 1173, chain bt = 10, hb = 5, cell baseline 1359, one-line
//! stack 220, e0 = 1403):
//!
//! - law L1: a declared cell side replaces the table side for
//!   that cell's edge, per column/band;
//! - law L2: a shared edge draws the thicker visible resolution;
//!   `nil`+`nil` suppresses, `nil`+absent lets the table side
//!   through;
//! - law L3/L4: the row's top filetto is the MAX of the table
//!   side and the row's resolved cell tops - the box, the anchors
//!   and the fit all read it;
//! - law L5: `w:tcMar` left/right are per cell (text box), the
//!   wrap shrinks by the cell's own margins;
//! - law L6: `w:tcMar` top/bottom aggregate per row (max) - the
//!   content anchor and the row box;
//! - law L7: the border edge reads the FIRST cell's left margin
//!   (`filo + ind - lmar(row 0, cell 0)`).
//!
//! RED stage: runtime - the cell properties are still outside the
//! parser vocabulary, so every expectation below observes the
//! plain chain values instead.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the T17e fixture, verbatim.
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

fn para(text: &str) -> String {
    format!("<w:p>{}</w:p>", run(text))
}

/// One cell with raw `w:tcPr` properties (T28k: tcBorders/tcMar).
fn cell_pr(paragraphs: &str, tcpr: &str) -> String {
    format!(
        concat!(r#"<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/>{}</w:tcPr>{}</w:tc>"#,),
        tcpr, paragraphs
    )
}

fn cell(paragraphs: &str) -> String {
    cell_pr(paragraphs, "")
}

fn row(cells: &str) -> String {
    format!("<w:tr>{cells}</w:tr>")
}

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

fn fixture(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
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

fn horizontals(composed: &Composed) -> Vec<(i32, i32, i32, i32)> {
    composed.document.pages[0]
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

fn verticals(composed: &Composed) -> Vec<(i32, i32, i32, i32)> {
    composed.document.pages[0]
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

fn baselines(composed: &Composed) -> Vec<i32> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

/// The x origin of the first run of every render line (the cell
/// text positions).
fn line_run_x(composed: &Composed) -> Vec<(i32, i32)> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| (line.baseline_tw.get(), line.runs[0].x_tw.get()))
        .collect()
}

#[test]
fn cell_border_replaces_the_table_side_per_column() {
    // Law L1 (the cell_single probe): cell (0,0) declares top
    // single sz=8 (20 tw) over the chain sz=4. The row's top
    // filetto is the max (20): the content anchors at 1369, e0 =
    // 1173 + 20 + 220 = 1413; the top stroke over column 0 is
    // 20 tw thick ending at X1 - hb, over column 1 the chain 10.
    let dir = TempDir::new("cell-single");
    let body = table(
        &[2000, 2000],
        &row(&(cell_pr(
            &para("alpha"),
            r#"<w:tcBorders><w:top w:val="single" w:sz="8" w:space="0" w:color="auto"/></w:tcBorders>"#,
        ) + &cell(&para("beta")))),
    );
    // (Fixture correction, documented: the RED expectations had
    // the split directions at the shared vertical inverted - the
    // probes cell_single/int_both_nil/conf_h measure every run
    // overlapping the vertical's band, x_edge +/- the vertical's
    // half, on both the exterior and the interior boundaries.)
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![
            (607, 2617, 1173, 20),
            (2607, 4617, 1173, 10),
            (607, 4617, 1413, 10)
        ]
    );
    assert_eq!(
        verticals(&composed),
        vec![
            (612, 1173, 1423, 10),
            (2612, 1193, 1413, 10),
            (4612, 1173, 1423, 10)
        ]
    );
    assert_eq!(baselines(&composed), vec![896, 1369, 1369]);
}

#[test]
fn nil_on_both_sides_suppresses_the_interior_boundary() {
    // Law L2 (the int_both_nil probe): the boundary between the
    // rows is suppressed under the nil+nil column and keeps the
    // chain insideH over the other; the row boxes stay at the
    // chain bt (10) - nil contributes no thickness.
    let dir = TempDir::new("nil-nil");
    let body = table(
        &[2000, 2000],
        &(row(&(cell_pr(
            &para("alpha"),
            r#"<w:tcBorders><w:bottom w:val="nil" w:space="0" w:color="auto"/></w:tcBorders>"#,
        ) + &cell(&para("beta"))))
            + &row(&(cell_pr(
                &para("gamma"),
                r#"<w:tcBorders><w:top w:val="nil" w:space="0" w:color="auto"/></w:tcBorders>"#,
            ) + &cell(&para("delta"))))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![
            (607, 4617, 1173, 10),
            (2607, 4607, 1403, 10),
            (607, 4617, 1633, 10)
        ]
    );
    assert_eq!(
        verticals(&composed),
        vec![
            (612, 1173, 1643, 10),
            (2612, 1183, 1633, 10),
            (4612, 1173, 1643, 10)
        ]
    );
    assert_eq!(baselines(&composed), vec![896, 1359, 1359, 1589, 1589]);
}

#[test]
fn the_thicker_visible_border_wins_the_shared_edge() {
    // Law L2 (the conf_h probe): above declares bottom sz=8 (20),
    // below top sz=4 (10) - the shared edge over column 0 draws
    // 20 tw; the row below anchors one max-bt (20) below e0: its
    // baseline is 1403 + 20 + 176 = 1599.
    let dir = TempDir::new("conf-thicker");
    let body = table(
        &[2000, 2000],
        &(row(&(cell_pr(
            &para("alpha"),
            r#"<w:tcBorders><w:bottom w:val="single" w:sz="8" w:space="0" w:color="auto"/></w:tcBorders>"#,
        ) + &cell(&para("beta"))))
            + &row(&(cell_pr(
                &para("gamma"),
                r#"<w:tcBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders>"#,
            ) + &cell(&para("delta"))))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![
            (607, 4617, 1173, 10),
            (617, 2617, 1403, 20),
            (2607, 4607, 1403, 10),
            (607, 4617, 1643, 10)
        ]
    );
    assert_eq!(
        verticals(&composed),
        vec![
            (612, 1173, 1653, 10),
            (2612, 1183, 1643, 10),
            (4612, 1173, 1653, 10)
        ]
    );
    assert_eq!(baselines(&composed), vec![896, 1359, 1359, 1599, 1599]);
}

#[test]
fn the_row_bt_is_the_max_of_the_resolved_cell_tops() {
    // Laws L3/L4 (the cell_sz12 probe): a cell top of sz=12
    // (30 tw) makes the row's top filetto 30 - the anchor
    // (1379), the box (e0 = 1423) and the interior vertical start
    // all read it.
    let dir = TempDir::new("row-bt-max");
    let body = table(
        &[2000, 2000],
        &row(&(cell_pr(
            &para("alpha"),
            r#"<w:tcBorders><w:top w:val="single" w:sz="12" w:space="0" w:color="auto"/></w:tcBorders>"#,
        ) + &cell(&para("beta")))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![
            (607, 2617, 1173, 30),
            (2607, 4617, 1173, 10),
            (607, 4617, 1423, 10)
        ]
    );
    assert_eq!(
        verticals(&composed),
        vec![
            (612, 1173, 1433, 10),
            (2612, 1203, 1423, 10),
            (4612, 1173, 1433, 10)
        ]
    );
    assert_eq!(baselines(&composed), vec![896, 1379, 1379]);
}

#[test]
fn tcmar_left_moves_the_edge_not_the_first_text() {
    // Laws L5/L7 (the tcmar_left/mar_b0/mar_a1 probes): a left
    // margin of 57 on the FIRST cell moves the border edge to
    // 720 - 57 = 663 (strokes at 658) while that cell's text
    // stays (edge + 57 = 720); the OTHER column shifts with the
    // edge (+51 = the 108 chain margin no longer applies to the
    // moved edge... the column start moves by the same 57 - 108 +
    // 108 = the text of column 1 lands at 2663 + 108 = 2771,
    // +51 vs the control 2720).
    let ctrl_dir = TempDir::new("mar-left-ctrl");
    let ctrl = fixture(
        &ctrl_dir,
        &table(
            &[2000, 2000],
            &row(&(cell(&para("alpha")) + &cell(&para("beta")))),
        ),
    );
    let dir = TempDir::new("mar-left");
    let body = table(
        &[2000, 2000],
        &row(&(cell_pr(
            &para("alpha"),
            r#"<w:tcMar><w:left w:w="57" w:type="dxa"/></w:tcMar>"#,
        ) + &cell(&para("beta")))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![(658, 4668, 1173, 10), (658, 4668, 1403, 10)]
    );
    let ctrl_x = line_run_x(&ctrl);
    let mar_x = line_run_x(&composed);
    // The body line is unchanged; the first cell's text stays
    // (the edge absorbed the margin), the second moves with the
    // edge.
    assert_eq!(ctrl_x[0], mar_x[0], "the body line does not move");
    assert_eq!(
        mar_x[1].1, ctrl_x[1].1,
        "the first cell's text stays: the edge moved by its margin"
    );
    assert_eq!(mar_x[2].1, ctrl_x[2].1 + 51, "column 1 moves with the edge");
}

#[test]
fn tcmar_right_shrinks_the_cell_wrap() {
    // Law L5 (the wrap_r400 probe): the cell's own right margin
    // leaves the wrap box; the same text breaks into more lines.
    let text = "aaaa bbbb cccc dddd eeee ffff gggg hhhh";
    let ctrl_dir = TempDir::new("wrap-ctrl");
    let ctrl = fixture(&ctrl_dir, &table(&[1440], &row(&(cell(&para(text))))));
    let dir = TempDir::new("wrap-r400");
    let body = table(
        &[1440],
        &row(&cell_pr(
            &para(text),
            r#"<w:tcMar><w:right w:w="400" w:type="dxa"/></w:tcMar>"#,
        )),
    );
    let composed = fixture(&dir, &body);
    assert!(
        baselines(&composed).len() > baselines(&ctrl).len(),
        "the wrap shrinks by the cell's right margin: {} vs {}",
        baselines(&composed).len(),
        baselines(&ctrl).len()
    );
}

#[test]
fn tcmar_top_shifts_the_whole_row() {
    // Law L6 (the mar_top probe): a top margin of 57 on ONE cell
    // shifts the content of the whole row (the aggregate is per
    // row, max) and inflates the row box: baseline 1359 + 57,
    // e0 = 1173 + 10 + 57 + 220 = 1460.
    let dir = TempDir::new("mar-top");
    let body = table(
        &[2000, 2000],
        &row(&(cell_pr(
            &para("alpha"),
            r#"<w:tcMar><w:top w:w="57" w:type="dxa"/></w:tcMar>"#,
        ) + &cell(&para("beta")))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![(607, 4617, 1173, 10), (607, 4617, 1460, 10)]
    );
    assert_eq!(
        verticals(&composed),
        vec![
            (612, 1173, 1470, 10),
            (2612, 1183, 1460, 10),
            (4612, 1173, 1470, 10)
        ]
    );
    assert_eq!(baselines(&composed), vec![896, 1416, 1416]);
}

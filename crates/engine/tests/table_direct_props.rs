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

//! L1 tests of the direct table properties through the engine
//! pipeline (task T28j, DOCK-ADV series, I-06/I-08 amendments -
//! ratifica differita alla revisione di serie). The laws come from
//! the T28j passo 0 probes (`TMP\t28\t28j\passo0\
//! verbale-passo0.md`), black-box on the golden master, on the
//! probe-face numbers of the T17e fixture (b0 = 1173, one-line
//! stack 220, cell baseline 1359, L = 612, R = 4612, chain bt = 10,
//! hb = 5):
//!
//! - law L1/L3: every stroke carries the thickness of its own
//!   resolved side - top exterior from `top`, interior boundaries
//!   from `insideH`, closing from `bottom`, verticals from
//!   `left`/`right`;
//! - law L2: the row box reads the bt of its own top filetto - the
//!   `top` border for row 0, `insideH` for the rows below (the
//!   pitchdisc probe: the departing row owns the step);
//! - law L4: the border edge sits at `text left + tblInd -
//!   cellMar_left` (the ind170cm0 probe);
//! - law L5: the cell margins move the text box (left/right) and
//!   inflate the row stack (top/bottom) - the cmtb57 probe measured
//!   +114 tw on the pitch.
//!
//! RED stage: runtime - the direct properties are still outside the
//! parser vocabulary, so every expectation below observes the chain
//! values instead.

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

fn cell(paragraphs: &str) -> String {
    format!(
        concat!(r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,),
        paragraphs
    )
}

fn row(cells: &str) -> String {
    format!("<w:tr>{cells}</w:tr>")
}

/// One row with a `w:trPr` (the T28c trHeight fixture shape).
fn row_height(cells: &str, val: i32) -> String {
    format!(r#"<w:tr><w:trPr><w:trHeight w:val="{val}"/></w:trPr>{cells}</w:tr>"#)
}

/// One Grigliatabella table with a fixed layout, the given grid and
/// the raw `tblPr` extra properties under test.
fn table_with_pr(grid: &[i32], pr_extra: &str, rows: &str) -> String {
    let cols: String = grid
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/>{}</w:tblPr>"#,
            r#"<w:tblGrid>{}</w:tblGrid>{}</w:tbl>"#,
        ),
        pr_extra, cols, rows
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

#[test]
fn direct_border_sides_render_at_their_own_thickness() {
    // Laws L1/L3 (the pitchdisc probe): top sz=12 and bottom sz=8
    // direct over the sz=4 chain. The top exterior is 30 tw thick
    // and pushes the content to baseline 1379; e0 = b0 + 30 + 220 =
    // 1423; the closing stroke is 20 tw; the verticals keep the
    // chain sz=4 (10 tw) and span [b0, e_last + bottom] =
    // [1173, 1443].
    let dir = TempDir::new("direct-sides");
    let body = table_with_pr(
        &[4000],
        concat!(
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="8" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders>"#,
        ),
        &row(&cell(&para("alpha"))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![(607, 4617, 1173, 30), (607, 4617, 1423, 20)]
    );
    assert_eq!(
        verticals(&composed),
        vec![(612, 1173, 1443, 10), (4612, 1173, 1443, 10)]
    );
    assert_eq!(baselines(&composed), vec![896, 1379]);
}

#[test]
fn direct_none_suppresses_the_grid() {
    // Law L1 (the dirnone probe, the ATT2 golden): a full `none`
    // set over the Grigliatabella chain draws nothing and the
    // content loses the bt pushdown (baseline 1349).
    let dir = TempDir::new("direct-none");
    let body = table_with_pr(
        &[4000],
        concat!(
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders>"#,
        ),
        &row(&cell(&para("alpha"))),
    );
    let composed = fixture(&dir, &body);
    assert!(horizontals(&composed).is_empty(), "no grid at all");
    assert!(verticals(&composed).is_empty(), "no grid at all");
    assert_eq!(baselines(&composed), vec![896, 1349]);
}

#[test]
fn styleless_table_places_the_edge_at_the_margin() {
    // T28x-d (the letters' OGGETTO tables, clean-pair probe on the
    // LO golden master): a table WITHOUT `w:tblStyle` does not read
    // the default table style's `tblInd` - the border edge sits at
    // the margin, so the first cell's text lands at 720 + 108
    // (cellMar) = 828. The Grigliatabella-referenced twin (chain
    // ind=0) keeps the old edge at 720 - 108 = 612, its text at 720.
    let dir = TempDir::new("styleless-edge");
    let styleless = concat!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>"#,
        r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
        r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
        r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/></w:rPr><w:t>alpha</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    );
    let composed = fixture(&dir, styleless);
    // The cell text line: the one below the body line (baseline
    // 896). Its run origin carries the law.
    let cell_line = composed.document.pages[0]
        .lines
        .iter()
        .find(|line| line.baseline_tw.get() != 896 && !line.runs.is_empty())
        .expect("the cell text line exists");
    assert_eq!(
        cell_line.runs[0].x_tw.get(),
        830,
        "the styleless edge sits at the margin: text at margin + cellMar + 2 (the T22g pen origin)"
    );
}

#[test]
fn direct_ind_and_cellmar_place_the_border_edge() {
    // Laws L4/L5 (the ind170cm0 probe): tblInd 170 with a direct
    // left margin of 28 places the border edge at 720 + 170 - 28 =
    // 862 (not the hardcoded -108: 752), so the strokes read
    // [857, 4867] and the verticals sit at 862/4862.
    let dir = TempDir::new("direct-ind");
    let body = table_with_pr(
        &[4000],
        concat!(
            r#"<w:tblInd w:w="170" w:type="dxa"/>"#,
            r#"<w:tblCellMar>"#,
            r#"<w:left w:w="28" w:type="dxa"/>"#,
            r#"<w:right w:w="57" w:type="dxa"/>"#,
            r#"</w:tblCellMar>"#,
        ),
        &row(&cell(&para("alpha"))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![(857, 4867, 1173, 10), (857, 4867, 1403, 10)]
    );
    assert_eq!(
        verticals(&composed),
        vec![(862, 1173, 1413, 10), (4862, 1173, 1413, 10)]
    );
}

#[test]
fn direct_cellmar_top_bottom_inflate_the_row() {
    // Law L5 (the cmtb57 probe): top/bottom margins of 57 push the
    // content anchor (baseline 1359 + 57 = 1416) and inflate the
    // row stack by top + bottom (e0 = 1173 + 10 + 57 + 220 + 57 =
    // 1517); the verticals span to e_last + bt = 1527.
    let dir = TempDir::new("direct-cmtb");
    let body = table_with_pr(
        &[4000],
        concat!(
            r#"<w:tblCellMar>"#,
            r#"<w:top w:w="57" w:type="dxa"/>"#,
            r#"<w:bottom w:w="57" w:type="dxa"/>"#,
            r#"</w:tblCellMar>"#,
        ),
        &row(&cell(&para("alpha"))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![(607, 4617, 1173, 10), (607, 4617, 1517, 10)]
    );
    assert_eq!(
        verticals(&composed),
        vec![(612, 1173, 1527, 10), (4612, 1173, 1527, 10)]
    );
    assert_eq!(baselines(&composed), vec![896, 1416]);
}

#[test]
fn the_row_box_reads_the_bt_of_its_own_top_filetto() {
    // Law L2 (the p_top12/pitchdisc probes): top sz=12, insideH
    // sz=6, bottom sz=4 direct. Row 0 (trHeight atLeast 2000) reads
    // the top border (30 tw): e0 = 1173 + 30 + 2000 = 3203; row 1
    // reads insideH (15 tw): e1 = 3203 + 15 + 220 = 3438, its
    // baseline one full 2015 tw (H + insideH) below row 0's. The
    // interior boundary is 15 tw thick, the closing 10, the
    // verticals span [1173, 3438 + 10].
    // (Fixture correction, documented: the first RED expectation
    // said 3409 - a row-delta arithmetic slip that kept row 0's bt
    // in the pitch; the law is the departing row's own filetto.)
    let dir = TempDir::new("direct-perrow");
    let body = table_with_pr(
        &[4000],
        concat!(
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="6" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders>"#,
        ),
        &(row_height(&cell(&para("alpha")), 2000) + &row(&cell(&para("beta")))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![
            (607, 4617, 1173, 30),
            (617, 4607, 3203, 15),
            (607, 4617, 3438, 10)
        ]
    );
    assert_eq!(
        verticals(&composed),
        vec![(612, 1173, 3448, 10), (4612, 1173, 3448, 10)]
    );
    assert_eq!(baselines(&composed), vec![896, 1379, 3394]);
}

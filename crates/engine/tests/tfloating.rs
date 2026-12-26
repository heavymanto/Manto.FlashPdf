// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3 for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the nested floating tables through the engine
//! pipeline (task T28h stage 2, DOCK-ADV series - ratifica
//! differita alla revisione di serie). The laws come from the
//! T28h passo 0 probes (`TMP\t28\t28h\passo0\verbale-passo0.md`),
//! on the probe-face numbers of the T17e/T28k fixture (text left
//! 720, body baseline 896, outer left 612, b0 = 1173, bt = 10,
//! ascent = 176, descent = 44, page width 11906):
//!
//! - law L1/L2: the floating anchor is the HOST ROW's content
//!   top (b0 + bt = 1183) and `tblpY` shifts the table down
//!   linearly - the box top (its top filetto) reads 1183 + tblpY;
//! - law L3: the left border edge goes on the HOST CELL's box
//!   left (the grid column start, 612, not the content box 720)
//!   and a table that would pass the PAGE's right edge (11906)
//!   shifts left to touch it;
//! - law L3b: the floating table renders with NO host-cell clip
//!   (the in-flow LN2 clip does not apply);
//! - law L4: the trailing paragraph anchors at the row content
//!   top unless the float's top is above its natural baseline
//!   (`tblpY < ascent`) - then it is pushed below the float
//!   bottom (the LN3 anchor);
//! - law L5: the host row reserves the float's extent and the
//!   pushed paragraph;
//! - a TOP-LEVEL `w:tblpPr` stays outside the measured laws: the
//!   engine owns the honest `Feature::Table` reason and the
//!   table composes in flow.
//!
//! RED stage: runtime - the nested floating table still composes
//! in flow (left 720, LN3 anchor), so every expectation below
//! observes the in-flow values instead.

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};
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

fn para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// The nested floating table: one column, two rows, the given
/// `tblpY` and width.
fn floating_nested(tblp_y: i32, width: i32) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="{}"/>"#,
            r#"<w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"</w:tbl>"#,
        ),
        tblp_y,
        width,
        width,
        width,
        para("F1"),
        width,
        para("F2")
    )
}

/// The outer table: grid [4000, 4000], one row; the cell-0
/// content and the control paragraph in cell 1.
fn outer(cell0: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        cell0,
        para("CTRL")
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

/// Every horizontal filetto of the first page: (x0, x1, top).
fn horizontals(composed: &Composed) -> Vec<(i32, i32, i32)> {
    composed.document.pages[0]
        .tables
        .iter()
        .flat_map(|table| &table.horizontals)
        .map(|stroke| (stroke.x0_tw.get(), stroke.x1_tw.get(), stroke.top_tw.get()))
        .collect()
}

/// Every text-line baseline of the first page, sorted.
fn baselines(composed: &Composed) -> Vec<i32> {
    let mut v: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    v.sort();
    v
}

#[test]
fn floating_anchor_is_the_row_content_top_plus_tblp_y() {
    let dir = TempDir::new("float-pos");
    // The float FILLS the cell (3800 over a 3784 content box): the
    // real-documents geometry, where the trailing paragraph has no
    // room beside the float and moves below it (the T28f probe 1
    // errata: with room beside, LO wraps the paragraph at the
    // float's side instead - outside the measured perimeter).
    let body = outer(&format!("{}{}", floating_nested(53, 3800), para("TAIL")));
    let composed = fixture(&dir, &body);
    // L1/L2/L3: the box top filetto reads b0 + bt + tblpY = 1236
    // at the cell BOX left (the stroke spans the border halves,
    // 607..4417 like the outer's 607..8617; the in-flow nested
    // sits at 715..4525 with top 1183).
    let strokes = horizontals(&composed);
    assert!(
        strokes.contains(&(607, 4417, 1236)),
        "the floating top filetto: {strokes:?}"
    );
    // The reservation rows: F1 = 1236 + 10 + 176 = 1422,
    // F2 = 1422 + 44 + 10 + 176 = 1652, CTRL = 1183 + 176 = 1359,
    // TAIL (pushed, law L4: 53 < 176) anchors on the LN3 footprint
    // end - the float's content bottom 1696 plus the bottom border
    // band 10 - one ascent below: 1706 + 176 = 1882.
    assert_eq!(baselines(&composed), vec![896, 1359, 1422, 1652, 1882]);
}

#[test]
fn trailing_paragraph_stays_at_the_top_below_a_high_float() {
    let dir = TempDir::new("float-nopush");
    // The float fills the cell (the real-documents geometry - see
    // the first test's note).
    let body = outer(&format!("{}{}", floating_nested(400, 3800), para("TAIL")));
    let composed = fixture(&dir, &body);
    // L4: tblpY 400 >= ascent 176 -> TAIL anchors at the row
    // content top like CTRL (1359). The float still places: its
    // box top is 1183 + 400 = 1583.
    let strokes = horizontals(&composed);
    assert!(
        strokes.contains(&(607, 4417, 1583)),
        "the high float top filetto: {strokes:?}"
    );
    // F1 = 1583 + 10 + 176 = 1769, F2 = 1769 + 44 + 10 + 176 = 1999.
    assert_eq!(baselines(&composed), vec![896, 1359, 1359, 1769, 1999]);
}

#[test]
fn a_table_past_the_page_edge_shifts_left_to_it() {
    let dir = TempDir::new("float-clamp");
    // The floating table in the SECOND cell (column start 4000):
    // 612 + 4000 + 9000 > 11906 -> the clamp shifts it left so
    // the right border touches the PAGE edge: 11906 - 9000 = 2906.
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}{}</w:tc></w:tr></w:tbl>"#,
        ),
        para("CTRL"),
        floating_nested(53, 9000),
        para("TAIL")
    );
    let composed = fixture(&dir, &body);
    let strokes = horizontals(&composed);
    assert!(
        strokes.contains(&(2901, 11911, 1236)),
        "the page-edge clamp: {strokes:?}"
    );
}

#[test]
fn a_wide_float_renders_beyond_its_host_cell_unclipped() {
    let dir = TempDir::new("float-noclip");
    // A 6000-wide float in a 4000 cell: the in-flow LN2 clip
    // would cut everything past the cell's right border edge
    // (612 + 4000 + 10 = 4622); the float renders to 6617.
    let body = outer(&format!("{}{}", floating_nested(53, 6000), para("TAIL")));
    let composed = fixture(&dir, &body);
    let strokes = horizontals(&composed);
    assert!(
        strokes.contains(&(607, 6617, 1236)),
        "no host-cell clip on the float: {strokes:?}"
    );
}

#[test]
fn a_toplevel_tblppr_floats_with_the_declared_offsets() {
    let dir = TempDir::new("float-top");
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="53"/>"#,
            r#"<w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        para("TOP")
    );
    let composed = fixture(&dir, &body);
    // T28x-f supersedes the T28h nested-only scoping: a top-level
    // tblpPr in the vocabulary FLOATS - no Feature::Table reason
    // (the honest reason stays with the parser's out-of-vocabulary
    // shapes: the page anchors, the text wrapping). The TOP line
    // reads the ordinary in-flow anchor plus tblpY: b0 + bt + 53 +
    // ascent = 1412 (the in-flow value was 1359).
    if let FallbackDecision::Fallback(reasons) = &composed.decision {
        assert!(
            !reasons.iter().any(|r| r.feature == Feature::Table),
            "no Table reason for the floating table: {reasons:?}"
        );
    }
    assert_eq!(baselines(&composed), vec![896, 1412]);
}

#[test]
fn a_floating_row_splits_only_when_its_minimum_height_fits() {
    // L-FLOATMIN (R-32, `sonda202.py`, `sonda203.py`): a tall exact row
    // leaves about 1500 tw, then a row of ten paragraphs.
    let dir = TempDir::new("tfloating-min");
    let lines = |float: bool, min: u32| {
        let row = |height: &str, content: &str| {
            format!(
                concat!(
                    r#"<w:tr><w:trPr><w:trHeight {}/></w:trPr><w:tc><w:tcPr>"#,
                    r#"<w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#
                ),
                height, content
            )
        };
        let place = r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="1"/>"#;
        let content: String = (0..10).map(|n| para(&format!("R{n}"))).collect();
        let table = format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>{}"#,
                r#"<w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
                r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>{}{}</w:tbl>"#
            ),
            if float { place } else { "" },
            row(r#"w:val="13400" w:hRule="exact""#, &para("TOP")),
            row(&format!(r#"w:val="{min}""#), &content),
        );
        let composed = fixture(&dir, &(table + &para("END")));
        composed.document.pages[0].lines.len()
    };
    let (split, moved) = (lines(false, 2000), lines(true, 2000));
    assert!(split > 2, "a table in the flow splits the row");
    assert_eq!(moved, 2, "only the body text and the first row stay");
    assert_eq!(lines(true, 300), split, "a minimum that fits splits");
}

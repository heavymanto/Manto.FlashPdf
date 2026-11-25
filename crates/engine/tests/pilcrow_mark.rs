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

//! L1 tests of the paragraph-mark metrics (task T28m, law M1 -
//! DOCK-ADV series, ratifica differita alla revisione di serie).
//! The law comes from the T28m passo 0 probes
//! (`TMP\t28\t28m\passo0\both-renderers.txt`, LO vs our CLI on a
//! shared font): the single line of an EMPTY paragraph takes the
//! metrics of the paragraph MARK - the `w:pPr/w:rPr` direct run
//! formatting, resolved through the same cascade as any run, with
//! the mark winning over the style and the docDefaults. Measured:
//! LO moves the empty paragraph's line (and everything anchored
//! below it) by the full 9 pt vs 12 pt difference when the mark
//! declares sz 18; our pilcrow probe resolved `Run::default()` and
//! did not move.
//!
//! Fixture arithmetic (the tfloating probe-face numbers): 11 pt
//! gives ascent 176 / descent 44, 9 pt (mark sz 18) gives 144/36;
//! text top 720, b0 = 1173, bt = 10, host content top 1183, page
//! width 11906.
//!
//! RED stage: runtime - the pilcrow probe resolves the default run
//! (docDefaults 11 pt), so the empty paragraph's line sits at the
//! 11 pt anchors instead of the mark's 9 pt ones.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the tfloating fixture, verbatim (the table
/// style zeroes the cell spacing and sets single line).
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

/// An empty paragraph declaring a paragraph mark at 9 pt.
fn mark_paragraph() -> String {
    r#"<w:p><w:pPr><w:rPr><w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr></w:pPr></w:p>"#.to_string()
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

/// A two-column outer row: both cells carry the given content.
fn two_cell_row(cell0: &str, cell1: &str) -> String {
    format!(
        concat!(
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
        ),
        cell0, cell1
    )
}

fn outer(rows: String) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>{}</w:tbl>"#,
        ),
        rows
    )
}

fn fixture_with(dir: &TempDir, paragraphs: Vec<String>, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs,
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

fn fixture(dir: &TempDir, body: &str) -> Composed {
    fixture_with(dir, vec!["Body text".to_string()], body)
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
fn the_empty_paragraphs_line_takes_the_marks_metrics() {
    // M1 (the both-renderers probe): the empty paragraph opens the
    // document body - its single line anchors at text_top + the
    // MARK's ascent (720 + 144 = 864), not the docDefaults ascent
    // (720 + 176 = 896). LO moves the whole stack with the mark;
    // the pilcrow probe must resolve the mark run.
    let dir = TempDir::new("mark-body");
    let body = format!("{}{}", mark_paragraph(), para("AFTER"));
    let composed = fixture_with(&dir, Vec::new(), &body);
    assert_eq!(
        baselines(&composed).first(),
        Some(&864),
        "the empty paragraph's line anchors at the mark's 9 pt ascent: {:?}",
        baselines(&composed)
    );
}

#[test]
fn the_mark_never_touches_a_nonempty_paragraph() {
    // The mark is the formatting of the paragraph MARK - the
    // pilcrow alone. A paragraph with real runs keeps the run
    // metrics (the run's 11 pt baseline 896) whatever its
    // pPr/rPr declares: the mark must not leak into the shaped
    // lines.
    let dir = TempDir::new("mark-nonempty");
    let run = r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr><w:t xml:space="preserve">RUN</w:t></w:r>"#;
    let body = format!(
        r#"<w:p><w:pPr><w:rPr><w:sz w:val="18"/></w:rPr></w:pPr>{run}</w:p>"#,
        run = run
    );
    let composed = fixture_with(&dir, Vec::new(), &body);
    assert_eq!(
        baselines(&composed),
        vec![896],
        "the run keeps its own 11 pt metrics: {:?}",
        baselines(&composed)
    );
}

#[test]
fn the_cell_emptyparagraph_row_takes_the_marks_height() {
    // M1 inside a table (the ATT2 row-0 geometry): an outer table
    // whose row 0 holds one EMPTY paragraph per cell declaring the
    // 9 pt mark. Row 0: the pilcrow lines anchor at the content top
    // plus the mark ascent (1183 + 144 = 1327) and end at 1363, so
    // row 1 (b = 1363, bt 10, ascent 176) reads 1549 - not the 11 pt
    // pilcrow stack (1359/1403/1589) of the RED stage.
    let dir = TempDir::new("mark-cell");
    let table = outer(format!(
        "{}{}",
        two_cell_row(&mark_paragraph(), &mark_paragraph()),
        two_cell_row(&para("R1A"), &para("R1B")),
    ));
    let composed = fixture(&dir, &table);
    assert_eq!(
        baselines(&composed),
        vec![896, 1327, 1327, 1549, 1549],
        "row 0 takes the mark's 9 pt height, row 1 follows: {:?}",
        baselines(&composed)
    );
}

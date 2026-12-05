// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C5b (DOCX-NEW2 causa C5, verbale-c5.md par. 8): the RUN
//! properties of the `w:tblStylePr` conditions - selected by
//! `w:tblLook` - join the cell run resolution. Measured on the
//! golden stream: the MediumShading header renders `1 1 1 rg` +
//! Calibri-Bold (the firstRow `w:rPr`: bold + white), and the first
//! column renders bold in every row (the firstCol `w:rPr`, the
//! look's `firstColumn="1"`).
//!
//! The precedence is Word's: the conditional underlays the
//! paragraph-style chain and the direct run properties - a direct
//! `w:color` or `w:b` wins.
//!
//! RED stage: runtime - `w:tblStylePr` parses only its `w:shd`
//! (C5a); the rPr blocks are dropped, so the header renders black
//! on the dark fill and the first column stays regular.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const LOOK_ON: &str = concat!(
    r#"<w:tblLook w:firstColumn="1" w:firstRow="1" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="0" w:noVBand="1" w:val="04A0"/>"#,
);

/// The banded style with RUN conditions: firstRow carries bold +
/// white, firstCol bold (the MediumShading1-Accent1 shape).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Bande">"#,
            r#"<w:name w:val="Bande"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:tblStylePr w:type="firstRow">"#,
            r#"<w:rPr><w:b/><w:color w:val="FFFFFF"/></w:rPr>"#,
            r#"<w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="4F81BD"/></w:tcPr>"#,
            r#"</w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol">"#,
            r#"<w:rPr><w:b/></w:rPr>"#,
            r#"</w:tblStylePr>"#,
            r#"</w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn run(text: &str, color: Option<&str>) -> String {
    let c = match color {
        Some(hex) => format!(r#"<w:color w:val="{}"/>"#, hex),
        None => String::new(),
    };
    format!(
        concat!(r#"<w:r><w:rPr>{}</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#,),
        c, text
    )
}

fn cell(runs: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p>{}</w:p></w:tc>"#,
        ),
        runs
    )
}

fn table(rows: &[&str]) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Bande"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/>{}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>{}</w:tbl>"#,
        ),
        LOOK_ON,
        rows.iter()
            .map(|r| format!("<w:tr>{}</w:tr>", r))
            .collect::<String>()
    )
}

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut bold = FaceSpec::probe();
    bold.subfamily = "Bold".to_owned();
    dir.write("ProbeBold.ttf", &ttf(&bold));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The single run of one cell (row, column).
fn cell_run(composed: &engine::Composed, row: usize, col: usize) -> &engine::align::LineRun {
    &composed.tables[0].rows[row].cells[col].paragraphs[0].lines[0].runs[0]
}

#[test]
fn first_row_runs_render_white() {
    // The firstRow `w:rPr` (bold + FFFFFF): the header text renders
    // WHITE on the dark fill (the golden stream `1 1 1 rg`).
    let dir = TempDir::new("cond-firstrow");
    let rows = vec![
        cell(&run("head left", None)) + &cell(&run("head right", None)),
        cell(&run("body left", None)) + &cell(&run("body right", None)),
    ];
    let refs: Vec<String> = rows;
    let composed = compose(
        &dir,
        &table(&refs.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
    );
    assert_eq!(
        cell_run(&composed, 0, 0).color,
        pdf_out::Color {
            r: 1.0,
            g: 1.0,
            b: 1.0
        },
        "the header run renders white (the firstRow rPr)"
    );
    assert_eq!(
        cell_run(&composed, 1, 1).color,
        pdf_out::Color {
            r: 0.0,
            g: 0.0,
            b: 0.0
        },
        "the body run stays black"
    );
}

#[test]
fn first_column_runs_render_bold() {
    // The firstCol `w:rPr` (bold): the first column's runs resolve
    // to the BOLD face, the other columns to the regular one.
    let dir = TempDir::new("cond-firstcol");
    let rows = vec![
        cell(&run("head left", None)) + &cell(&run("head right", None)),
        cell(&run("body left", None)) + &cell(&run("body right", None)),
    ];
    let refs: Vec<String> = rows;
    let composed = compose(
        &dir,
        &table(&refs.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
    );
    let body_first = cell_run(&composed, 1, 0).font;
    let body_other = cell_run(&composed, 1, 1).font;
    assert_ne!(
        body_first, body_other,
        "the first column renders the bold face"
    );
    assert_ne!(
        cell_run(&composed, 0, 1).font,
        body_other,
        "the header's second column renders bold too (firstRow b)"
    );
}

#[test]
fn a_direct_run_color_wins_over_the_conditional() {
    // Word's precedence: the direct `w:color` of the run wins over
    // the conditional rPr.
    let dir = TempDir::new("cond-direct");
    let rows = vec![
        cell(&run("head left", Some("FF0000"))) + &cell(&run("head right", None)),
        cell(&run("body left", None)) + &cell(&run("body right", None)),
    ];
    let refs: Vec<String> = rows;
    let composed = compose(
        &dir,
        &table(&refs.iter().map(|s| s.as_str()).collect::<Vec<_>>()),
    );
    assert_eq!(
        cell_run(&composed, 0, 0).color,
        pdf_out::Color {
            r: 1.0,
            g: 0.0,
            b: 0.0
        },
        "the direct red wins over the conditional white"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the departing row's bottom border band (task
//! T28s-bis stadio 2b, I-08 amendment - ratifica differita alla
//! revisione di serie). The law comes from the T28s-bis black-box
//! probe `TMP\t28\t28s-bis\exit-borders.txt`: the paragraph
//! following a table reserves the departing row's EFFECTIVE bottom
//! band - `max(the table side the row faces, the cells' direct
//! `w:tcBorders` bottoms)` - measured by flipping the last row's
//! cell bottoms sz 4 -> 8 (the tail moves by the full 10 tw). The
//! real REN3 outer table (TableGrid with table-level `none` +
//! cell-level sz-4 bottoms) exposes the defect: our exit read the
//! table-level pile only and reserved 10 tw less than the golden
//! master (the -9.7 tw of `stroke-vs-body.txt`).
//!
//! RED stage: compile-time - `ComposedTableRow.border_bottom_tw`
//! does not exist.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of table_composition.rs (docDefaults Probe
/// 11 pt after=200 line=276, the Grigliatabella chain with
/// after=0 line=240, sz-4 table borders and the 108/0 margins).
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

fn cell(props: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>{}</w:tcPr>"#,
            r#"<w:p>{}</w:p></w:tc>"#,
        ),
        props,
        run("beta")
    )
}

/// One table: direct table borders `none` or the Grigliatabella
/// style, around one row of one cell with the given tcPr.
fn table(direct_none: bool, cell_props: &str) -> String {
    let borders = if direct_none {
        concat!(
            "<w:tblBorders>",
            r#"<w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            "</w:tblBorders>",
        )
    } else {
        ""
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/>{}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr>{}</w:tr></w:tbl>"#,
        ),
        borders,
        cell(cell_props)
    )
}

fn fixture(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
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

fn bottom(sz: &str) -> String {
    format!(
        r#"<w:tcBorders><w:bottom w:val="single" w:sz="{sz}" w:space="0" w:color="auto"/></w:tcBorders>"#
    )
}

#[test]
fn cell_bottom_joins_the_row_band_under_a_none_table() {
    // The REN3 outer shape: table-level `none`, cell bottom sz 4
    // -> the row's band is 10 tw (0.5 pt), not the table's 0.
    let dir = TempDir::new("exitband-none4");
    let composed = fixture(&dir, &table(true, &bottom("4")));
    assert_eq!(composed.tables[0].rows[0].border_bottom_tw, 10);
}

#[test]
fn cell_bottom_band_scales_with_the_width() {
    // sz 8 -> 20 tw (the probe: the tail moves by the full width).
    let dir = TempDir::new("exitband-none8");
    let composed = fixture(&dir, &table(true, &bottom("8")));
    assert_eq!(composed.tables[0].rows[0].border_bottom_tw, 20);
}

#[test]
fn table_side_stands_when_no_cell_declares() {
    // The Grigliatabella side (sz 4 = 10) with no cell borders.
    let dir = TempDir::new("exitband-side");
    let composed = fixture(&dir, &table(false, ""));
    assert_eq!(composed.tables[0].rows[0].border_bottom_tw, 10);
}

#[test]
fn the_band_is_the_max_of_side_and_cells() {
    // Table side 10, cell 20 -> 20.
    let dir = TempDir::new("exitband-max");
    let composed = fixture(&dir, &table(false, &bottom("8")));
    assert_eq!(composed.tables[0].rows[0].border_bottom_tw, 20);
}

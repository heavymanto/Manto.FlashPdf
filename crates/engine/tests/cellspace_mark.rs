// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-SSIM-102 (law L-CELLSPACE-MARK, `TMP\l-ssim-102\verbale.md`):
//! a CELL paragraph made only of spaces reads the metrics of its own
//! paragraph mark, as a mark-only paragraph does - LibreOffice gives
//! the blank paragraph the mark's line box, while the T30c exemption
//! kept the spaces' own 9 pt box and ignored the 12 pt mark.
//!
//! The probe (`TMP\l-ssim-102\probe`, both renderers, the real
//! defect shape): a text paragraph followed by a spaces-only one
//! whose run is 9 pt and whose mark is 24 pt. The row of the spaces
//! paragraph reads the mark's full single (the mark-only twin of the
//! same cell measures the same 38.45 pt step on both engines); our
//! engine read the 9 pt box and lost 17.25 pt. The body keeps the
//! T30c law (a spaces run never drives a body line - ratified).
//!
//! Probe face: A = 176 tw, D = 44 tw, single 220 tw at 11 pt. The
//! mark at 24 pt rides single 480 tw.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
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
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// A spaces-only cell paragraph: a 9 pt run of five spaces, the
/// paragraph mark at 24 pt (the verbale's defect shape).
fn spaces_para() -> String {
    concat!(
        r#"<w:p><w:pPr>"#,
        r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
        r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="48"/><w:szCs w:val="48"/></w:rPr>"#,
        r#"</w:pPr><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
        r#"<w:t xml:space="preserve">     </w:t></w:r></w:p>"#,
    )
    .to_string()
}

fn text_para(marker: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        marker,
    )
}

fn table(cell: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4500"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/>"#,
            r#"<w:tcBorders>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tcBorders></w:tcPr>{}</w:tc></w:tr>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p/></w:tc></w:tr>"#,
            r#"</w:tbl>"#,
        ),
        cell,
    )
}

fn compose_body(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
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

fn grid_ys(table: &pdf_out::RenderTable) -> Vec<i32> {
    let mut ys: Vec<i32> = table
        .horizontals
        .iter()
        .map(|stroke| stroke.top_tw.get())
        .collect();
    ys.sort_unstable();
    ys.dedup();
    ys
}

fn grid_deltas(composed: &engine::Composed, index: usize) -> Vec<i32> {
    let grid = grid_ys(&composed.document.pages[0].tables[index]);
    grid.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn a_spaces_only_cell_paragraph_reads_its_own_mark() {
    // The row holds the text paragraph and the spaces paragraph. The
    // cell's height is the sum of both line boxes; the spaces line
    // reads the 24 pt mark (single 480 tw) - the same cell with a
    // mark-only paragraph in place of the spaces paragraph is the
    // control. Both must yield the same row height.
    let dir = TempDir::new("cellspace-mark-spaces");
    let spaces = compose_body(
        &dir,
        &table(&format!("{}{}", text_para("uno"), spaces_para())),
    );
    let dir = TempDir::new("cellspace-mark-control");
    let control = compose_body(
        &dir,
        &table(&format!(
            "{}{}",
            text_para("uno"),
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="48"/><w:szCs w:val="48"/></w:rPr></w:pPr></w:p>"#,
        )),
    );
    let spaces_row = grid_deltas(&spaces, 0);
    let control_row = grid_deltas(&control, 0);
    assert_eq!(
        spaces_row, control_row,
        "a spaces-only cell paragraph reads its own mark like a mark-only one: spaces {:?} vs control {:?}",
        spaces_row, control_row
    );
}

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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the cell vertical alignment through the engine
//! pipeline (task T28f, DOCK-ADV series - ratifica differita alla
//! revisione di serie). The laws come from the T28f passo 0 probes
//! (`TMP\t28\t28f\passo0\verbale-passo0.md`), on the probe-face
//! numbers of the T17e/T28k fixture (text left 720, body baseline
//! 896, outer left 612, b0 = 1173, bt = 10, ascent = 176,
//! descent = 44; the in-cell paragraph step is D + A = 220):
//!
//! - **VF1**: `vAlign=center` shifts the cell's stack by
//!   `floor((box - stack) / 2)` inside the row's content box - a
//!   two-paragraph driver (stack 440) centers a one-line cell
//!   (stack 220) by `floor(220/2) = 110`: the A line moves from
//!   the natural 1359 to 1469;
//! - **VF4**: a `w:vAlign` cell discharges the honest
//!   `Feature::Table` reason end-to-end (the decision stays
//!   `Convert`).
//!
//! RED stage: runtime - the parser notes `Feature::Table` for
//! `w:vAlign` (the decision is a Fallback) and the centered cell
//! places at its natural anchor 1359.

mod support;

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

/// The outer table: grid [4000, 4000], one row; cell 0 carries the
/// vAlign under test with one line, cell 1 drives the height with
/// two paragraphs.
fn valign_table(val: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
            r#"<w:vAlign w:val="{}"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}{}</w:tc>"#,
            r#"</w:tr></w:tbl>"#,
        ),
        val,
        para("A"),
        para("D1"),
        para("D2")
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
fn valign_center_shifts_the_cell_stack_end_to_end() {
    let dir = TempDir::new("valign-center");
    let composed = fixture(&dir, &valign_table("center"));
    // The driver: two paragraphs at the in-cell step D + A = 220 ->
    // 1359, 1579 (stack 440); the centered one-line cell (stack
    // 220) reads floor((440 - 220) / 2) = 110 below its natural
    // anchor: 1359 + 110 = 1469 (law VF1, continuous centering).
    assert_eq!(baselines(&composed), vec![896, 1359, 1469, 1579]);
}

#[test]
fn valign_discharges_the_table_reason_end_to_end() {
    let dir = TempDir::new("valign-honest");
    let composed = fixture(&dir, &valign_table("center"));
    assert!(
        !matches!(composed.decision, FallbackDecision::Fallback(_)),
        "a vAlign cell is inside the vocabulary: {:?}",
        composed.decision
    );
}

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

//! L1 tests of the floating table's exit reserve (task T28m, law
//! M3 - DOCK-ADV series, ratifica differita alla revisione di
//! serie). The law comes from the T28m passo 0 probes
//! (`TMP\t28\t28m\passo0\reserve-probe.txt`, LO vs our CLI on a
//! shared font, a six-row float with an empty vs a text trailing
//! paragraph):
//!
//! - M3b: the row's exit reserves the float's FOOTPRINT alone -
//!   the paragraph after the outer table anchors at the footprint
//!   end, identically with an empty or a text trailing paragraph
//!   (LO: the body line top = the float's content bottom);
//! - M3c: the EMPTY trailing paragraph after a floating table
//!   collapses (the LN4 pattern of the in-flow nesting) - it adds
//!   no line below the footprint. Measured: our stack kept one
//!   12 pt line under the float (+268 tw on the body anchor);
//! - M3a (declared lacuna): a trailing paragraph WITH TEXT wraps
//!   BESIDE the float when there is room (LO measured it at the
//!   row content top, past the float's right edge) - outside the
//!   perimeter, zero instances in the acts (their trailing
//!   paragraphs are empty). The push-below of the T28h law L4
//!   stays the safe approximation for the text case.
//!
//! Fixture arithmetic (the tfloating probe-face numbers): ascent
//! 176 / descent 44, text top 720, outer left 612, b0 = 1173,
//! bt = 10, host content top 1183; the float (tblpY 53, filling
//! width 3800): top filetto 1236, F1 = 1422, F2 = 1652, content
//! bottom 1696, footprint end 1706; CTRL = 1183 + 176 = 1359.
//!
//! RED stage: runtime - the empty trailing paragraph still
//! reserves its pilcrow line below the footprint (the T28h "no
//! LN4 collapse after a floating table"), so the next row anchors
//! one line lower (2112 instead of 1892).

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the tfloating fixture, verbatim.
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

/// The nested floating table of the tfloating fixture: one column,
/// two rows, tblpY 53, the filling width 3800.
fn floating_nested() -> String {
    let row = |text: &str| {
        format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="3800" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            ),
            para(text)
        )
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="53"/>"#,
            r#"<w:tblW w:w="3800" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3800"/></w:tblGrid>{}{}</w:tbl>"#,
        ),
        row("F1"),
        row("F2")
    )
}

/// The two-column outer table: row 0 hosts the float plus the given
/// trailing paragraph in cell 0 and CTRL in cell 1; row 1 carries
/// one text paragraph per cell (the row-height observer).
fn outer(trailing: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        floating_nested(),
        trailing,
        para("CTRL"),
        para("R1A"),
        para("R1B")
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
fn the_empty_trailing_paragraph_after_a_float_collapses() {
    // M3b/M3c (the reserve probe, tail-empty variant): the host row
    // reserves the float's footprint alone - the empty trailing
    // paragraph collapses, adds no line below the footprint. Row 1
    // anchors at the footprint end 1706 (plus bt 10 and ascent 176:
    // 1892), not one pilcrow line lower (1882 + 44 = 1926, 2112).
    let dir = TempDir::new("float-empty-tail");
    let composed = fixture(&dir, &outer(r#"<w:p/>"#));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1422, 1652, 1892, 1892],
        "the exit reserve is the footprint alone: {:?}",
        baselines(&composed)
    );
}

#[test]
fn a_text_trailing_paragraph_keeps_the_push_below_the_float() {
    // M3a is a declared lacuna: LO wraps a text trailing paragraph
    // BESIDE the float when there is room; we keep the T28h law L4
    // push-below (the safe over-approximation, zero real
    // instances). The float fills the cell here (3800 over a 3784
    // content box), so even LO pushes: TAIL anchors one ascent
    // below the footprint end (1706 + 176 = 1882) and row 1 reads
    // 1926 + 10 + 176 = 2112. This pin survives the M3c change.
    let dir = TempDir::new("float-text-tail");
    let composed = fixture(&dir, &outer(&para("TAIL")));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1422, 1652, 1882, 2112, 2112],
        "the text trailing paragraph keeps the L4 push: {:?}",
        baselines(&composed)
    );
}

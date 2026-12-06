// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, law L-TFFLOATX, `TMP\g3\verbale-c3c-tfpush.md`): the
//! border X of a FLOATING table with a resolved `w:tblStyle`
//! reference. The in-flow law subtracts the first cell margin
//! (`left_offset = ind - cellMar`, the letter's no-ref float and
//! every in-flow table); a float whose style reference RESOLVES
//! anchors at the filo plus the indent - L2-035's golden draws
//! its first filetto AT the filo (1412 of a 1417 margin), not at
//! filo-108.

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
            r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Griglia">"#,
            r#"<w:name w:val="Table Grid"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#
        ),
        support::W_NS
    )
}

/// One table: floating or in-flow, with the `w:tblStyle`
/// reference, one cell with a text run.
fn table(floating: bool) -> String {
    let float = if floating {
        r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="0" w:tblpY="45"/>"#
    } else {
        ""
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Griglia"/>"#,
            r#"{}"#,
            r#"<w:tblW w:w="6000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>cellola</w:t></w:r></w:p></w:tc></w:tr>"#,
            r#"</w:tbl>"#
        ),
        float,
    )
}

fn compose_table(tag: &str, floating: bool) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&table(floating))
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The X of the table's first cell text (the first placed run of
/// the page's lines).
fn first_text_x(composed: &engine::Composed) -> i32 {
    composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .map(|run| run.x_tw.get())
        .min()
        .expect("the table text renders")
}

#[test]
fn a_floating_table_with_a_resolved_style_ref_anchors_at_the_filo() {
    // L-TFFLOATX (L2-035): the IN-FLOW table with a resolved
    // reference keeps the cellMar subtraction (border at
    // filo - 108, the text at the filo); the FLOAT with the same
    // resolved reference anchors its border AT the filo (the text
    // at filo + cellMar). The float drops the subtraction.
    let floating = compose_table("c3c-floatx-ref", true);
    let in_flow = compose_table("c3c-floatx-inflow", false);
    let x_float = first_text_x(&floating);
    let x_flow = first_text_x(&in_flow);
    assert_eq!(
        x_float - x_flow,
        108,
        "the float's border sits at the filo, the in-flow's at filo - cellMar: \
         float text {x_float}, in-flow text {x_flow}"
    );
    assert_eq!(
        x_float, 830,
        "the floating cell text starts at filo + cellMar + the 2tw origin bias: {x_float}"
    );
    assert_eq!(
        x_flow, 722,
        "the in-flow cell text starts at the filo + the 2tw origin bias: {x_flow}"
    );
}

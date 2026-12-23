// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c/G3 (law L-TBLIND-UNIFIED, verbale
//! `TMP\g3\recon-tblind\verbale.md`): the border X of a FLOATING
//! table with a resolved `w:tblStyle` reference. ERRATA of the
//! original L-TFFLOATX reading (C3c, measured on L2-035): "a float
//! whose reference resolves anchors at the filo plus the resolved
//! indent, no cellMar subtraction, in every mode" was an inference
//! from a MODE-15 document - there the unified law already puts the
//! border at the filo (plus `tblpX`) without any reference
//! condition. The reconciled law (the 47-variant matrix and the
//! letter probes):
//!
//! - a TOP-LEVEL float ignores the declared and the chain `tblInd`
//!   (the g_ind200 probe on the 013749590 letter: LibreOffice does
//!   not move) - only `tblpX` shifts it;
//! - the cellMar subtraction is the LEGACY behaviour
//!   (`compatibilityMode` absent or <= 14; the L2-025 falsification:
//!   a mode-14 float mutated to 15 shifts by exactly the cellMar);
//! - the same table IN FLOW keeps the measured in-flow laws: the
//!   chain indent honored in both modes (V12), the cellMar
//!   subtraction legacy-only (V02/V04).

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
            r#"<w:tblPr><w:tblInd w:w="300" w:type="dxa"/>"#,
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

fn compose_table(tag: &str, floating: bool, mode: Option<u32>) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(&table(floating))
        .with_styles(&styles());
    if let Some(mode) = mode {
        spec = spec.with_settings(&format!(
            concat!(
                r#"<w:settings xmlns:w="{}">"#,
                r#"<w:compat><w:compatSetting w:name="compatibilityMode""#,
                r#" w:uri="http://schemas.microsoft.com/office/word" w:val="{}"/>"#,
                r#"</w:compat></w:settings>"#
            ),
            support::W_NS,
            mode
        ));
    }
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
fn a_floating_table_with_a_resolved_style_ref_follows_the_unified_law() {
    // ERRATA (G3 L-TBLIND-UNIFIED, verbale
    // `TMP\g3\recon-tblind\verbale.md` par. 1/4.3, repin of the
    // original L-TFFLOATX expectation): the reference resolving
    // changes NOTHING on a top-level float - the chain tblInd 300
    // of Griglia moves the IN-FLOW border (V12: honored in both
    // modes) while the float stays at the filo + tblpX (the
    // g_ind200 probe on the letter: LibreOffice does not move),
    // and the cellMar subtraction lives only in the legacy modes
    // (the L2-025 falsification). Expected, margins 720, cellMar
    // 108, bias 2:
    // - legacy in-flow: border 720+300-108, text +108+2 = 1022;
    // - legacy float:   border 720-108,     text +108+2 = 722;
    // - mode-15 in-flow: border 720+300,    text +108+2 = 1130;
    // - mode-15 float:   border 720,        text +108+2 = 830.
    let legacy_flow = compose_table("c3c-floatx-inflow-legacy", false, None);
    let legacy_float = compose_table("c3c-floatx-float-legacy", true, None);
    assert_eq!(
        first_text_x(&legacy_flow),
        1022,
        "the legacy in-flow border subtracts the cellMar under the chain indent"
    );
    assert_eq!(
        first_text_x(&legacy_float),
        722,
        "the legacy float ignores the chain indent and subtracts the cellMar"
    );
    let m15_flow = compose_table("c3c-floatx-inflow-m15", false, Some(15));
    let m15_float = compose_table("c3c-floatx-float-m15", true, Some(15));
    assert_eq!(
        first_text_x(&m15_flow),
        1130,
        "the mode-15 in-flow border keeps the chain indent without the subtraction"
    );
    assert_eq!(
        first_text_x(&m15_float),
        830,
        "the mode-15 float sits at the filo plus tblpX, the chain indent inert"
    );
}

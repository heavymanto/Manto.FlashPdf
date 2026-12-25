// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-TBLIND-UNIFIED, verbale
//! `TMP\g3\recon-tblind\verbale.md` - the reconciliation of RENDER
//! L-TBLIND-M15 and GEOM L-TORIG): the table border X under
//! `compatibilityMode` x `tblInd` x style resolvability, measured on
//! the 47-variant LO matrix (`matrix.csv`, the probe fixtures of
//! `matrix_probe.py`).
//!
//! The unified law, in-flow tables:
//!
//! ```text
//! border = filo + ind_eff - cm_eff - [mode <= 14]   when ind is declared
//! border = filo                                     when it is not (any mode)
//! text   = border + cm_eff                          (once, always)
//! ```
//!
//! G3 errata (law L-FILETTO-INSET, `TMP\g3\tblind-direct\
//! verbale-passo0.md`): from mode 15 the in-flow TEXT pads
//! `max(f, f/2 + cm_eff)` past the border - `f` the cell's left
//! filetto width (10 tw on the sz-4 fixtures, so the rows below
//! carry `+ 5`); the border formulas and every mode <= 14 row are
//! unchanged.
//!
//! - a `w:tblStyle` reference RESOLVES only toward an existing table
//!   style that carries `w:name` (an unnamed `w:customStyle` loses
//!   the whole chain: neither its ind nor its cellMar, V09/V10);
//! - `compatibilityMode >= 15` switches the cellMar subtraction off
//!   (V02/V04/V12 at mode 15: the border sits at filo + ind);
//! - an absent indent places the border at the filo in every mode
//!   (V05: a direct cellMar never moves it - pin of non-regression);
//! - the chain indent is honored in both modes (V12).
//!
//! The float half (the letter 013749590 and L2-025, verbale par. 4):
//! a TOP-LEVEL float ignores `tblInd` and gates the same cellMar
//! subtraction on the mode - `border = filo + tblpX - cm-[mode<=14]`,
//! `text = border + cm` once.
//!
//! Errata (law L-HALFPEN, R-39, `TMP\confronto\sonde\sonda78.py` to
//! `sonda81.py`): the border moves too, by half the pen of the first
//! left border. The older verbale read those 5 tw as stroke
//! quantization; they scale with the pen, so they are placement.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The text column left edge: Letter page, the builder's default
/// 720 margins (the law is filo-relative; the probe fixture of the
/// verbale used 1440 - same law, different constant).
const FILO: i32 = 720;

/// The ECMA left cellMar the TableNormal default declares.
const CM: i32 = 108;

/// The 2-tw origin bias every placed run carries (`place_line`).
const BIAS: i32 = 2;

/// The sz-4 left filetto of the fixture borders (0.5 pt = 10 tw).
const FILETTO: i32 = 10;

/// Half that pen: the step of the whole table (law L-HALFPEN).
const HALF: i32 = FILETTO / 2;

/// G3 (law L-FILETTO-INSET errata of the mode-15 text expectations,
/// verbale `TMP\g3\tblind-direct\verbale-passo0.md` par. 3): from
/// compatibilityMode 15 the in-flow cell text pads `max(f, f/2 + cm)`
/// past the border - the `f/2 + cm` branch is the +5 tw this matrix
/// originally quantized away as "mode-15 stroke offset" (the herm4
/// probe measures it to the twip: a chain cm 108 under the sz-4
/// filetto pads 113). The mode <= 14 rows keep `P = cm`.
fn pad15(cm: i32) -> i32 {
    FILETTO.max(FILETTO / 2 + cm)
}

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
            r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            // a0: NAMED, chain cellMar 115 left/right (V07/V08/V09).
            r#"<w:style w:type="table" w:styleId="a0">"#,
            r#"<w:name w:val="a0"/><w:basedOn w:val="TableNormal"/>"#,
            r#"<w:tblPr><w:tblCellMar><w:left w:w="115" w:type="dxa"/>"#,
            r#"<w:right w:w="115" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#,
            // a0x: the SAME declarations but UNNAMED (w:customStyle
            // without w:name, V09/V10) - the chain must be lost.
            r#"<w:style w:type="table" w:customStyle="1" w:styleId="a0x">"#,
            r#"<w:basedOn w:val="TableNormal"/>"#,
            r#"<w:tblPr><w:tblCellMar><w:left w:w="115" w:type="dxa"/>"#,
            r#"<w:right w:w="115" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#,
            // a0ind: NAMED, chain-only tblInd 300 (V12/V13).
            r#"<w:style w:type="table" w:styleId="a0ind">"#,
            r#"<w:name w:val="a0ind"/><w:basedOn w:val="TableNormal"/>"#,
            r#"<w:tblPr><w:tblInd w:w="300" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:left w:w="115" w:type="dxa"/>"#,
            r#"<w:right w:w="115" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#
        ),
        support::W_NS
    )
}

/// The settings part of one compatibility mode: `None` keeps the
/// part absent (the NS column of the matrix - the legacy behaviour).
fn settings(mode: Option<u32>) -> Option<String> {
    mode.map(|mode| {
        format!(
            concat!(
                r#"<w:settings xmlns:w="{}">"#,
                r#"<w:compat><w:compatSetting w:name="compatibilityMode""#,
                r#" w:uri="http://schemas.microsoft.com/office/word" w:val="{}"/>"#,
                r#"</w:compat></w:settings>"#
            ),
            support::W_NS,
            mode
        )
    })
}

const BORDERS: &str = concat!(
    r#"<w:tblBorders>"#,
    r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"</w:tblBorders>"#
);

/// The `w:tblPr` of one matrix variant (the probe's `tblpr()`).
fn tblpr(style: Option<&str>, ind: Option<i32>, cm: Option<i32>) -> String {
    let style = style
        .map(|id| format!(r#"<w:tblStyle w:val="{id}"/>"#))
        .unwrap_or_default();
    let ind = ind
        .map(|tw| format!(r#"<w:tblInd w:w="{tw}" w:type="dxa"/>"#))
        .unwrap_or_default();
    let cm = cm
        .map(|tw| {
            format!(
                concat!(
                    r#"<w:tblCellMar><w:left w:w="{}" w:type="dxa"/>"#,
                    r#"<w:right w:w="{}" w:type="dxa"/></w:tblCellMar>"#
                ),
                tw, tw
            )
        })
        .unwrap_or_default();
    format!(
        concat!(
            r#"{}<w:tblW w:w="6000" w:type="dxa"/>{}"#,
            r#"{}<w:tblLayout w:type="fixed"/>{}"#,
        ),
        style, ind, BORDERS, cm,
    )
}

/// The 2-column probe table: CELLTEXT in the first cell.
fn table(tblpr: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{}{}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>CELLTEXT</w:t></w:r></w:p></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>X</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        ),
        tblpr,
        // tblLook: no conditional format selected (the probe's 0400).
        r#"<w:tblLook w:val="0400" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/>"#,
    )
}

fn compose(tag: &str, body: &str, mode: Option<u32>) -> Composed {
    compose_with(tag, body, mode, &[])
}

fn compose_with(tag: &str, body: &str, mode: Option<u32>, paragraphs: &[&str]) -> Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec {
        page: (12240, 15840),
        paragraphs: paragraphs.iter().map(|text| (*text).to_string()).collect(),
        extra_body: body.to_string(),
        styles_xml: Some(styles()),
        ..DocxSpec::a4(&[])
    };
    if let Some(xml) = settings(mode) {
        spec = spec.with_settings(&xml);
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The table's left border edge: the leftmost vertical filetto.
fn border_x(composed: &Composed) -> i32 {
    composed.document.pages[0]
        .tables
        .iter()
        .flat_map(|table| &table.verticals)
        .map(|stroke| stroke.x_tw.get())
        .min()
        .expect("the table draws its filetti")
}

/// The first cell's text start: the leftmost run of the page.
fn text_x(composed: &Composed) -> i32 {
    composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .map(|run| run.x_tw.get())
        .min()
        .expect("the cell text renders")
}

#[test]
fn the_unified_ind_law_matrix() {
    // (tag, tblPr, compatibility mode, expected border, expected
    // text) - the expected values are the unified law applied to the
    // probe fixtures, the LO numbers of `matrix.csv` minus the
    // mode-15 stroke quantization (LO draws the stroke 0.3 pt inside
    // the box).
    let matrix: Vec<(&str, String, Option<u32>, i32, i32)> = vec![
        // V02, direct ind -572: the cellMar subtraction is legacy.
        (
            "V02 ind -572 legacy",
            tblpr(None, Some(-572), None),
            None,
            FILO - 572 - CM,
            FILO - 572 - CM + CM + BIAS,
        ),
        (
            "V02 ind -572 mode 15",
            tblpr(None, Some(-572), None),
            Some(15),
            FILO - 572 + HALF,
            FILO - 572 + pad15(CM) + BIAS,
        ),
        // V04, direct ind 0: the same gate at the filo.
        (
            "V04 ind 0 legacy",
            tblpr(None, Some(0), None),
            None,
            FILO - CM,
            FILO + BIAS,
        ),
        (
            "V04 ind 0 mode 15",
            tblpr(None, Some(0), None),
            Some(15),
            FILO + HALF,
            FILO + pad15(CM) + BIAS,
        ),
        // V05, direct cm 70 but NO ind: the border stays at the
        // filo in every mode (the ind-absent rule wins over cm).
        (
            "V05 cm 70 no ind legacy",
            tblpr(None, None, Some(70)),
            None,
            FILO - HALF,
            FILO - HALF + 70 + BIAS,
        ),
        (
            "V05 cm 70 no ind mode 15",
            tblpr(None, None, Some(70)),
            Some(15),
            FILO + HALF,
            FILO + pad15(70) + BIAS,
        ),
        // V09, UNNAMED style: the chain is lost - no ind (filo) and
        // the default cellMar in the text, in every mode.
        (
            "V09 unnamed style legacy",
            tblpr(Some("a0x"), None, None),
            None,
            FILO - HALF,
            FILO - HALF + CM + BIAS,
        ),
        (
            "V09 unnamed style mode 15",
            tblpr(Some("a0x"), None, None),
            Some(15),
            FILO + HALF,
            FILO + pad15(CM) + BIAS,
        ),
        // V12, chain ind 300 through the NAMED a0ind: honored in
        // both modes, the cm 115 of the chain subtracting legacy-only.
        (
            "V12 chain ind 300 legacy",
            tblpr(Some("a0ind"), None, None),
            None,
            FILO + 300 - 115,
            FILO + 300 - 115 + 115 + BIAS,
        ),
        (
            "V12 chain ind 300 mode 15",
            tblpr(Some("a0ind"), None, None),
            Some(15),
            FILO + 300 + HALF,
            FILO + 300 + pad15(115) + BIAS,
        ),
    ];
    let mut failures = Vec::new();
    for (tag, tblpr, mode, border, text) in matrix {
        let composed = compose(tag, &table(&tblpr), mode);
        let got_border = border_x(&composed);
        let got_text = text_x(&composed);
        if got_border != border {
            failures.push(format!(
                "{tag}: border {got_border}, the law wants {border}"
            ));
        }
        if got_text != text {
            failures.push(format!("{tag}: text {got_text}, the law wants {text}"));
        }
    }
    assert!(
        failures.is_empty(),
        "the unified law matrix: {}",
        failures.join("; ")
    );
}

/// The letter-shaped float of the verbale par. 4: top-level
/// `w:tblpPr`, no style reference, a DECLARED `tblInd` (inert) and
/// `tblpX` -176.
fn float_table(ind: i32) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>"#,
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="-176" w:tblpY="94"/>"#,
            r#"<w:tblW w:w="6000" w:type="dxa"/>"#,
            r#"<w:tblInd w:w="{}" w:type="dxa"/>"#,
            r#"{}<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>CELLTEXT</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        ),
        ind, BORDERS,
    )
}

#[test]
fn the_top_level_float_ignores_tblind_and_gates_the_cellmar_on_the_mode() {
    // The float half of the unified law: `border = filo + tblpX -
    // cm-[mode<=14]` with `tblInd` INERT (the g_ind200 probe of the
    // verbale: LibreOffice does not move), and the text one cellMar
    // right of the border - once.
    let m15 = compose_with(
        "tblind-float-m15",
        &float_table(200),
        Some(15),
        &["Body text"],
    );
    assert_eq!(
        border_x(&m15),
        FILO - 176 - HALF,
        "mode 15: the float border is the filo plus tblpX, the declared tblInd is inert"
    );
    assert_eq!(
        text_x(&m15),
        FILO - 176 - HALF + CM + BIAS,
        "mode 15: the float text sits one cellMar right of the border"
    );
    let legacy = compose_with(
        "tblind-float-legacy",
        &float_table(200),
        None,
        &["Body text"],
    );
    assert_eq!(
        border_x(&legacy),
        FILO - 176 - CM - HALF,
        "legacy mode: the float border subtracts the cellMar (L2-025)"
    );
    assert_eq!(
        text_x(&legacy),
        FILO - 176 - CM - HALF + CM + BIAS,
        "legacy mode: the float text sits one cellMar right of the border"
    );
}

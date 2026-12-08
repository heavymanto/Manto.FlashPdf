// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the solid cell shading through the engine (G3 batch
//! 1, law L-SOLIDSHD of `TMP\g3\diag-render\verbale.md` §L4):
//! `w:shd w:val="solid"` in `w:tcPr` fills the cell's row band with
//! the `w:color` color (`auto` -> black) - the `w:fill` attribute
//! never participates. End to end on the probe face; the vocabulary
//! has its own suite in `docx-model` (tests/solid_shd.rs).
//!
//! Measured ground (the verbale, L2-025): LibreOffice draws the
//! black bar `re(32.9; 763.0; 537.0 x 46.5)` behind the white-on-black
//! title (SSIM of the band 0.037 against our empty rendering); the
//! `solid -> clear` mutant drops the bar in LO while the seven yellow
//! fills stay - under `solid` the fill attribute never paints.
//!
//! RED stage: runtime - the parser keeps the honest `Feature::Table`
//! reason on the non-clear val and no fill reaches the render table,
//! so `fills` is empty today.

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::Color;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of `table_banding.rs`: probe docDefaults plus
/// the Grigliatabella border grid the fill band hangs on.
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

/// One one-row table whose single cell carries the given raw
/// `w:shd` in its `w:tcPr`.
fn shaded_table(shd: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
            r#"{}"#,
            r#"</w:tcPr><w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">Titolo</w:t></w:r></w:p></w:tc></w:tr>"#,
            r#"</w:tbl>"#,
        ),
        shd,
    )
}

fn compose(dir: &TempDir, shd: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(&shaded_table(shd))
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn solid_shd_paints_the_cell_band_black() {
    // Law L-SOLIDSHD: `val="solid"` with `w:color="auto"` fills the
    // cell's row band BLACK - the L2-025 bar (white title on black
    // band, `re(32.9; 763.0; 537.0 x 46.5)` in the golden). The
    // `w:fill="FFFF00"` attribute never participates: exactly one
    // fill, and it is black, never yellow.
    let dir = TempDir::new("solidshd-black");
    let composed = compose(
        &dir,
        r#"<w:shd w:val="solid" w:color="auto" w:fill="FFFF00"/>"#,
    );
    let fills = &composed.document.pages[0].tables[0].fills;
    assert_eq!(
        fills.len(),
        1,
        "the solid shading paints one fill over the cell band"
    );
    assert_eq!(
        fills[0].color,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0
        },
        "auto color is black (byte/255 of Color{{0,0,0}}), the yellow fill never paints"
    );
    assert!(
        fills[0].x1_tw.get() > fills[0].x0_tw.get(),
        "a non-degenerate band"
    );
    assert!(
        fills[0].y1_tw.get() > fills[0].y0_tw.get(),
        "a non-degenerate band"
    );
}

#[test]
fn clear_shd_still_paints_the_declared_fill() {
    // Regression pin (law L6 of T17e, unchanged): `val="clear"` with
    // a hex `w:fill` keeps painting that fill - the control that the
    // new solid branch does not disturb the existing behavior.
    let dir = TempDir::new("solidshd-clear");
    let composed = compose(
        &dir,
        r#"<w:shd w:val="clear" w:color="auto" w:fill="FFFF00"/>"#,
    );
    let fills = &composed.document.pages[0].tables[0].fills;
    assert_eq!(fills.len(), 1);
    assert_eq!(
        fills[0].color,
        Color {
            r: 1.0,
            g: 1.0,
            b: 0.0
        },
        "clear + hex fill paints the declared yellow (T17e pin)"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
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

//! L1 tests of the automatic text contrast on dark cell backgrounds
//! (G3, law L-AUTOCONTRAST of `TMP\g3\diag-c2\verbale.md` §2.3): a
//! run whose color is `auto` (or absent) inside a cell whose
//! EFFECTIVE background is dark renders WHITE; on a light background
//! it stays black. Explicit run colors never invert.
//!
//! Measured ground (the verbale, L2-025 falsification probes):
//!
//! | variant | white px | reading |
//! |---|---|---|
//! | ctrl (solid color=auto fill=auto) | 3795 | black banner, WHITE text |
//! | v2 run `w:color=000000` explicit | 0 | black text on black (invisible) |
//! | v3 solid color=FFFF00 | 35087* | yellow banner, black text |
//! | v4 clear + fill=000000 | 3795 | black banner, WHITE text |
//!
//! \* yellow in grayscale > 200: `solid` fills with the pattern color
//! (L-SOLIDSHD, unchanged) and the yellow background is LIGHT, so the
//! auto text stays black - the inversion follows the DARK effective
//! background, never the mere presence of a shading.
//!
//! Threshold (measured, `TMP\g3\autocontrast\probe_threshold*.py`,
//! LO 26.2.6.3 black-box): the decision reads the gamma-corrected
//! relative luminance Y = 0.2126 R + 0.7152 G + 0.0722 B (linearized
//! sRGB) with the flip bracketed between 9E9E9E (Y = 0.3419, white
//! text) and 9F9F9F (Y = 0.3467, black text); the no-gamma weighted
//! mean is falsified by 00FF00 (L = 149.7 below the gray flip, yet
//! black text), the plain mean by the primaries. The implementation
//! takes the bracket midpoint 0.3443.
//!
//! RED stage: runtime - the auto run fills black everywhere today
//! (`fill_color(None)` is the Word default), so the dark-cell
//! expectation fails.

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::Color;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of `solid_shd.rs`: probe docDefaults plus the
/// Grigliatabella border grid the fill band hangs on.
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

/// One one-row table whose single cell carries the given raw `w:shd`
/// in its `w:tcPr` and one run whose color is `auto` (no `w:color`).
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

/// The first run of the shaded cell.
fn cell_run(composed: &engine::Composed) -> &engine::align::LineRun {
    &composed.tables[0].rows[0].cells[0].paragraphs[0].lines[0].runs[0]
}

#[test]
fn auto_run_on_dark_effective_background_renders_white() {
    // Law L-AUTOCONTRAST: the auto run inverts on the DARK effective
    // background - both forms of it (the verbale's ctrl and v4):
    //   - `solid` + `w:color="auto"` (the L2-025 banner: solid black);
    //   - `clear` + `w:fill="000000"` (v4: the plain dark fill).
    // On a LIGHT solid (v3, yellow) the auto text stays BLACK: the
    // trigger is the dark background, never the shading's presence.
    let dir = TempDir::new("autocontrast-dark");
    let composed = compose(
        &dir,
        r#"<w:shd w:val="solid" w:color="auto" w:fill="auto"/>"#,
    );
    assert_eq!(
        cell_run(&composed).color,
        Color {
            r: 1.0,
            g: 1.0,
            b: 1.0
        },
        "the auto run on the solid-black cell renders white (ctrl)"
    );
    let composed = compose(
        &dir,
        r#"<w:shd w:val="clear" w:color="auto" w:fill="000000"/>"#,
    );
    assert_eq!(
        cell_run(&composed).color,
        Color {
            r: 1.0,
            g: 1.0,
            b: 1.0
        },
        "the auto run on the clear-black-fill cell renders white (v4)"
    );
    let composed = compose(
        &dir,
        r#"<w:shd w:val="solid" w:color="FFFF00" w:fill="auto"/>"#,
    );
    assert_eq!(
        cell_run(&composed).color,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0
        },
        "the auto run on the light yellow solid stays black (v3)"
    );
}

#[test]
fn explicit_run_color_on_dark_cell_stays_declared() {
    // Law pin (the verbale's v2): an EXPLICIT `w:color` never
    // inverts - the explicit black on the black banner stays black
    // (invisible in LO, the measured 0 white px). The trigger is the
    // `auto` color alone.
    let dir = TempDir::new("autocontrast-explicit");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let table = shaded_table(r#"<w:shd w:val="solid" w:color="auto" w:fill="auto"/>"#)
        .replace(
            concat!(
                r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
                r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            ),
            concat!(
                r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
                r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
                r#"<w:color w:val="000000"/></w:rPr>"#,
            ),
        );
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(&table)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        cell_run(&composed).color,
        Color {
            r: 0.0,
            g: 0.0,
            b: 0.0
        },
        "the explicit black run on the black cell stays black (v2)"
    );
}

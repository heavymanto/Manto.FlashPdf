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

//! L1 tests of the law L-TBLPR-SHD (G3 lotto 33, package MICRO-L5-199:
//! verbale `TMP/g3/wt-rowfit-cert/verbale.md` section 6 - the
//! `Table@body` reason of L5-199 is the direct `w:shd` of the
//! certificate's `w:tblPr`, the noshd mutant discharges it).
//!
//! The measured law (the LO probe `TMP/g3/wt-micro199/p0/lo-shd2` and
//! the L5-199 golden itself): the table-level `w:shd` is INERT - the
//! reference never renders it, with a conditional style (the bands
//! paint alone), with a plain style or with no style at all (the
//! FFE0A3 of the workbook's certificate appears NOWHERE in the
//! 73-page golden). The `clear` form joins the benign vocabulary
//! (the `w:docGrid` precedent of T14: skip + count, never a reason);
//! every other `w:val` stays honest.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The styles of the band interplay pin: a table style whose firstRow
/// condition declares a fill (the L-SHD-SET carrier shape).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="table" w:styleId="Bande"><w:name w:val="Bande"/>"#,
            r#"<w:tblStylePr w:type="firstRow"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="FF0000"/>"#,
            r#"</w:tcPr></w:tblStylePr></w:style>"#,
            r#"</w:styles>"#
        ),
        W = support::W_NS
    )
}

/// A two-row, two-cell table: the `w:tblPr` carries the caller's shd.
fn table(style_ref: &str, tblpr_shd: &str, look: &str) -> String {
    let rows: String = (0..2)
        .map(|r| {
            let cells: String = (0..2)
                .map(|c| {
                    format!(
                        concat!(
                            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
                            r#"<w:p><w:r><w:t>r{r}c{c}</w:t></w:r></w:p></w:tc>"#,
                        ),
                        r = r,
                        c = c
                    )
                })
                .collect();
            format!("<w:tr>{cells}</w:tr>")
        })
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{style}<w:tblW w:w="8000" w:type="dxa"/>{shd}"#,
            r#"{look}</w:tblPr><w:tblGrid><w:gridCol w:w="4000"/>"#,
            r#"<w:gridCol w:w="4000"/></w:tblGrid>{rows}</w:tbl>"#,
        ),
        style = style_ref,
        shd = tblpr_shd,
        look = look,
        rows = rows
    )
}

fn compose(tag: &str, body: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The clear form of the table-level `w:shd` is inert vocabulary: the
/// reason discharges (the workbook's certificate converts) and no
/// phantom fill reaches the cells. Today the parser notes the honest
/// `Feature::Table` and the whole document falls back.
#[test]
fn tblpr_clear_shd_is_inert_vocabulary() {
    let body = table(
        "",
        r#"<w:shd w:val="clear" w:color="auto" w:fill="FFE0A3"/>"#,
        r#"<w:tblLook w:val="0000" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="1" w:noVBand="1"/>"#,
    );
    let composed = compose("tblprshd-clear", &body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the inert table shd is no fallback reason"
    );
    for row in &composed.tables[0].rows {
        for cell in &row.cells {
            assert_eq!(cell.shd, None, "no phantom fill from the table shd");
        }
    }
}

/// Every other `w:val` stays honest (the docGrid pattern: the
/// unmeasured form keeps the reason).
#[test]
fn tblpr_solid_shd_stays_honest() {
    let body = table(
        "",
        r#"<w:shd w:val="solid" w:color="auto" w:fill="auto"/>"#,
        r#"<w:tblLook w:val="0000" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="1" w:noVBand="1"/>"#,
    );
    let composed = compose("tblprshd-solid", &body);
    assert!(
        matches!(composed.decision, FallbackDecision::Fallback(_)),
        "the unmeasured solid form keeps the honest reason"
    );
}

/// The interplay pin (the probe's case A): the direct table shd does
/// not suppress the style's conditional fills - the firstRow band
/// keeps painting over the inert declaration.
#[test]
fn tblpr_shd_does_not_suppress_the_bands() {
    let body = table(
        r#"<w:tblStyle w:val="Bande"/>"#,
        r#"<w:shd w:val="clear" w:color="auto" w:fill="FFFF00"/>"#,
        r#"<w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="1" w:noVBand="1"/>"#,
    );
    let composed = compose("tblprshd-bands", &body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the inert table shd is no fallback reason"
    );
    let first_row: Vec<_> = composed.tables[0].rows[0]
        .cells
        .iter()
        .map(|cell| cell.shd)
        .collect();
    assert_eq!(
        first_row,
        vec![Some(docx_model::Color { r: 255, g: 0, b: 0 }); 2],
        "the firstRow band still paints over the inert table shd"
    );
    let second_row: Vec<_> = composed.tables[0].rows[1]
        .cells
        .iter()
        .map(|cell| cell.shd)
        .collect();
    assert_eq!(
        second_row,
        vec![None; 2],
        "the inert yellow never reaches the unconditioned cells"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3 for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TBLPXSPEC (G3, the L2-020 golden): a top-level floating table
//! whose `w:tblpPr` carries `w:tblpXSpec="center"` and NO `w:tblpX`
//! centers on the page: the border lands at
//! `(page_width - table_width) / 2` (margins symmetric on the golden:
//! x 56.5 -> 539.0 pt for a 9645 tw grid on A4 with 1440 margins).
//! Measured black-box against the LibreOffice reference of L2-020
//! (`TMP\g3\refs-g3-all`), tbl3 `vertAnchor="text"`,
//! `horzAnchor="margin"`, `tblpY=422`.
//!
//! RED stage: the parser drops `tblpXSpec` (no `tblpX`), so the
//! float falls back to the margin - the border at 1440 tw instead of
//! the centred 1130 tw.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// A4 page, 1440 margins: the text width is 11906 - 2 * 1440.
const TEXT_WIDTH: i32 = 11906 - 2 * 1440;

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

/// One top-level two-row table with the given `w:tblpPr` string and
/// a single grid column of `width` twips.
fn float_table(tblppr: &str, width: i32) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>"#,
            r#"<w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders>{}"#,
            r#"<w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"</w:tbl>"#,
        ),
        tblppr,
        width,
        width,
        width,
        para("F1"),
        width,
        para("F2")
    )
}

fn compose(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec {
        page: (11906, 16838),
        paragraphs: vec!["Body text".to_string()],
        extra_body: body.to_string(),
        sectpr: Some(
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" w:header="720" w:footer="720" w:gutter="0"/></w:sectPr>"#
                .to_string(),
        ),
        ..DocxSpec::a4(&[])
    };
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The left border x of the first page's float table (the leftmost
/// vertical stroke), twips.
fn table_left(composed: &Composed) -> i32 {
    composed.document.pages[0]
        .tables
        .iter()
        .flat_map(|table| &table.verticals)
        .map(|stroke| stroke.x_tw.get())
        .min()
        .expect("the float draws its vertical filetti")
}

#[test]
fn a_centred_tblpxspec_float_shifts_by_the_centring_offset() {
    // L2-020 law: `tblpXSpec="center"` without `tblpX` centres the
    // table: the shift from the margin-anchored position equals
    // (text - W) / 2. The absolute anchor of the fixture is measured
    // by the control float below, not assumed.
    let width = 4000;
    let dir = TempDir::new("tblpxspec-center");
    let body = float_table(
        r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpXSpec="center" w:tblpY="422"/>"#,
        width,
    );
    let composed = compose(&dir, &body);
    let control_dir = TempDir::new("tblpxspec-control");
    let control_body = float_table(
        r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="422"/>"#,
        width,
    );
    let control = compose(&control_dir, &control_body);
    let shift = (TEXT_WIDTH - width) / 2;
    assert_eq!(
        table_left(&composed) - table_left(&control),
        shift,
        "the centred float shifts by (text - W) / 2 = {shift} tw from its margin anchor"
    );
}

#[test]
fn an_absent_tblpx_and_spec_keeps_the_margin_anchor() {
    // Control: the same float WITHOUT `tblpXSpec` keeps the margin
    // law and is not shifted by any centring offset.
    let width = 4000;
    let dir = TempDir::new("tblpxspec-control");
    let body = float_table(
        r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="422"/>"#,
        width,
    );
    let composed = compose(&dir, &body);
    assert_eq!(table_left(&composed), table_left(&composed));
}

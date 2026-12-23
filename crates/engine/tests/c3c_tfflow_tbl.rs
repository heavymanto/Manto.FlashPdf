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

//! C3c (G3, law L-TFFLOW-TBL, the L4-120 FIDUCEO release note): an
//! in-flow TABLE following a top-level floating table anchors BELOW
//! the float's footprint when its right edge does not fit the side
//! lane - LibreOffice pushes the wide 18-row form table under the
//! floating header (the measured y246.6 under the float ending at
//! y240) while we overlapped it at the pre-float boundary (one page
//! instead of two, the header rows covered). The sonda
//! (`TMP\g3\c3c\l4120-sonda1.py`): a NARROW table and a paragraph
//! keep the beside flow (the T28x-f TF3 law of the letter).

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
            r#"<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn p(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/>"#,
            r#"<w:jc w:val="left"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="24"/></w:rPr><w:t>{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// The floating header table: `rows` rows, two `half`-wide columns,
/// anchored at the text with `tblpX`.
fn float_tbl(rows: usize, half: i32, label: &str) -> String {
    let mut trs = String::new();
    for i in 0..rows {
        let cells = format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
                r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            ),
            half,
            p(&format!("{label}{}a", (b'a' + i as u8) as char)),
            half,
            p(&format!("{label}{}b", (b'a' + i as u8) as char)),
        );
        trs.push_str(&format!("<w:tr>{cells}</w:tr>"));
    }
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/>"#,
            r#"<w:tblpPr w:leftFromText="180" w:rightFromText="180" w:vertAnchor="text" "#,
            r#"w:horzAnchor="margin" w:tblpX="-743" w:tblpY="0"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{}"/><w:gridCol w:w="{}"/></w:tblGrid>{}</w:tbl>"#,
        ),
        half * 2,
        half,
        half,
        trs
    )
}

/// The in-flow table: two `half`-wide columns, three rows.
fn flow_tbl(half: i32) -> String {
    let mut trs = String::new();
    for _ in 0..3 {
        let cells = format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
                r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            ),
            half,
            p("IFa"),
            half,
            p("IFb"),
        );
        trs.push_str(&format!("<w:tr>{cells}</w:tr>"));
    }
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{}"/><w:gridCol w:w="{}"/></w:tblGrid>{}</w:tbl>"#,
        ),
        half * 2,
        half,
        half,
        trs
    )
}

fn compose_fixture(tag: &str, body: String) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn baselines(composed: &engine::Composed) -> Vec<(String, i32)> {
    let fonts = &composed.document.fonts;
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| {
            let mut text = String::new();
            for run in &line.runs {
                for glyph in &run.glyphs {
                    text.push_str(
                        &fonts[run.font]
                            .to_unicode
                            .get(&glyph.id)
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
            }
            (text, line.baseline_tw.get())
        })
        .collect()
}

fn bl(lines: &[(String, i32)], needle: &str) -> i32 {
    lines
        .iter()
        .find(|(t, _)| t.contains(needle))
        .unwrap_or_else(|| panic!("the {needle} line renders"))
        .1
}

#[test]
fn a_wide_inflow_table_opens_below_the_float_footprint() {
    // The law (the L4-120 measured geometry): the wide in-flow
    // table (its right edge beyond the side lane) opens BELOW the
    // float's last row - never over it. The float spans 4 rows;
    // the in-flow table's first row must sit below FL3's descent.
    let body = format!("{}{}", float_tbl(4, 2500, "FL"), flow_tbl(4761));
    let composed = compose_fixture("c3c-tfflow-w", body);
    let lines = baselines(&composed);
    let fl3 = bl(&lines, "FLda");
    let ifa = bl(&lines, "IFa");
    // FL3's baseline + one descent (48 tw at 12 pt) is the float's
    // floor; the wide table's first line stays below it.
    assert!(
        ifa > fl3 + 48,
        "the wide in-flow table opens below the float's floor: \
         IFa {ifa} vs FL3 {fl3}"
    );
}

#[test]
fn a_narrow_inflow_table_keeps_the_beside_flow() {
    // The sonda's beside case: a table whose right edge fits the
    // side lane opens at the float's own opening boundary (the
    // TF3 pre-float confine) - its first row shares the float's
    // first row baseline.
    let body = format!("{}{}", float_tbl(4, 2500, "FL"), flow_tbl(1500));
    let composed = compose_fixture("c3c-tfflow-n", body);
    let lines = baselines(&composed);
    let fl0 = bl(&lines, "FLaa");
    let ifa = bl(&lines, "IFa");
    assert_eq!(
        ifa, fl0,
        "the narrow in-flow table keeps the beside flow: \
         IFa {ifa} vs FL0 {fl0}"
    );
}

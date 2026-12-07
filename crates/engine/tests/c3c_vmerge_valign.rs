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

//! C3c (G3, law L-VMERGE-VALIGN, the L2-054 supplementary table):
//! the vAlign box of a vertically merged cell is the WHOLE vMerge
//! REGION - from the restart row's content top to the last
//! continued row's content bottom - not the restart row alone.
//! LibreOffice centers "Weakness, No. (%)" on the middle row of its
//! five-row region (the measured y358.2 between y339.9 and y388.1)
//! while we anchored it at the region's first row: every merged
//! label of the park's 28 documents (595 census cells) sits one or
//! more rows too high.
//!
//! Hermetic end-to-end: a three-row two-column table, column 0 a
//! vMerge restart + two continues carrying a centered (bottom)
//! single-line label, column 1 one plain cell per row. The law:
//! the merged label's baseline EQUALS the middle (last) row's
//! plain baseline.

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

/// The three-row table: column 0 is a vMerge region (restart with
/// `v_align` + two empty continues), column 1 one plain cell per
/// row.
fn body(v_align: &str, label: &str) -> String {
    let tc_plain = |text: &str| {
        format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
                r#"<w:vAlign w:val="top"/></w:tcPr>{}</w:tc>"#,
            ),
            p(text)
        )
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            // row 0: the vMerge RESTART with the vAlign under test
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
            r#"<w:vMerge w:val="restart"/><w:vAlign w:val="{}"/></w:tcPr>{}</w:tc>"#,
            r#"{}</w:tr>"#,
            // rows 1-2: the empty continues + plain siblings
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
            r#"<w:vMerge/></w:tcPr><w:p/></w:tc>{}</w:tr>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
            r#"<w:vMerge/></w:tcPr><w:p/></w:tc>{}</w:tr>"#,
            r#"</w:tbl>"#,
        ),
        v_align,
        p(label),
        tc_plain("aa"),
        tc_plain("bb"),
        tc_plain("cc"),
    )
}

fn compose_fixture(tag: &str, v_align: &str, label: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body(v_align, label))
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// (text, baseline) of page 1's lines.
fn line_baselines(composed: &engine::Composed) -> Vec<(String, i32)> {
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

fn baseline_of(lines: &[(String, i32)], needle: &str) -> i32 {
    lines
        .iter()
        .find(|(t, _)| t.contains(needle))
        .unwrap_or_else(|| panic!("the {needle} cell renders"))
        .1
}

#[test]
fn vmerge_center_lands_on_the_middle_row() {
    // The law (the L2-054 measured geometry): the region spans
    // three equal rows, the centered merged label's baseline
    // EQUALS the middle row's plain baseline - LibreOffice's
    // "Weakness, No. (%)" sits on the middle of its region, we
    // anchored it at the restart row (one `single` too high).
    let composed = compose_fixture("c3c-vmv-c", "center", "cat");
    let lines = line_baselines(&composed);
    let cat = baseline_of(&lines, "cat");
    let bb = baseline_of(&lines, "bb");
    assert_eq!(
        cat, bb,
        "the merged centered label lands on the middle row's baseline: \
         cat {cat} vs bb {bb}"
    );
}

#[test]
fn vmerge_bottom_lands_on_the_last_row() {
    // The bottom reading of the same law: the merged label's
    // baseline equals the LAST row's plain baseline (the stack
    // attests at the region floor).
    let composed = compose_fixture("c3c-vmv-b", "bottom", "dog");
    let lines = line_baselines(&composed);
    let dog = baseline_of(&lines, "dog");
    let cc = baseline_of(&lines, "cc");
    assert_eq!(
        dog, cc,
        "the merged bottom label lands on the last row's baseline: \
         dog {dog} vs cc {cc}"
    );
}

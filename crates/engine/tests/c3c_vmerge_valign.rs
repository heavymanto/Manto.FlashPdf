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

//! C3c (G3, laws L-VMERGE-VALIGN / L-VMERGE-HEIGHT, the L2-054
//! supplementary table): the vAlign box of a vertically merged cell
//! is the WHOLE vMerge REGION - from the restart row's content top
//! to the last continued row's content bottom - and the host's
//! stack never grows its restart row. LibreOffice centers
//! "Weakness, No. (%)" on the middle row of its five-row region
//! (the measured y358.2 between y339.9 and y388.1) while we
//! anchored it at the region's first row; and the calibration
//! probe (`TMP\g3\c3c\l2054-cal`, the two-paragraph host) shows
//! the table rows stay at the plain cells' pitch in LO while we
//! grew the restart row by the host's extra stack.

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

fn empty_p() -> &'static str {
    r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr></w:p>"#
}

/// The vMerge-region table: column 0 a restart cell with `v_align`
/// (optionally carrying an extra empty paragraph after the label)
/// plus `rows - 1` empty continues, column 1 one plain cell per
/// row.
fn body(v_align: &str, label: &str, rows: usize, extra_par: bool) -> String {
    let tc_plain = |text: &str| {
        format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
                r#"<w:vAlign w:val="top"/></w:tcPr>{}</w:tc>"#,
            ),
            p(text)
        )
    };
    let host_content = if extra_par {
        format!("{}{}", p(label), empty_p())
    } else {
        p(label)
    };
    let mut trs = String::new();
    for i in 0..rows {
        let c0 = if i == 0 {
            format!(
                concat!(
                    r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
                    r#"<w:vMerge w:val="restart"/><w:vAlign w:val="{}"/></w:tcPr>{}</w:tc>"#,
                ),
                v_align, host_content
            )
        } else {
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/><w:vMerge/></w:tcPr><w:p/></w:tc>"#
                .to_string()
        };
        let c1 = tc_plain(&format!("s{}", (b'a' + i as u8) as char));
        trs.push_str(&format!(concat!(r#"<w:tr>{}{}</w:tr>"#,), c0, c1));
    }
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"{}</w:tbl>"#,
        ),
        trs
    )
}

fn compose_fixture(
    tag: &str,
    v_align: &str,
    label: &str,
    rows: usize,
    extra_par: bool,
) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body(v_align, label, rows, extra_par))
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
    let composed = compose_fixture("c3c-vmv-c", "center", "cat", 3, false);
    let lines = line_baselines(&composed);
    let cat = baseline_of(&lines, "cat");
    let s1 = baseline_of(&lines, "sb");
    assert_eq!(
        cat, s1,
        "the merged centered label lands on the middle row's baseline: \
         cat {cat} vs s1 {s1}"
    );
}

#[test]
fn vmerge_bottom_lands_on_the_last_row() {
    // The bottom reading of the same law: the merged label's
    // baseline equals the LAST row's plain baseline (the stack
    // attests at the region floor).
    let composed = compose_fixture("c3c-vmv-b", "bottom", "dog", 3, false);
    let lines = line_baselines(&composed);
    let dog = baseline_of(&lines, "dog");
    let s2 = baseline_of(&lines, "sc");
    assert_eq!(
        dog, s2,
        "the merged bottom label lands on the last row's baseline: \
         dog {dog} vs s2 {s2}"
    );
}

#[test]
fn vmerge_host_height_rides_the_region_not_the_row() {
    // C3c (law L-VMERGE-HEIGHT, the L2-054 calibration probe
    // `TMP\g3\c3c\l2054-cal`): a host carrying TWO paragraphs
    // (label + empty) does NOT grow its restart row - LibreOffice
    // keeps the table rows at the plain cells' pitch (the probe:
    // LO rows uniform 11.6 pt in both the one- and two-paragraph
    // hosts) and the centered label rises to the middle of the
    // s1-s2 band (the 480-tw stack centered in the 5-row region).
    let composed = compose_fixture("c3c-vmv-h", "center", "cat", 5, true);
    let lines = line_baselines(&composed);
    let cat = baseline_of(&lines, "cat");
    let s1 = baseline_of(&lines, "sb");
    let s2 = baseline_of(&lines, "sc");
    // (1) the row pitch never grows: s1 sits one `single` above
    // s2 (the two-paragraph host did not stretch the restart row).
    assert_eq!(
        s2 - s1,
        240,
        "the plain rows keep the uniform pitch: s1 {s1} s2 {s2}"
    );
    // (2) the label centers the 480-tw stack in the 5-row region:
    // its baseline lands at the middle of the s1-s2 band.
    let band = s2 - s1;
    assert_eq!(
        cat - s1,
        band / 2,
        "the two-paragraph host's label centers between s1 and s2: \
         cat {cat} s1 {s1} s2 {s2}"
    );
}

/// Two rows over a three-column grid. The plain cells of the first
/// row take `spans`; the second row has three single cells; the last
/// column merges down and hosts two paragraphs.
fn spanned_body(first: &str) -> String {
    let cell = |properties: &str, content: &str| {
        format!("<w:tc><w:tcPr>{properties}</w:tcPr>{content}</w:tc>")
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/>"#,
            r#"<w:gridCol w:w="3000"/></w:tblGrid>"#,
            r#"<w:tr>{}{}</w:tr><w:tr>{}{}{}</w:tr><w:tr>{}{}{}</w:tr></w:tbl>"#,
        ),
        first,
        cell(
            r#"<w:vMerge w:val="restart"/>"#,
            &format!("{}{}", p("cat"), empty_p())
        ),
        cell("", &p("sb")),
        cell("", empty_p()),
        cell("<w:vMerge/>", "<w:p/>"),
        cell("", &p("sc")),
        cell("", empty_p()),
        cell("<w:vMerge/>", "<w:p/>"),
    )
}

#[test]
fn a_region_is_matched_by_column_not_by_cell_index() {
    // L-VMERGE-COLUMN (L3-064): under a `gridSpan` the continue sits
    // at another cell index of the row below, in the same column.
    // The merged content must still not grow the restart row.
    let plain = format!("<w:tc><w:tcPr/>{}</w:tc>", p("sa"));
    let split = format!("{plain}<w:tc><w:tcPr/>{}</w:tc>", empty_p());
    let spanned = format!(
        r#"<w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr>{}</w:tc>"#,
        p("sa")
    );
    let pitch = |first: &str| {
        let dir = TempDir::new("vmerge-column");
        dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&spanned_body(first))
            .with_styles(&styles());
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        let composed = engine.compose(&docx).expect("the fixture composes");
        let lines = line_baselines(&composed);
        baseline_of(&lines, "sb") - baseline_of(&lines, "sa")
    };
    assert_eq!(
        pitch(&spanned),
        pitch(&split),
        "a spanned neighbour does not change the row height"
    );
}

#[test]
fn the_last_row_of_a_region_grows_to_hold_the_merged_content() {
    // L-VMERGE-FLOOR (probe B: exact 20 pt lines, a four-paragraph
    // host over two rows): LibreOffice keeps the first rows at their
    // pitch and stretches the LAST one, the row below starts under
    // the merged text. An atLeast height that is already enough
    // changes nothing; a short one yields to the content.
    let cell = |properties: &str, content: &str| {
        format!("<w:tc><w:tcPr>{properties}</w:tcPr>{content}</w:tc>")
    };
    let below = |rule: &str| {
        let host: String = ["cat", "dog", "cab", "dab"].iter().map(|t| p(t)).collect();
        let table = format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
                r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
                r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
                r#"<w:tr>{}{}</w:tr><w:tr>{}{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#,
            ),
            cell(r#"<w:vMerge w:val="restart"/>"#, &host),
            cell("", &p("sa")),
            rule,
            cell("<w:vMerge/>", "<w:p/>"),
            cell("", &p("sb")),
            cell("", empty_p()),
            cell("", &p("sc")),
        );
        let dir = TempDir::new("vmerge-floor");
        dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&table)
            .with_styles(&styles());
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        let composed = engine.compose(&docx).expect("the fixture composes");
        let lines = line_baselines(&composed);
        let top = baseline_of(&lines, "sa");
        (
            baseline_of(&lines, "sb") - top,
            baseline_of(&lines, "sc") - top,
        )
    };
    let declared = |height: u32| format!(r#"<w:trPr><w:trHeight w:val="{height}"/></w:trPr>"#);
    assert_eq!(below(""), (240, 960));
    assert_eq!(below(&declared(300)), (240, 960));
    assert_eq!(below(&declared(1200)), (240, 1440));
}

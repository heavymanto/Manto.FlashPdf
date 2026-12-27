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

//! G3 (laws L-EXIT-bis x L-VALIGN-AUTOBOX, adjudicated - the merge
//! conflict resolution, verbale `TMP\g3\vmergefix\`) - the
//! engine seat: the vMerge REGION centering reads the same S-lead
//! stack the row seat reads: the host's last `auto N >= 240` line
//! contributes `trunc((N-240)/240 * S)` with S = the
//! DOCUMENT-DEFAULT single (font-free, `exit_single_tw`), on every
//! row. The sonda7 probes (the real L2-047 environment, TNR 24pt
//! cells over an 11pt default): LibreOffice centers the label
//! `(region - single - S) / 2` - the one-line host lands exactly on
//! the middle row's baseline with the region's text rows at
//! single+S each; the pre-merge full-box reading (the line's own
//! single) was an S~single artifact of the valigma matrix and the
//! merged tree's double addition of both terms moved the label half
//! the difference low (cat +18 tw on this frame). The hermetic
//! frame (probe font 12 pt, single 240, exit_single 276): an
//! auto-480 line carries the S-lead 276, its stack box 240 + 276 =
//! 516; each plain row reads 480 (interior, the full extra 240 -
//! the row-height seat's own law) and the last row 516 - a
//! three-row region is 1476 and the centered one-line auto-480
//! host lands exactly on the MIDDLE row's baseline.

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

fn p480(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="480" w:lineRule="auto"/>"#,
            r#"<w:jc w:val="left"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="24"/></w:rPr><w:t>{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// The vMerge-region table: column 0 a restart cell with `v_align`
/// carrying ONE `auto 480` paragraph plus `rows - 1` empty
/// continues, column 1 one plain `auto 480` cell per row.
fn body(v_align: &str, label: &str, rows: usize) -> String {
    let tc_plain = |text: &str| {
        format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
                r#"<w:vAlign w:val="top"/></w:tcPr>{}</w:tc>"#,
            ),
            p480(text)
        )
    };
    let mut trs = String::new();
    for i in 0..rows {
        let c0 = if i == 0 {
            format!(
                concat!(
                    r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
                    r#"<w:vMerge w:val="restart"/><w:vAlign w:val="{}"/></w:tcPr>{}</w:tc>"#,
                ),
                v_align,
                p480(label)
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

fn compose_fixture(tag: &str, v_align: &str, label: &str, rows: usize) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body(v_align, label, rows))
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
fn vmerge_center_autoline_reads_the_full_box() {
    // The QQ law (adjudicated, `TMP\g3\vmergefix\` sonda7 P2): three
    // auto-480 rows at single 240 + the S-lead 276 = 516 each (G3
    // L-TBLROW-STACK: the row-height seat joins the S lead - the
    // sonda7-measured LibreOffice region 1548, the pre-law pin read
    // the interior rows at the full extra 480), the one-line
    // auto-480 host's stack reads 240 + the
    // S-lead 276 = 516 -> offset (1476 - 516) / 2 = 480: the label's
    // baseline equals the MIDDLE row's plain baseline. The merged
    // tree's double addition (the vmerge full-box term on top of the
    // exitbis trailing) landed the label 18 tw low (cat 1410); the
    // pre-merge vmerge-only reading (bare single box, offset 600)
    // landed it 120 tw below the middle row.
    // REPIN: the lead was computed, LibreOffice draws 275 of it
    // (L-CELLTAIL, R-02, `sonda409.py`, `sonda413.py`): 515 a row.
    let composed = compose_fixture("vmv-abox-c", "center", "cat", 3);
    let lines = line_baselines(&composed);
    let cat = baseline_of(&lines, "cat");
    let sb = baseline_of(&lines, "sb");
    let sc = baseline_of(&lines, "sc");
    assert_eq!(
        sc - sb,
        515,
        "the auto-480 plain rows pitch single + S (L-TBLROW-STACK): \
          sb {sb} sc {sc}"
    );
    assert_eq!(
        cat, sb,
        "the merged centered auto-480 label lands on the middle row's \
         baseline: cat {cat} sb {sb}"
    );
}

#[test]
fn vmerge_bottom_autoline_attests_to_the_region_floor() {
    // The bottom twin: the S-lead stack attests at the region floor
    // - the LAST row's plain baseline (1476 - 516 = 960 offset, the
    // label's line top at 960 = the last row's top). The double
    // addition of the merged tree landed it 36 tw low (dog 1908);
    // the pre-merge single-box reading pushed it one S-lead (276)
    // lower, past the region.
    let composed = compose_fixture("vmv-abox-b", "bottom", "dog", 3);
    let lines = line_baselines(&composed);
    let dog = baseline_of(&lines, "dog");
    let sc = baseline_of(&lines, "sc");
    assert_eq!(
        dog, sc,
        "the merged bottom auto-480 label attests at the region floor: \
         dog {dog} sc {sc}"
    );
}

#[test]
fn vmerge_single_lines_keep_the_c3c_arithmetic() {
    // The pin (the C3c law, `c3c_vmerge_valign.rs`): a single-240
    // host in an auto-480 region keeps the measured middle-row
    // centering - the law must not move the single-rule regions.
    // Rebuilt here with the same auto-480 table so the pin rides
    // the new fixture: the host paragraph stays at line 240 inside
    // auto-480 rows.
    // REPIN (the exitbis x vmerge adjudication, `TMP\g3\vmergefix\`):
    // 120 -> 138. The pre-merge value read the region as 3 x 480
    // (1440) with the bare line-box stack; the adjudicated law
    // carries the last row's S-lead (276 at the fixture's 12pt
    // default), so the region reads 480 + 480 + 516 = 1476 and the
    // offset (1476 - 240) / 2 = 618 lands the label 138 tw above
    // the middle row's baseline (the same 138 under LibreOffice's
    // all-S rows: 1548 - 240 = 1308 / 2 - 516 - the value is
    // invariant to the row-height seat, sonda7 P2).
    let dir = TempDir::new("vmv-abox-pin");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    // host paragraph at single 240, plain rows at auto 480
    let host = concat!(
        r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
        r#"<w:vMerge w:val="restart"/><w:vAlign w:val="center"/></w:tcPr>"#,
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="24"/></w:rPr><w:t>cat</w:t></w:r></w:p></w:tc>"#,
    )
    .to_string();
    let mut trs = String::new();
    for i in 0..3 {
        let c0 = if i == 0 {
            host.clone()
        } else {
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/><w:vMerge/></w:tcPr><w:p/></w:tc>"#
                .to_string()
        };
        let c1 = format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
                r#"<w:vAlign w:val="top"/></w:tcPr>{}</w:tc>"#,
            ),
            p480(&format!("s{}", (b'a' + i as u8) as char))
        );
        trs.push_str(&format!(concat!(r#"<w:tr>{}{}</w:tr>"#,), c0, c1));
    }
    let tbl = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"{}</w:tbl>"#,
        ),
        trs
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&tbl)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = line_baselines(&composed);
    let cat = baseline_of(&lines, "cat");
    let sb = baseline_of(&lines, "sb");
    let sc = baseline_of(&lines, "sc");
    // Region 480+480+516 (the last row carries the S-lead 276),
    // REPIN 138 -> 137: LibreOffice draws 275 of the lead (L-CELLTAIL,
    // R-02) and puts the label 137 below (`sonda413.py`).
    // single-240 stack: offset (1476 - 240) / 2 = 618 - the label
    // sits 138 tw above the middle row's baseline.
    assert_eq!(
        cat - sb,
        137,
        "the single-240 merged host keeps the C3c centering: cat {cat} sb {sb} sc {sc}"
    );
}

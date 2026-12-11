// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (laws L-TBLROW-STACK-bis + L-DEF-11, `TMP\g3\wt-tblrow\` - the
//! three diagnosed regressions of the first delivery): the S the
//! `auto N > 240` trailing lead reads is a PER-PARAGRAPH property -
//! the standard-metrics (2355/2048) single at the paragraph's
//! STYLE-CHAIN size - with its OWN fallback when no `w:sz` survives
//! the cascade.
//!
//! L-TBLROW-STACK-bis (the L4-082/L4-137 regressions, -5 tw per
//! row): a cell paragraph whose pStyle carries its own size
//! (TableHeader/TableRow sz24 over an 11 pt document default) reads
//! S = the chain's size, not the document default - the sonda
//! `l4082_diag`: the golden pitches 341 = single 276 + lead
//! trunc(48/240 x 276) = 55 + bt 10, the document-level seat read
//! 253 -> 50 (the shipped regression).
//!
//! L-DEF-11 (the L2-051 regression, -3 tw per row): when NO size
//! survives the style chain, the S falls back to ELEVEN points -
//! the sonda `sonda_fallback.py` (every `w:sz`/`w:szCs` stripped
//! from the package): LibreOffice pitches 323 = single 276 + lead
//! trunc(36/240 x 253) = 37 + bt 10. This is NOT the render
//! default (`ldef_size`, a measured 10 pt for the runs themselves -
//! five no-size goldens, the dominant Tf operator): the S seat
//! carries its own constant, measured on the lead alone.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// docDefaults with Probe fonts and NO size anywhere (the sz-less
/// shape) - the paragraph default single 240, line 240 after 0.
fn styles_nosize() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"</w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    )
}

/// docDefaults at 11 pt plus a paragraph style "Big" at sz 24 (the
/// L4-082 shape: the chain carries its own size).
fn styles_pstyle() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Big"><w:name w:val="Big"/>"#,
            r#"<w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr>"#,
            r#"<w:rPr><w:sz w:val="24"/></w:rPr>"#,
            r#"</w:style></w:styles>"#
        ),
        support::W_NS
    )
}

/// A cell paragraph with a DIRECT size and rule (the sz-less shape:
/// the runs carry their own 12 pt, nothing else declares a size).
fn cell_para_direct(text: &str, line: u32) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="auto"/>"#,
            r#"</w:pPr><w:r><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        line, text,
    )
}

/// A cell paragraph on the Big style (sz 24 through the chain, the
/// runs carry no size - the L4-082 shape).
fn cell_para_pstyle(text: &str, line: u32) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="Big"/>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="auto"/>"#,
            r#"</w:pPr><w:r><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        line, text,
    )
}

fn table(rows: &[String]) -> String {
    let mut trs = String::new();
    for row in rows {
        trs.push_str(&format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="8000" w:type="dxa"/></w:tcPr>"#,
                r#"{}</w:tc></w:tr>"#
            ),
            row,
        ));
    }
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid>{}"#,
            r#"</w:tbl>"#
        ),
        trs,
    )
}

fn compose_body(tag: &str, body: &str, styles: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(styles);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
        ..EngineOptions::default()
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The baselines of the rendered row markers.
fn row_baselines(composed: &engine::Composed) -> Vec<i32> {
    let fonts = &composed.document.fonts;
    let mut out = Vec::new();
    let mut all = Vec::new();
    for line in &composed.document.pages[0].lines {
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
        if text.starts_with("alfa") {
            out.push(line.baseline_tw.get());
        }
        all.push(text);
    }
    if out.len() < 4 {
        eprintln!("DEBUG line texts: {all:?}");
        eprintln!("DEBUG pages: {}", composed.document.pages.len());
        eprintln!("DEBUG fallback: {:?}", composed.decision);
        for (pi, page) in composed.document.pages.iter().enumerate() {
            eprintln!("DEBUG p{pi}: {} lines", page.lines.len());
        }
    }
    out
}

#[test]
fn the_styleless_sizeless_chain_reads_eleven_points() {
    // The sz-less shape (the L2-051 regression): 12 pt cells at
    // `auto 276`, NO size anywhere in the cascade. The probe face
    // renders single 240 at 12 pt; the S falls back to ELEVEN
    // points (253, the sonda's 37 tw lead at N 276) - the pitch is
    // 240 + 37 = 277. The document-level seat reads the 10 pt
    // L-DEF (230 -> lead 34, pitch 274): the -3 tw per row.
    let rows: Vec<String> = (0..4)
        .map(|i| cell_para_direct(&format!("alfa {}", ["aa", "bb", "cc", "dd"][i]), 276))
        .collect();
    let composed = compose_body("tblrow-bis-nosize", &table(&rows), &styles_nosize());
    let baselines = row_baselines(&composed);
    assert_eq!(baselines.len(), 4, "the four rows render: {baselines:?}");
    assert_eq!(
        baselines[1] - baselines[0],
        277,
        "the sz-less cascade falls back to 11 pt (L-DEF-11): got {}",
        baselines[1] - baselines[0]
    );
}

#[test]
fn pstyle_sized_cells_read_their_chain_single() {
    // The L4-082 shape: cells on the Big style (sz 24, 12 pt render,
    // probe single 240) at `auto 288` over an 11 pt document
    // default. The chain's own size drives the S: 276 -> lead
    // trunc(48/240 x 276) = 55, the pitch is 240 + 55 = 295. The
    // document-level seat read 253 -> 50 (pitch 290): the -5 tw per
    // row regression.
    let rows: Vec<String> = (0..4)
        .map(|i| cell_para_pstyle(&format!("alfa {}", ["aa", "bb", "cc", "dd"][i]), 288))
        .collect();
    let composed = compose_body("tblrow-bis-pstyle", &table(&rows), &styles_pstyle());
    let baselines = row_baselines(&composed);
    assert_eq!(baselines.len(), 4, "the four rows render: {baselines:?}");
    assert_eq!(
        baselines[1] - baselines[0],
        295,
        "the pStyle chain's own size drives the S (L-TBLROW-STACK-bis): got {}",
        baselines[1] - baselines[0]
    );
}

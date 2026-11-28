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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the matrix/eqArr block anchoring (T31e, Phase 2 of
//! the paper-quality series): the T29d "mean cell baseline centers
//! on the line baseline" law was measured on a DEGENERATE probe
//! (`TMP/t29d/matrix-pitch.txt`: the 2x2 matrix rendered one line,
//! matrix1col and eqarr2 empty). The clean anchoring probe
//! (`TMP/t31/fase2/anchoring_probe.txt`) and the real-zone fixture
//! (`cases_probe2`: the paper's cases equation with its BodyText
//! pPr, which reproduces the -8.55 pt divergence) measure:
//!
//! **the FIRST ROW rides the normal line position** - row 1's
//! baseline sits ON the line baseline (the probe: the `a` row box
//! top at 121.56 = baseline 132.25 minus the 10.69 hhea ascent,
//! exactly where a plain line would sit), the following rows stack
//! below at the row pitch, and the line box closes at the last
//! row's bottom. LibreOffice puts the whole block BELOW the
//! baseline; the mean-centering lifted it half a block up (the
//! paper cases zones sat ~9 pt too high inside their line).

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
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// A two-row matrix of `b` letters (the T29d shape, single column).
const ZONE_M2: &str = concat!(
    r#"<m:oMath><m:m>"#,
    r#"<m:mr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>"#,
    r#"<m:mr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>"#,
    r#"</m:m></m:oMath>"#,
);

/// A three-row matrix.
const ZONE_M3: &str = concat!(
    r#"<m:oMath><m:m>"#,
    r#"<m:mr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>"#,
    r#"<m:mr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>"#,
    r#"<m:mr><m:e><m:r><m:t>b</m:t></m:r></m:e></m:mr>"#,
    r#"</m:m></m:oMath>"#,
);

/// A two-row equation array.
const ZONE_EQARR2: &str = concat!(
    r#"<m:oMath><m:eqArr>"#,
    r#"<m:e><m:r><m:t>b</m:t></m:r></m:e>"#,
    r#"<m:e><m:r><m:t>b</m:t></m:r></m:e>"#,
    r#"</m:eqArr></m:oMath>"#,
);

fn compose(dir: &TempDir, zone: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&format!("<w:p>{zone}</w:p>"))
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The zone of the single line of the single page.
fn zone(composed: &engine::Composed) -> &pdf_out::RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    assert_eq!(page.lines[0].math.len(), 1, "one zone per line");
    &page.lines[0].math[0]
}

/// The first row rides the line baseline: row 1's baseline sits ON
/// the line baseline (the flat-zone pavement line, 934), row 2
/// stacks below at the flat row pitch (13.2890625 + the 1.05 gap).
#[test]
fn the_matrix_first_row_rides_the_line_baseline() {
    let dir = TempDir::new("anchor-m2");
    let composed = compose(&dir, ZONE_M2);
    assert_eq!(
        composed.document.pages[0].lines[0].baseline_tw.get(),
        934,
        "the line baseline is the pavement position (like a flat zone)"
    );
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "two rows");
    assert!(
        (math.atoms[0].baseline_pt).abs() < 1e-9,
        "row 1 rides the line baseline: {}",
        math.atoms[0].baseline_pt
    );
    assert!(
        (math.atoms[1].baseline_pt - 14.3390625).abs() < 1e-9,
        "row 2 stacks below at the row pitch: {}",
        math.atoms[1].baseline_pt
    );
}

/// Three rows: 0, pitch, 2 x pitch.
#[test]
fn three_rows_stack_below_the_baseline() {
    let dir = TempDir::new("anchor-m3");
    let composed = compose(&dir, ZONE_M3);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "three rows");
    assert!((math.atoms[1].baseline_pt - 14.3390625).abs() < 1e-9);
    assert!((math.atoms[2].baseline_pt - 28.678125).abs() < 1e-9);
}

/// The equation array twin: the first row rides the line baseline,
/// the rows stack at the eqArr pitch (13.2890625 + 0.6).
#[test]
fn the_eqarr_first_row_rides_the_line_baseline() {
    let dir = TempDir::new("anchor-eqarr");
    let composed = compose(&dir, ZONE_EQARR2);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "two rows");
    assert!(
        (math.atoms[0].baseline_pt).abs() < 1e-9,
        "row 1 rides the line baseline: {}",
        math.atoms[0].baseline_pt
    );
    assert!(
        (math.atoms[1].baseline_pt - 13.8890625).abs() < 1e-9,
        "row 2 at the eqArr pitch: {}",
        math.atoms[1].baseline_pt
    );
}

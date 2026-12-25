// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-POSITION (R-04): `w:position` moves a run off the baseline by a whole
//! percentage of its line height and the line grows by the same amount.
//! LibreOffice probes `TMP\\confronto\\sonde\\sonda137.py`, `sonda138.py`.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The baselines of three paragraphs, the second with `ppr` and a second
/// run with `rpr`, and the offset of that run.
fn lines(ppr: &str, rpr: &str) -> ([i32; 3], i32) {
    let dir = TempDir::new("run-position");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let line = r#"<w:p><w:r><w:t>AB</w:t></w:r></w:p>"#;
    let body = format!(
        concat!(
            r#"{}<w:p><w:pPr>{}</w:pPr><w:r><w:t>AB</w:t></w:r>"#,
            r#"<w:r><w:rPr>{}</w:rPr><w:t>AB</w:t></w:r></w:p>{}"#
        ),
        line, ppr, rpr, line
    );
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="character" w:styleId="Low"><w:name w:val="Low"/>"#,
            r#"<w:rPr><w:position w:val="-6"/></w:rPr></w:style></w:styles>"#
        ),
        support::W_NS
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_extra_body(&body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let tops = [0, 1, 2].map(|index| lines[index].baseline_tw.get());
    let offset = lines[1].runs.last().expect("a run").baseline_offset_tw;
    (tops.map(|top| top - tops[0]), offset.get())
}

// The line is 220 tw tall: 6 half points over 22 are 27%, 59 tw.
const UP: &str = r#"<w:position w:val="6"/>"#;
const DOWN: &str = r#"<w:position w:val="-6"/>"#;

#[test]
fn a_raised_run_grows_the_line_above_the_baseline() {
    assert_eq!(lines("", ""), ([0, 220, 440], 0));
    assert_eq!(lines("", UP), ([0, 279, 499], 59));
}

#[test]
fn a_lowered_run_grows_the_line_below_the_baseline() {
    assert_eq!(lines("", DOWN), ([0, 220, 499], -59));
    let style = r#"<w:rStyle w:val="Low"/>"#;
    assert_eq!(lines("", style), lines("", DOWN));
}

#[test]
fn an_exact_line_does_not_grow() {
    let exact = r#"<w:spacing w:line="400" w:lineRule="exact"/>"#;
    assert_eq!(lines(exact, UP).0, lines(exact, "").0);
    assert_eq!(lines(exact, UP).1, 59);
}

#[test]
fn the_position_wins_over_the_superscript() {
    let both = format!(r#"{UP}<w:vertAlign w:val="superscript"/>"#);
    assert_eq!(lines("", &both), lines("", UP));
}

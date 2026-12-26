// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-BLANKMARK (R-04): a paragraph of spaces and tabs alone is as tall as
//! its mark, whatever the size of the spaces. LibreOffice probe
//! `TMP\\confronto\\sonde\\sonda170.py`, documents L4-089 and L4-090.

//! L-RUNMERGE (R-03): runs of equal formatting are one stretch of text,
//! so a kerning pair works across their boundary (the reference of
//! L6-233, page 11: `preliminary` and `, material`).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The left end of a right-aligned line: `A` kerns against `B` by a
/// tenth of an em (22 tw at 11 pt).
fn left_end(runs: &str) -> i32 {
    let dir = TempDir::new("run-merge");
    let face = FaceSpec::probe().with_kern_pair('A', 'B', -100);
    dir.write("Probe.ttf", &ttf(&face));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:kern w:val="2"/>"#,
            r#"<w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let body = format!(r#"<w:p><w:pPr><w:jc w:val="right"/></w:pPr>{runs}</w:p>"#);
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
    let line = composed.document.pages[0].lines.last().expect("the line");
    line.runs[0].x_tw.get()
}

#[test]
fn a_pair_kerns_across_equal_runs() {
    let whole = left_end("<w:r><w:t>AB</w:t></w:r>");
    assert_eq!(
        left_end("<w:r><w:t>A</w:t></w:r><w:r><w:t>B</w:t></w:r>"),
        whole
    );
    // A different formatting keeps the runs apart.
    let apart = left_end(
        r#"<w:r><w:t>A</w:t></w:r><w:r><w:rPr><w:color w:val="FF0000"/></w:rPr><w:t>B</w:t></w:r>"#,
    );
    assert_eq!(apart, whole - 22);
}

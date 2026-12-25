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

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The step added by a paragraph with `runs` and a 30 pt mark, between two
/// lines of 11 pt (220 tw).
fn height(runs: &str) -> i32 {
    let dir = TempDir::new("blank-mark");
    dir.write(
        "Probe.ttf",
        &ttf(&FaceSpec::probe().with_glyph('\u{a0}', 500)),
    );
    let line = r#"<w:p><w:r><w:t>AB</w:t></w:r></w:p>"#;
    let mark = r#"<w:pPr><w:rPr><w:sz w:val="60"/></w:rPr></w:pPr>"#;
    let body = format!("{line}<w:p>{mark}{runs}</w:p>{line}");
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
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
    let last = lines.last().expect("the last line").baseline_tw.get();
    last - lines[0].baseline_tw.get() - 220
}

fn run(content: &str) -> String {
    format!("<w:r>{content}</w:r>")
}

#[test]
fn blanks_take_the_height_of_the_mark() {
    assert_eq!(height(""), 600);
    let spaces = run(r#"<w:t xml:space="preserve">   </w:t>"#);
    assert_eq!(height(&spaces), 600);
    assert_eq!(height(&spaces.repeat(2)), 600);
    assert_eq!(height(&run("<w:tab/>")), 600);
}

#[test]
fn any_ink_keeps_the_height_of_the_text() {
    let text = r#"<w:t xml:space="preserve">A  </w:t>"#;
    assert_eq!(height(&run(text)), 220);
    assert_eq!(height(&run("<w:t>\u{a0}</w:t>")), 220);
}

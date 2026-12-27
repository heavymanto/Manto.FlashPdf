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

//! L-HRULE (R-17, `sonda386.py`): the horizontal line of Word, a `v:rect`
//! with `o:hr`, is as wide as the column and takes a line of the text size
//! of the paragraph, whatever its run and its mark say.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(host: &str) -> Composed {
    let dir = TempDir::new("horizontal-rule");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let word = |text: &str| format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>");
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="40"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&(word("aa") + host + &word("bb")))
        .with_styles(&styles);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

/// A small paragraph that holds only `content`.
fn small(content: &str) -> String {
    let size = r#"<w:rPr><w:sz w:val="10"/></w:rPr>"#;
    format!("<w:p><w:pPr>{size}</w:pPr><w:r>{size}{content}</w:r></w:p>")
}

const RULE: &str = concat!(
    r#"<w:pict xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office">"#,
    r##"<v:rect style="width:0;height:1.5pt" o:hralign="center" o:hrstd="t" o:hr="t" "##,
    r##"fillcolor="#a0a0a0" stroked="f"/></w:pict>"##
);

/// The step from the first word to the last one.
fn step(composed: &Composed) -> i32 {
    let lines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| line.runs.iter().any(|run| !run.glyphs.is_empty()))
        .map(|line| line.baseline_tw.get())
        .collect();
    (lines[lines.len() - 1] - lines[0]).abs()
}

#[test]
fn the_line_is_as_wide_as_the_column() {
    let composed = compose(&small(RULE));
    let page = &composed.document.pages[0];
    let widths: Vec<i32> = page.textboxes.iter().map(|b| b.width_tw.get()).collect();
    assert_eq!(widths, [11906 - 2 * 720]);
}

#[test]
fn its_paragraph_has_the_text_size() {
    let plain = compose("<w:p/>");
    assert_eq!(step(&compose(&small(RULE))), step(&plain));
    assert!(step(&compose(&small(""))) < step(&plain));
}

#[test]
fn behind_a_text_it_takes_a_line_of_its_own() {
    let run = r#"<w:r><w:t>cc</w:t></w:r>"#;
    let after = compose(&format!("<w:p>{run}<w:r>{RULE}</w:r></w:p>"));
    let two = compose(&format!("<w:p>{run}</w:p><w:p/>"));
    assert_eq!(step(&after), step(&two));
    let top = |composed: &Composed| composed.document.pages[0].textboxes[0].y_tw.get();
    let alone = compose(&format!("<w:p>{run}</w:p><w:p><w:r>{RULE}</w:r></w:p>"));
    assert_eq!(top(&after), top(&alone));
}

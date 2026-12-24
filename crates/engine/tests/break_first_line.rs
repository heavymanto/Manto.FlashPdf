// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-BREAK-FIRSTLINE: the text behind a page or column break that opens
//! the paragraph still owns the first-line indent; behind a plain line
//! break, or a break after some text, it takes the left indent.
//! LibreOffice probe `TMP\confronto\sonde\sonda15.py`; carrier L5-227.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The x of the last line, from the 1000 tw margin, of a paragraph with
/// left indent 2000 and first line at 800.
fn text_x(before: &str, kind: &str) -> i32 {
    let dir = TempDir::new("break-first-line");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles).with_sectpr(concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
    ));
    spec.extra_body = format!(
        concat!(
            r#"<w:p><w:r><w:t>body</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr><w:ind w:left="2000" w:hanging="1200"/></w:pPr>"#,
            r#"<w:r>{}<w:br w:type="{}"/><w:t>coda</w:t></w:r></w:p>"#
        ),
        before, kind
    );
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = composed.document.pages.last().expect("a page");
    let line = page.lines.last().expect("the text line");
    line.runs.first().expect("the text run").x_tw.get() - 1000
}

#[test]
fn a_leading_page_or_column_break_keeps_the_first_line_indent() {
    assert_eq!(text_x("", "page"), 802);
    assert_eq!(text_x("", "column"), 802);
}

#[test]
fn a_line_break_or_a_later_break_takes_the_left_indent() {
    assert_eq!(text_x("", "textWrapping"), 2002);
    assert_eq!(text_x("<w:t>pre</w:t>", "page"), 2002);
    assert_eq!(text_x("<w:t>pre</w:t>", "column"), 2002);
}

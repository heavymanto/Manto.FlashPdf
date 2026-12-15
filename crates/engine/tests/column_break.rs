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

//! L1 tests of the explicit column break reaching the layout (L-COLW
//! stage c, engine wiring): a `w:br type="column"` in a two-column
//! section ends the column the text before it sits in, and the text
//! after it opens the second column at its top. Before the wiring the
//! engine emitted `column_break_after = false` everywhere, so the
//! layout's column advance was inert on real documents.
//!
//! Observed through the rendered page: the post-break text sits at the
//! x of the second column, not at the first.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// One paragraph: `pre`, a column break, `post`.
fn para_column_break(pre: &str, post: &str) -> String {
    format!(
        concat!(
            r#"<w:p>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{pre}</w:t></w:r>"#,
            r#"<w:r>{rpr}<w:br w:type="column"/></w:r>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{post}</w:t></w:r></w:p>"#,
        ),
        rpr = RPR,
        pre = pre,
        post = post,
    )
}

/// A4 body with a two-column section (`w:cols num=2 space=720`).
fn two_column_sectpr() -> String {
    concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" "#,
        r#"w:header="720" w:footer="720" w:gutter="0"/>"#,
        r#"<w:cols w:num="2" w:space="720"/></w:sectPr>"#,
    )
    .to_string()
}

#[test]
fn a_column_break_moves_the_following_text_to_the_second_column() {
    let dir = TempDir::new("column-break-wiring");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: Vec::new(),
            extra_body: para_column_break("aaaaaa", "bbbbbb"),
            sectpr: Some(two_column_sectpr()),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let first_x = lines[0].runs[0].x_tw.get();
    let last_x = lines.last().expect("a line").runs[0].x_tw.get();
    assert!(
        last_x > first_x,
        "the text after the column break must sit in the second column \
         (first x {first_x}, last x {last_x})"
    );
}

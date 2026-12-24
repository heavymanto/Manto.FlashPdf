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

//! L-COLDEEP: a continuous section behind columns starts below the
//! deepest one, not below the last; its spacing still collapses with
//! the last paragraph of the text. LibreOffice probe
//! `TMP\confronto\sonde\sonda40.py`; carrier L5-227.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

fn sect(columns: usize) -> String {
    format!(
        concat!(
            r#"<w:sectPr><w:type w:val="continuous"/><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000" "#,
            r#"w:header="0" w:footer="0" w:gutter="0"/><w:cols w:num="{}" w:space="400"/></w:sectPr>"#
        ),
        columns
    )
}

/// A paragraph of one exact 400 tw line.
fn par(text: &str, before: i32, after: i32, sect: &str, lead: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="{}" w:after="{}" w:line="400" w:lineRule="exact"/>"#,
            r#"{}</w:pPr>{}<w:r>{}<w:t>{}</w:t></w:r></w:p>"#
        ),
        before, after, sect, lead, RPR, text
    )
}

/// How far below the opening line the text behind the columns sits:
/// `lines` per column, the `after` of the longest and of the last
/// column, the `before` of the text.
fn below(lines: &[usize], longest_after: i32, last_after: i32, before: i32) -> i32 {
    let mut body = par("open", 0, 0, &sect(1), "");
    for (column, count) in lines.iter().enumerate() {
        for line in 0..*count {
            let ends_column = line + 1 == *count;
            let ends = ends_column && column + 1 == lines.len();
            let after = match (ends_column, ends) {
                (_, true) => last_after,
                (true, false) => longest_after,
                _ => 0,
            };
            let lead = if column > 0 && line == 0 {
                r#"<w:r><w:br w:type="column"/></w:r>"#
            } else {
                ""
            };
            let sect = if ends {
                sect(lines.len())
            } else {
                String::new()
            };
            body += &par("text", 0, after, &sect, lead);
        }
    }
    body += &par("end", before, 0, "", "");
    let dir = TempDir::new("column-deepest");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: Vec::new(),
            extra_body: body,
            sectpr: Some(sect(1)),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let deepest = lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .max();
    deepest.expect("a line") - lines[0].baseline_tw.get()
}

#[test]
fn the_text_starts_below_the_deepest_column() {
    assert_eq!(below(&[1, 5], 0, 0, 0), 6 * 400);
    assert_eq!(below(&[5, 1], 0, 0, 0), 6 * 400);
    assert_eq!(below(&[1, 5, 1], 0, 0, 0), 6 * 400);
    assert_eq!(below(&[2, 5, 3], 0, 0, 0), 6 * 400);
}

#[test]
fn the_spacing_comes_from_the_last_paragraph_of_the_text() {
    assert_eq!(below(&[5, 1], 200, 0, 0), 6 * 400);
    assert_eq!(below(&[5, 1], 0, 200, 0), 6 * 400 + 200);
    assert_eq!(below(&[5, 1], 200, 0, 300), 6 * 400 + 300);
}

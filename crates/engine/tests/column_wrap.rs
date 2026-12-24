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

//! L-COLWRAP: in a section of unequal columns (`w:equalWidth="0"`) the
//! text wraps at the width of the column it sits in, counted on the
//! explicit column breaks. Carrier L5-227: a question in the first,
//! widest column wrapped as if the five columns were equal.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// Twelve words of 440 tw, 495 with their space.
fn words(column_break: bool) -> String {
    let lead = if column_break {
        r#"<w:r><w:br w:type="column"/></w:r>"#
    } else {
        ""
    };
    let text = ["aaaa"; 12].join(" ");
    format!(r#"<w:p>{lead}<w:r>{RPR}<w:t>{text}</w:t></w:r></w:p>"#)
}

/// How many lines start at each x, in reading order.
fn lines_per_column(body: String, cols: &str) -> Vec<usize> {
    let dir = TempDir::new("column-wrap");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let sectpr = format!(
        concat!(
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" "#,
            r#"w:header="720" w:footer="720" w:gutter="0"/>{}</w:sectPr>"#
        ),
        cols
    );
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: Vec::new(),
            extra_body: body,
            sectpr: Some(sectpr),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let mut columns: Vec<(i32, usize)> = Vec::new();
    for line in &composed.document.pages[0].lines {
        let Some(run) = line.runs.first() else {
            continue;
        };
        let x = run.x_tw.get();
        match columns.last_mut() {
            Some((last, count)) if *last == x => *count += 1,
            _ => columns.push((x, 1)),
        }
    }
    columns.into_iter().map(|(_, count)| count).collect()
}

const UNEQUAL: &str = concat!(
    r#"<w:cols w:num="3" w:space="720" w:equalWidth="0"><w:col w:w="3000" w:space="100"/>"#,
    r#"<w:col w:w="1500" w:space="100"/><w:col w:w="4300"/></w:cols>"#
);

#[test]
fn each_column_wraps_at_its_own_width() {
    // 3000 takes six words a line, 1500 three, 4300 eight.
    let body = [words(false), words(true), words(true)].concat();
    assert_eq!(lines_per_column(body, UNEQUAL), [2, 4, 2]);
}

#[test]
fn the_paragraphs_behind_a_break_stay_in_its_column() {
    let body = [words(false), words(true), words(false), words(true)].concat();
    assert_eq!(lines_per_column(body, UNEQUAL), [2, 8, 2]);
}

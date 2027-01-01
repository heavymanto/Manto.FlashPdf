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

use std::collections::BTreeMap;

use engine::{Composed, Engine, EngineOptions};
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

/// How many lines start at each x, from the left.
fn lines_per_column(body: String, cols: &str) -> Vec<usize> {
    let mut columns = BTreeMap::new();
    for line in &compose(body, cols).document.pages[0].lines {
        if let Some(run) = line.runs.first() {
            *columns.entry(run.x_tw.get()).or_insert(0) += 1;
        }
    }
    columns.into_values().collect()
}

fn compose(body: String, cols: &str) -> Composed {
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
    engine.compose(&docx).expect("the fixture composes")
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

/// The left edge of each column of the first page from the first one,
/// with the widest line in it, in words of five characters.
fn words_per_column(body: String, cols: &str) -> Vec<(i32, usize)> {
    let mut columns = BTreeMap::new();
    for line in &compose(body, cols).document.pages[0].lines {
        if let Some(run) = line.runs.first() {
            let glyphs: usize = line.runs.iter().map(|run| run.glyphs.len()).sum();
            let widest = columns.entry(run.x_tw.get()).or_insert(0);
            *widest = glyphs.div_ceil(5).max(*widest);
        }
    }
    let first = *columns.keys().next().expect("a column");
    columns.into_iter().map(|(x, n)| (x - first, n)).collect()
}

#[test]
fn text_that_flows_on_wraps_at_the_width_of_the_new_column() {
    // L-COLFLOW (`sonda373.py`): one long paragraph, then many short ones.
    let long = format!(
        r#"<w:p><w:r>{RPR}<w:t>{}</w:t></w:r></w:p>"#,
        ["aaaa"; 2000].join(" ")
    );
    let widest = |body| {
        let columns = words_per_column(body, UNEQUAL);
        columns.into_iter().map(|(_, n)| n).collect::<Vec<_>>()
    };
    assert_eq!(widest(long), [6, 3, 8]);
    assert_eq!(widest(words(false).repeat(200)), [6, 3, 8]);
}

#[test]
fn the_columns_fill_the_page_in_proportion() {
    // L-COLFIT (`sonda374.py`): a column with the half gaps beside it takes
    // its share of the 9026 twips, the gaps keep their width.
    let cols = concat!(
        r#"<w:cols w:num="2" w:space="720" w:equalWidth="0"><w:col w:w="2000" w:space="200"/>"#,
        r#"<w:col w:w="2800"/></w:cols>"#
    );
    // 2100 of 5000 is 3790: 3690 twips and seven words, from 3890 on 5136.
    let body = words(false).repeat(200);
    assert_eq!(words_per_column(body, cols), [(0, 7), (3890, 10)]);
}

#[test]
fn balanced_columns_keep_the_most_in_the_first() {
    // L-COLREFLOW (`sonda705.py`): six words a line, then three. The columns
    // are as short as the text allows, wrapped again where it goes on.
    let cols = concat!(
        r#"<w:sectPr><w:type w:val="continuous"/><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" "#,
        r#"w:header="720" w:footer="720" w:gutter="0"/>"#,
        r#"<w:cols w:num="2" w:space="720" w:equalWidth="0"><w:col w:w="3100" w:space="4326"/>"#,
        r#"<w:col w:w="1600"/></w:cols></w:sectPr>"#
    );
    for count in [40, 56, 60, 66, 75, 90, 110, 120] {
        let text = vec!["aaaa"; count].join(" ");
        let body = format!(
            r#"<w:p><w:pPr>{cols}</w:pPr><w:r>{RPR}<w:t>{text}</w:t></w:r></w:p>
            <w:p><w:pPr><w:ind w:left="200"/></w:pPr><w:r>{RPR}<w:t>aaaa</w:t></w:r></w:p>"#
        );
        let lines = lines_per_column(body, r#"<w:type w:val="continuous"/>"#);
        let first = count.div_ceil(9);
        let second = (count - 6 * first).div_ceil(3);
        assert_eq!(lines, [first, 1, second], "{count} words");
    }
}

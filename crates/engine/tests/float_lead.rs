// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-FLOATLEAD (R-22): the first line below a floating table, whole or cut
//! between two pages, `sonda407.py` and `sonda408.py`.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The distance from the last line of the table to the first line of the
/// text below it, and from that to the next paragraph.
fn below(rows: usize, spacing: &str) -> (i32, i32) {
    let dir = TempDir::new("float-lead");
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
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="5000"/>"#,
        r#"<w:pgMar w:top="1000" w:right="1440" w:bottom="1000" w:left="1440"/></w:sectPr>"#
    ));
    let row = concat!(
        r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9026" w:type="dxa"/></w:tcPr>"#,
        "<w:p><w:r><w:t>AB</w:t></w:r></w:p></w:tc></w:tr>"
    );
    spec.extra_body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblpPr w:leftFromText="180" w:rightFromText="180""#,
            r#" w:vertAnchor="text" w:tblpX="6" w:tblpY="1"/><w:tblW w:w="9026" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="9026"/>"#,
            r#"</w:tblGrid>{}</w:tbl><w:p><w:pPr><w:spacing {}/></w:pPr>"#,
            r#"<w:r><w:t>AB</w:t></w:r></w:p><w:p><w:r><w:t>AB</w:t></w:r></w:p>"#
        ),
        row.repeat(rows),
        spacing
    );
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), if rows > 10 { 2 } else { 1 });
    let lines = &pages[pages.len() - 1].lines;
    let mut at: Vec<i32> = lines.iter().map(|line| line.baseline_tw.get()).collect();
    at.sort_unstable();
    let [.., table, first, next] = at[..] else {
        panic!("three lines at least: {at:?}");
    };
    (first - table, next - first)
}

const WHOLE: usize = 4;
const CUT: usize = 16;

#[test]
fn a_proportional_line_grows_below_a_cut_table_too() {
    for rows in [WHOLE, CUT] {
        let (single, step) = below(rows, r#"w:line="240" w:lineRule="auto""#);
        let (double, _) = below(rows, r#"w:line="480" w:lineRule="auto""#);
        assert!(
            (double - single - step).abs() <= 1,
            "{rows}: {single} {double}"
        );
    }
}

#[test]
fn a_minimum_height_does_not_count_on_the_first_line() {
    for rows in [WHOLE, CUT] {
        let single = below(rows, r#"w:line="240" w:lineRule="auto""#);
        let minimum = below(rows, r#"w:line="600" w:lineRule="atLeast""#);
        assert_eq!(single, minimum, "{rows}");
    }
}

#[test]
fn the_space_before_is_lost_below_a_cut_table_only() {
    for (rows, kept) in [(WHOLE, 200), (CUT, 0)] {
        let plain = below(rows, r#"w:line="240" w:lineRule="auto""#);
        let spaced = below(rows, r#"w:before="200" w:line="240" w:lineRule="auto""#);
        assert_eq!(spaced.0 - plain.0, kept, "{rows}");
    }
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-FLOATBESIDE: a body table with `w:tblpPr`, `vertAnchor="text"` and no
//! `w:horzAnchor` floats like any other, and the paragraphs behind it run
//! beside it when their first word fits next to it (an empty paragraph
//! needs 400 tw); otherwise they go below. LibreOffice probes
//! `TMP\confronto\sonde\sonda16.py`, `sonda17.py`; carrier L5-183.
//!
//! The text area is 9906 tw wide, every line and every row 400 tw high.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("float-beside");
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
    spec.settings_xml = Some(format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting w:name="compatibilityMode" "#,
            r#"w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#
        ),
        support::W_NS
    ));
    spec.extra_body = body.to_string();
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

fn par(ppr: &str, run: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/>"#,
            r#"{}</w:pPr><w:r>{}</w:r></w:p>"#
        ),
        ppr, run
    )
}

fn float(width: i32, x: i32, rows: usize) -> String {
    let row = format!(
        concat!(
            r#"<w:tr><w:trPr><w:trHeight w:val="400" w:hRule="exact"/></w:trPr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="{}" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr>"#
        ),
        width
    );
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblpPr w:leftFromText="180" w:rightFromText="180" "#,
            r#"w:vertAnchor="text" w:tblpX="{}" w:tblpY="1"/><w:tblW w:w="{}" w:type="dxa"/>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid>{}</w:tbl>"#
        ),
        x,
        width,
        width,
        row.repeat(rows)
    )
}

/// The last text line: its x from the margin and its row, counted from
/// the line before the table.
fn last(table: String, rest: &str) -> (i32, i32) {
    let top = par("", "<w:t>top</w:t>");
    let composed = compose(&format!("{top}{table}{rest}"));
    let lines: Vec<_> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| (line.runs[0].x_tw.get() - 1000, line.baseline_tw.get()))
        .collect();
    let (x, y) = *lines.last().expect("the text line");
    (x, (y - lines[0].1 + 200) / 400)
}

const WORD: &str = "<w:t>word</w:t>";

#[test]
fn the_text_runs_beside_the_table() {
    assert_eq!(last(float(8421, 0, 6), &par("", WORD)), (8603, 1));
    let two = par("", WORD) + &par("", WORD);
    assert_eq!(last(float(8421, 0, 6), &two), (8603, 2));
}

#[test]
fn an_empty_paragraph_takes_its_line_beside_the_table() {
    let rest = par("", "") + &par("", WORD);
    assert_eq!(last(float(8421, 0, 6), &rest), (8603, 2));
}

#[test]
fn the_left_side_comes_first() {
    assert_eq!(last(float(7000, 1000, 6), &par("", WORD)), (2, 1));
    // The indent leaves the left side too narrow: the right side serves.
    let indented = par(r#"<w:ind w:left="600"/>"#, WORD);
    assert_eq!(last(float(7000, 1000, 6), &indented), (8182, 1));
}

#[test]
fn a_word_that_does_not_fit_goes_below() {
    assert_eq!(last(float(9700, 0, 6), &par("", WORD)), (2, 7));
    let narrow = par(r#"<w:ind w:right="1000"/>"#, WORD);
    assert_eq!(last(float(8421, 0, 6), &narrow), (2, 7));
}

#[test]
fn past_the_table_the_text_returns_to_the_margin() {
    let rest = par("", "").repeat(6) + &par("", WORD);
    assert_eq!(last(float(8421, 0, 6), &rest), (2, 7));
}

#[test]
fn a_page_break_beside_the_table_stays_on_its_page() {
    // The table leaves no line below itself on page 1.
    let body = par("", "<w:t>top</w:t>")
        + &float(8421, 0, 36)
        + &par("", r#"<w:br w:type="page"/>"#)
        + &par("", WORD);
    assert_eq!(compose(&body).document.pages.len(), 2);
}

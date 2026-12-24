// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! R-23 (L-ROWCHAIN): a row whose first cell opens with `w:keepNext`
//! never splits and stays on the page where the next row starts.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("row-chain");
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

fn keep(run: &str) -> String {
    par("<w:keepNext/>", run)
}

/// One row per entry: whether its first paragraph is kept, its lines.
fn table(rows: &[(bool, usize)]) -> String {
    let rows: String = rows
        .iter()
        .map(|(kept, lines)| {
            let first = if *kept { keep(CELL) } else { par("", CELL) };
            format!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9906" w:type="dxa"/></w:tcPr>{first}{}</w:tc></w:tr>"#,
                par("", CELL).repeat(lines - 1)
            )
        })
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="9906" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="9906"/></w:tblGrid>{}</w:tbl>"#
        ),
        rows
    )
}

fn before(lines: usize) -> String {
    par("", "").repeat(lines)
}

/// The lines of every page.
fn pages(body: String) -> Vec<usize> {
    let composed = compose(&body);
    let pages = &composed.document.pages;
    pages.iter().map(|page| page.lines.len()).collect()
}

const CELL: &str = "<w:t>cell</w:t>";
const KEPT: (bool, usize) = (true, 1);
const FREE: (bool, usize) = (false, 1);

#[test]
fn a_chain_that_does_not_fit_moves_whole() {
    let mut rows = vec![KEPT; 10];
    rows.push(FREE);
    assert_eq!(pages(before(30) + &table(&rows)), [30, 11]);
    // The rows before the chain stay.
    rows.insert(0, FREE);
    assert_eq!(pages(before(30) + &table(&rows)), [31, 11]);
}

#[test]
fn the_title_follows_the_chain() {
    let mut rows = vec![KEPT; 10];
    rows.push(FREE);
    assert_eq!(
        pages(before(30) + &keep("<w:t>title</w:t>") + &table(&rows)),
        [30, 12]
    );
}

#[test]
fn the_start_of_the_next_row_is_enough() {
    assert_eq!(pages(before(30) + &table(&[KEPT, (false, 18)])), [37, 12]);
}

#[test]
fn a_kept_row_never_splits() {
    assert_eq!(pages(before(30) + &table(&[(true, 18)])), [30, 18]);
    assert_eq!(pages(before(30) + &table(&[(false, 18)])), [37, 11]);
}

#[test]
fn a_chain_longer_than_a_page_moves_once_then_splits() {
    assert_eq!(pages(before(20) + &table(&[KEPT; 60])), [20, 37, 23]);
    assert_eq!(
        pages(before(20) + &keep("<w:t>title</w:t>") + &table(&[KEPT; 60])),
        [20, 37, 24]
    );
    // Once the chain has moved, its rows split again (L4-126).
    let mut rows = vec![KEPT; 36];
    rows.extend([(true, 4), FREE]);
    assert_eq!(pages(before(20) + &table(&rows)), [20, 37, 4]);
    // A row taller than a page still ends.
    let tall = pages(before(20) + &table(&[KEPT, (true, 80), FREE]));
    assert_eq!(tall.iter().sum::<usize>(), 102);
}

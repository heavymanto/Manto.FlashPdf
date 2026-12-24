// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-KEEPTBL: a `w:keepNext` paragraph in front of a table follows the
//! table when its first row leaves for the next page, with every
//! `w:keepNext` paragraph in front of it. LibreOffice probe
//! `TMP\confronto\sonde\sonda30.py`.
//!
//! The text area holds 37 lines of 400 tw.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("keep-table");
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

fn table(rows: usize, row_props: &str, lines: usize) -> String {
    let row = format!(
        concat!(
            r#"<w:tr><w:trPr>{}</w:trPr><w:tc><w:tcPr><w:tcW w:w="9906" w:type="dxa"/></w:tcPr>"#,
            r#"{}</w:tc></w:tr>"#
        ),
        row_props,
        par("", "<w:t>cell</w:t>").repeat(lines)
    );
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="9906" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="9906"/></w:tblGrid>{}</w:tbl>"#
        ),
        row.repeat(rows)
    )
}

/// The lines of every page.
fn pages(body: String) -> Vec<usize> {
    let composed = compose(&body);
    let pages = &composed.document.pages;
    pages.iter().map(|page| page.lines.len()).collect()
}

const TITLE: &str = "<w:t>title</w:t>";
const WHOLE: &str = "<w:cantSplit/>";

#[test]
fn the_title_follows_the_table() {
    let before = par("", "").repeat(36);
    assert_eq!(
        pages(before.clone() + &keep(TITLE) + &table(3, "", 1)),
        [36, 4]
    );
    // Without `keepNext` it stays.
    assert_eq!(pages(before + &par("", TITLE) + &table(3, "", 1)), [37, 3]);
}

#[test]
fn the_title_stays_with_a_row_that_fits() {
    let before = par("", "").repeat(35);
    assert_eq!(pages(before + &keep(TITLE) + &table(3, "", 1)), [37, 2]);
}

#[test]
fn a_row_that_cannot_split_takes_the_title_along() {
    let before = par("", "").repeat(34);
    let title = keep(TITLE);
    assert_eq!(
        pages(before.clone() + &title + &table(1, WHOLE, 3)),
        [34, 4]
    );
    assert_eq!(pages(before + &title + &table(1, "", 3)), [37, 1]);
}

#[test]
fn a_tall_declared_row_takes_the_title_along() {
    let before = par("", "").repeat(34);
    let tall = r#"<w:trHeight w:val="1600" w:hRule="exact"/>"#;
    assert_eq!(pages(before + &keep(TITLE) + &table(1, tall, 1)), [34, 2]);
}

#[test]
fn the_whole_chain_of_titles_moves() {
    let before = par("", "").repeat(34);
    let titles = keep(TITLE) + &keep(TITLE) + &keep("");
    assert_eq!(pages(before + &titles + &table(2, "", 1)), [34, 5]);
}

#[test]
fn a_title_that_opens_the_page_never_loops() {
    // The row is taller than a page: it splits or moves, once.
    let body = keep(TITLE) + &table(1, WHOLE, 50);
    assert_eq!(pages(body).iter().sum::<usize>(), 51);
}

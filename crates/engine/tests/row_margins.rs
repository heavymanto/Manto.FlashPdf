// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-ROWMARGIN: the top and bottom margins of a row are the largest
//! of its cells' own, where `w:tcMar` replaces the table's default even
//! when it is smaller. LibreOffice probe
//! `TMP\confronto\sonde\sonda31.py`; carrier L5-232.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("row-margins");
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

fn margins(tag: &str, top: i32, bottom: i32) -> String {
    format!(
        concat!(
            r#"<w:{}><w:top w:w="{}" w:type="dxa"/>"#,
            r#"<w:bottom w:w="{}" w:type="dxa"/></w:{}>"#
        ),
        tag, top, bottom, tag
    )
}

/// Where the cell text and the text behind a one-row table sit, from
/// the line before it. The table declares 200 tw above and below.
fn rows(cells: [Option<(i32, i32)>; 2]) -> [i32; 2] {
    let cells: String = cells
        .iter()
        .map(|own| {
            format!(
                r#"<w:tc><w:tcPr><w:tcW w:w="4900" w:type="dxa"/>{}</w:tcPr>{}</w:tc>"#,
                own.map_or(String::new(), |(top, bottom)| margins("tcMar", top, bottom)),
                par("", "<w:t>cell</w:t>")
            )
        })
        .collect();
    let table = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="9800" w:type="dxa"/><w:tblLayout w:type="fixed"/>{}"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="4900"/><w:gridCol w:w="4900"/></w:tblGrid>"#,
            r#"<w:tr>{}</w:tr></w:tbl>"#
        ),
        margins("tblCellMar", 200, 200),
        cells
    );
    let word = par("", "<w:t>word</w:t>");
    let composed = compose(&format!("{word}{table}{word}"));
    let lines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    [lines[1] - lines[0], lines[3] - lines[0]]
}

#[test]
fn the_cells_replace_the_margins_of_the_table() {
    assert_eq!(rows([None, None]), [600, 1200]);
    assert_eq!(rows([Some((0, 0)), Some((0, 0))]), [400, 800]);
    assert_eq!(rows([Some((100, 50)), Some((0, 0))]), [500, 950]);
    assert_eq!(rows([Some((400, 0)), Some((0, 400))]), [800, 1600]);
}

#[test]
fn a_cell_without_its_own_keeps_those_of_the_table() {
    assert_eq!(rows([Some((0, 0)), None]), [600, 1200]);
    assert_eq!(rows([None, Some((400, 400))]), [800, 1600]);
}

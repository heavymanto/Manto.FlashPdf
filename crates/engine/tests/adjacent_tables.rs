// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TBLADJ-SLACK: a table right behind another starts where a
//! paragraph would, below the whole box of the departing row: the
//! room a declared height leaves under the text counts, and an exact
//! height below the text's own cuts it. LibreOffice probe
//! `TMP\confronto\sonde\sonda23.py`; carriers L2-020, L2-019.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("adjacent-tables");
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

fn table(text: &str, height: &str, align: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="9906" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="9906"/></w:tblGrid><w:tr><w:trPr>{}</w:trPr>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="9906" w:type="dxa"/>{}</w:tcPr>{}</w:tc></w:tr></w:tbl>"#
        ),
        height,
        align,
        par("", text)
    )
}

/// How far the content behind a 400 tw line in a row of this height
/// sits below that row's top, as a line box top.
fn next_top(height: &str, align: &str, next: String) -> i32 {
    let top = par("", "<w:t>top</w:t>");
    let composed = compose(&format!("{top}{}{next}", table("", height, align)));
    let lines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .collect();
    lines[1] - lines[0] - 400
}

const WORD: &str = "<w:t>word</w:t>";
const TALL: &str = r#"<w:trHeight w:val="1000"/>"#;
const EXACT: &str = r#"<w:trHeight w:val="1000" w:hRule="exact"/>"#;
const SHORT: &str = r#"<w:trHeight w:val="300" w:hRule="exact"/>"#;

#[test]
fn the_next_table_starts_below_the_declared_height() {
    for height in [TALL, EXACT] {
        for align in [
            "",
            r#"<w:vAlign w:val="center"/>"#,
            r#"<w:vAlign w:val="bottom"/>"#,
        ] {
            let next = table(WORD, "", "");
            assert_eq!(next_top(height, align, next), 1000, "{height} {align}");
        }
    }
    assert_eq!(next_top("", "", table(WORD, "", "")), 400);
}

#[test]
fn an_exact_height_below_the_text_counts_as_declared() {
    assert_eq!(next_top(SHORT, "", table(WORD, "", "")), 300);
    assert_eq!(next_top(SHORT, "", par("", WORD)), 300);
}

/// L-TBLADJ-PEN (R-22): between two tables stands the thicker of the
/// borders they turn to each other. LibreOffice probe `sonda647.py`.
#[test]
fn the_thicker_border_parts_two_tables() {
    let ruled = |side: &str, style: &str, size: u32| {
        let borders = format!(
            r#"</w:tcW><w:tcBorders><w:{side} w:val="{style}" w:sz="{size}" w:space="0" w:color="auto"/></w:tcBorders>"#
        );
        table(WORD, "", "").replace(
            r#"<w:tcW w:w="9906" w:type="dxa"/>"#,
            &format!(r#"<w:tcW w:w="9906" w:type="dxa">{borders}"#),
        )
    };
    let gap = |above: String, below: String| {
        let composed = compose(&format!("{above}{below}"));
        let lines = &composed.document.pages[0].lines;
        lines[1].baseline_tw.get() - lines[0].baseline_tw.get() - 400
    };
    let plain = || table(WORD, "", "");
    assert_eq!(gap(plain(), plain()), 0);
    assert_eq!(gap(ruled("bottom", "single", 24), plain()), 60);
    assert_eq!(gap(plain(), ruled("top", "single", 24)), 60);
    assert_eq!(
        gap(ruled("bottom", "single", 24), ruled("top", "single", 24)),
        60
    );
    assert_eq!(gap(ruled("bottom", "double", 24), plain()), 180);
    assert_eq!(
        gap(ruled("bottom", "double", 24), ruled("top", "single", 24)),
        180
    );
}

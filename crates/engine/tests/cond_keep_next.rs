// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-CONDKEEP: the `w:keepNext` of a table-style condition chains the
//! rows it covers, below the paragraph style of their cells.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("cond-keep");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Free"><w:name w:val="Free"/>"#,
            r#"<w:pPr><w:keepNext w:val="0"/></w:pPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Grid"><w:name w:val="Grid"/>"#,
            r#"<w:tblStylePr w:type="firstRow"><w:pPr><w:keepNext/></w:pPr></w:tblStylePr>"#,
            r#"</w:style></w:styles>"#,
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

/// A one-line row above a tall one, in the `Grid` style.
fn table(first_row: u8, ppr: &str) -> String {
    let row = |props: &str, ppr: &str| {
        format!(
            r#"<w:tr>{props}<w:tc><w:tcPr><w:tcW w:w="9906" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            par(ppr, "<w:t>cell</w:t>")
        )
    };
    let tall = r#"<w:trPr><w:trHeight w:val="3000"/></w:trPr>"#;
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grid"/><w:tblW w:w="9906" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/><w:tblLook w:firstRow="{}" w:noHBand="1"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9906"/></w:tblGrid>{}{}</w:tbl>"#
        ),
        first_row,
        row("", ppr),
        row(tall, "")
    )
}

/// The lines of every page.
fn pages(body: String) -> Vec<usize> {
    let composed = compose(&body);
    let pages = &composed.document.pages;
    pages.iter().map(|page| page.lines.len()).collect()
}

#[test]
fn the_first_row_condition_chains_the_row() {
    let before = par("", "").repeat(32);
    assert_eq!(pages(before.clone() + &table(1, "")), [32, 2]);
    assert_eq!(pages(before + &table(0, "")), [33, 1]);
}

#[test]
fn the_paragraph_style_wins_over_the_condition() {
    let before = par("", "").repeat(32);
    let free = r#"<w:pStyle w:val="Free"/>"#;
    // `w:pStyle` leads the properties in the schema; the parser reads any order.
    assert_eq!(pages(before + &table(1, free)), [33, 1]);
}

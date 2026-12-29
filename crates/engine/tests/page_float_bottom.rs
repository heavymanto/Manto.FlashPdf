// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-FLOATDEPTH (R-32): how far down a floating table placed on the page
//! reaches. LibreOffice probes `TMP\\confronto\\sonde\\sonda536.py` and
//! `sonda537.py`.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn lines(count: usize) -> String {
    r#"<w:p><w:r><w:t>word</w:t></w:r></w:p>"#.repeat(count)
}

fn table(tblpr: &str, cells: &[String]) -> String {
    let rows: String = cells
        .iter()
        .map(|cell| {
            format!(
                concat!(
                    r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="5000" w:type="dxa"/></w:tcPr>"#,
                    r#"{}</w:tc></w:tr>"#
                ),
                cell
            )
        })
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{}<w:tblW w:w="5000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="5000"/></w:tblGrid>{}</w:tbl>"#
        ),
        tblpr, rows
    )
}

/// How many lines of the table, 220 tw each, stand on the first page. The
/// text runs from 1000 to 15838, the table starts at 3000.
fn first_page(mode: u32, cells: &[String]) -> usize {
    let dir = TempDir::new("page-float-bottom");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let place = concat!(
        r#"<w:tblpPr w:leftFromText="141" w:rightFromText="141" w:vertAnchor="page" "#,
        r#"w:horzAnchor="margin" w:tblpX="100" w:tblpY="3000"/>"#
    );
    let body = table(place, cells) + "<w:p/>";
    let mut spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_extra_body(&body)
        .with_sectpr(concat!(
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
        ));
    spec.settings_xml = Some(format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting w:name="compatibilityMode" "#,
            r#"w:uri="http://schemas.microsoft.com/office/word" w:val="{}"/></w:compat></w:settings>"#
        ),
        support::W_NS,
        mode
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let document = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
    .document;
    let filled = |line: &&pdf_out::RenderLine| !line.runs.is_empty();
    document.pages[0].lines.iter().filter(filled).count()
}

// The height from 3000: (15838 - 3000) / 220 = 58 lines down to the text
// bottom, (16838 - 3000) / 220 = 62 down to the page bottom, which comes
// before 3000 + 14838.

#[test]
fn an_old_document_lets_every_content_below_the_margin() {
    let rows: Vec<String> = (0..80).map(|_| lines(1)).collect();
    let nested = table("", &rows) + "<w:p/>";
    assert_eq!(first_page(14, &rows), 62);
    assert_eq!(first_page(14, &[lines(80)]), 62);
    assert_eq!(first_page(14, &[nested]), 62);
}

#[test]
fn a_document_of_mode_15_stops_at_the_margin() {
    let rows: Vec<String> = (0..80).map(|_| lines(1)).collect();
    let nested = table("", &rows) + "<w:p/>";
    assert_eq!(first_page(15, &rows), 58);
    assert_eq!(first_page(15, &[lines(80)]), 58);
    assert_eq!(first_page(15, &[nested]), 58);
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the leading hard page break inside a TABLE CELL
//! (task T28r, law L-A, DOCK-ADV series - ratifica differita alla
//! revisione di serie).
//! The law comes from the T28r passo 0 probes
//! (`TMP\t28\t28r-passo0\verbale-passo0.md`, the DDS1 surgery and
//! the synthetic confirmation): the empty segment a LEADING
//! `w:br type="page"` opens in a cell paragraph costs NO line on
//! the page the break opens - when the row lands whole on the fresh
//! page (by fit, as in the real DDS1), the text anchors at the
//! natural row top. LibreOffice anchors the row IDENTICALLY with
//! and without the break; the phantom pilcrow the cell walk emitted
//! rode onto the fresh page costing one full line (207 tw on the
//! real act, 253 on the synthetic).
//!
//! Corpus immunity: `w:br type="page` inside cells is zero on every
//! corpus tier and the campaign (census-brpage.txt) - the single
//! instance is the DDS1 act itself.
//!
//! RED stage: runtime - the cell walk emits a pilcrow for the empty
//! leading segment, so the break fixture carries TWO lines on page
//! 2 (phantom + TXTOBJ) against the no-break fixture's one.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the tfloating fixture, verbatim.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Grigliatabella">"#,
            r#"<w:name w:val="Table Grid"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// The one-row table whose cell paragraph optionally opens with a
/// hard page break before TXTOBJ (the real DDS1 INTERESSI shape).
fn break_table(with_break: bool) -> String {
    let br = if with_break {
        r#"<w:r><w:rPr><w:sz w:val="8"/></w:rPr><w:br w:type="page"/></w:r>"#
    } else {
        ""
    };
    let cell_para = format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="32" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr>{}"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">TXTOBJ</w:t></w:r></w:p>"#,
        ),
        br
    );
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"</w:tbl>"#,
        ),
        cell_para
    )
}

/// 34 one-line body paragraphs fill page 1 (the fit moves the row to
/// page 2, exactly like the real DDS1 header), then the table.
fn fixture(dir: &TempDir, with_break: bool) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body: Vec<String> = (0..34).map(|i| para(&format!("B{i:02}"))).collect();
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: body,
            extra_body: break_table(with_break),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: Vec::new(),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// Every text-line baseline of the last page, sorted.
fn last_page_baselines(composed: &Composed) -> Vec<i32> {
    let mut v: Vec<i32> = composed
        .document
        .pages
        .last()
        .expect("two pages")
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    v.sort();
    v
}

#[test]
fn a_leading_page_break_in_a_cell_costs_no_line_on_the_opened_page() {
    // Law L-A: LibreOffice anchors the row IDENTICALLY with and
    // without the leading break when the fit moves the row whole to
    // the fresh page (the synthetic probe: LO y 111.946 both). The
    // break fixture's last page must carry ONE line (TXTOBJ) at the
    // SAME baseline as the no-break fixture's.
    let plain = TempDir::new("cellbr-nobr");
    let broken = TempDir::new("cellbr-br");
    let plain_composed = fixture(&plain, false);
    let broken_composed = fixture(&broken, true);
    let expected = last_page_baselines(&plain_composed);
    assert_eq!(
        last_page_baselines(&broken_composed),
        expected,
        "the leading break changes nothing: {:?} vs {:?}",
        last_page_baselines(&broken_composed),
        expected
    );
}

#[test]
fn the_break_cell_composes_one_line() {
    // The composed cell paragraph carries exactly ONE line - the
    // phantom pilcrow of the empty leading segment is gone (the RED
    // stage carried two: pilcrow + TXTOBJ on the fresh page).
    let dir = TempDir::new("cellbr-lines");
    let composed = fixture(&dir, true);
    let page = composed.document.pages.last().expect("two pages");
    assert_eq!(
        page.lines.len(),
        1,
        "no phantom line rides onto the opened page: {:?}",
        page.lines.len()
    );
}

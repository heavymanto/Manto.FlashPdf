// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the declared-row box at the table EXIT (task T28p,
//! DOCK-ADV series - ratifica differita alla revisione di serie).
//! The law comes from the T28p passo 0 probes
//! (`TMP\t28\t28p-passo0\pitch-borders.txt`, both renderers): the
//! row PITCH under a declared height already matches (the T28c
//! laws), but the paragraph AFTER the table anchors on the
//! departing LINE's bottom - the declared box's slack (the atLeast
//! floor above the stack, the exact box below the lines) never
//! joins the outgoing boundary. Measured: with trHeight 300
//! atLeast and a 207-tw stack, LO puts the following paragraph 310
//! tw below the last row's first line - the full box - while the
//! RED stage puts it at 217 (the stack plus the filetto): a
//! 93-tw deficit per table exit, the accumulating drift of the
//! DOCK-ADV content tables.
//!
//! Fixture arithmetic (the tfloating probe-face numbers): text top
//! 720, body baseline 896, b0 = 1173, bt = 10, ascent 176 / descent
//! 44, one 11-pt line per cell (stack 220). Under atLeast 400 the
//! row box is 10 + max(220, 400) = 410: R0 = 1359, row 1 at b 1583,
//! R1 = 1769, box bottom 1993 - the outgoing paragraph anchors at
//! 1769 + (44 + 176) + 10 + 180 = 2179 (the RED stage stops at
//! 1999, the slack missing). Under exact 400 the box is 400: row 1
//! at b 1573, R1 = 1759, box bottom 1973, slack 170 - the anchor
//! reads 2159 (RED: 1989). Without a declaration the exit keeps the
//! line bottom (pin).
//!
//! RED stage: runtime - the outgoing boundary adds the departing
//! row's bottom margin only, so every declared-height expectation
//! below observes the slack-less anchor instead.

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

/// A one-column table with two rows, the given `w:trHeight`.
fn table(tr_height: &str) -> String {
    let trh = if tr_height.is_empty() {
        String::new()
    } else {
        format!(r#"<w:trHeight w:val="400" w:hRule="{tr_height}"/>"#)
    };
    let row = |text: &str| {
        format!(
            concat!(
                r#"<w:tr><w:trPr>{trh}</w:trPr>"#,
                r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{p}</w:tc></w:tr>"#,
            ),
            trh = trh,
            p = para(text)
        )
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>{}{}</w:tbl>"#,
        ),
        row("R0"),
        row("R1")
    )
}

fn fixture(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: body.to_string(),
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

/// Every text-line baseline of the first page, sorted.
fn baselines(composed: &Composed) -> Vec<i32> {
    let mut v: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    v.sort();
    v
}

#[test]
fn atleast_rows_reserve_their_box_at_the_exit() {
    // Law (pitch-borders probe): the outgoing paragraph anchors on
    // the departing row's BOX bottom, not its line bottom. Under
    // atLeast 400 the box is 10 + max(220, 400) = 410: R0 = 1359,
    // row 1 at b 1583, R1 = 1769, box bottom 1993 - AFTER anchors
    // at 1769 + 220 + 10 + 180 (slack) = 2179, not the slack-less
    // 1999 of the RED stage.
    let dir = TempDir::new("exit-atleast");
    let composed = fixture(&dir, &format!("{}{}", table("atLeast"), para("AFTER")));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1769, 2179],
        "the atLeast box joins the exit: {:?}",
        baselines(&composed)
    );
}

#[test]
fn exact_rows_reserve_their_box_at_the_exit() {
    // Under exact 400 the declared box is the whole row (400, no
    // filetto inflation - T28c law L3): row 1 at b 1573, R1 = 1759,
    // box bottom 1973, slack 170 - AFTER anchors at 1759 + 220 + 10
    // + 170 = 2159 (RED: 1989).
    let dir = TempDir::new("exit-exact");
    let composed = fixture(&dir, &format!("{}{}", table("exact"), para("AFTER")));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1759, 2159],
        "the exact box joins the exit: {:?}",
        baselines(&composed)
    );
}

#[test]
fn rows_without_a_declaration_keep_the_exit() {
    // Pin: without `w:trHeight` the rows keep their natural boxes
    // (bt 10 + stack 220 = 230 per row: R0 = 1359, row 1 at b 1403,
    // R1 = 1589) and the exit keeps the departing line's bottom -
    // AFTER at 1589 + 220 + 10 = 1819. (Fixture correction: the
    // first draft reused the atLeast row arithmetic - 1769/1999 -
    // but an undeclared row is its natural 230, not the inflated
    // 410.) This pin survives the T28p change.
    let dir = TempDir::new("exit-nodecl");
    let composed = fixture(&dir, &format!("{}{}", table(""), para("AFTER")));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1589, 1819],
        "the undeclared exit stays: {:?}",
        baselines(&composed)
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3, for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the table alignment `w:tblPr/w:jc` (DOCX-NEW causa 12,
//! law L-TBLJC - ratifica differita). The law, measured black-box on
//! the L2-18 golden (the dedicated document: six identical 6083 tw
//! tables carrying jc None/left/start/center/right/end) and on the
//! L4-92 nested carrier:
//!
//! - left/start (and absent) keep the border at the flow-box left -
//!   the current behavior (golden x0 = 72.0 exact);
//! - CENTER shifts the border by `(box_width - table_width) / 2` -
//!   measured 1634 tw on a 6083 tw table in the 9360 tw Letter
//!   column (expected 1638.5, the ~9 tw LO drawing slack sits under
//!   half a filetto);
//! - RIGHT/END aligns the border's RIGHT edge to the box's right
//!   edge (golden x1 = 540.2 against the 540.0 column edge);
//! - a NESTED centered table reads its HOST CELL border-to-border
//!   as the box (L4-92: border 66.3 + (9586 - 6958)/2 = 132.0 pt =
//!   the golden cluster);
//! - start renders as left, end as right (golden L2-18: start at
//!   77.75 like left, end at 241.35 like right).
//!
//! Fixture arithmetic (probe face at 11 pt, A4 with 720 tw margins:
//! the flow column is 10466 tw): a 4000 tw top-level table with the
//! default style (tblInd 0, cellMar 108) places the text pen at 830
//! (828 content + 2 bias). CENTER moves it by (10466 - 4000)/2 =
//! 3233 to 4063; RIGHT by 6466 to 7296. The nested carrier: a 6000
//! tw host cell (border at 720, content at 828) holding a 2000 tw
//! centered table places its border at 720 + (6000 - 2000)/2 = 2720
//! and the pen at 2830.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// One probe run of six-letter words.
fn para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        text = text,
    )
}

/// The fixture styles: docDefaults give the probe face at 11 pt and
/// zero the paragraph spacing; the default table style carries the
/// corpus margins (tblInd 0, cellMar 0/108/0/108).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// Composes one borderless 4000 tw TOP-LEVEL table with the given
/// `w:jc` whose single cell holds one probe paragraph.
fn compose_top(dir: &TempDir, jc: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>"#,
            r#"{jc}<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>aaaaaa</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        ),
        jc = jc,
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// Composes a 6000 tw host table whose cell holds a 2000 tw NESTED
/// table with the given `w:jc` and one probe paragraph.
fn compose_nested(dir: &TempDir, jc: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let nested = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>"#,
            r#"{jc}<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>aaaaaa</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        ),
        jc = jc,
    );
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>"#,
            r#"{nested}</w:tc></w:tr></w:tbl>"#,
        ),
        nested = nested,
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn center_shifts_the_top_level_table_pen() {
    // Law L-TBLJC: the border moves by (10466 - 4000)/2 = 3233 tw,
    // the pen from 830 to 4063.
    let dir = TempDir::new("tbljc-top-center");
    let composed = compose_top(&dir, r#"<w:jc w:val="center"/>"#);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "one line in the cell");
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        4063,
        "the pen sits at the centered border plus the cell margin"
    );
}

#[test]
fn right_aligns_the_top_level_right_edge() {
    // Law L-TBLJC: the border moves by 10466 - 4000 = 6466 tw, the
    // pen from 830 to 7296.
    let dir = TempDir::new("tbljc-top-right");
    let composed = compose_top(&dir, r#"<w:jc w:val="right"/>"#);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "one line in the cell");
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        7296,
        "the pen sits at the right-aligned border plus the cell margin"
    );
}

#[test]
fn center_shifts_a_nested_table_within_the_host_cell() {
    // Law L-TBLJC nested: the host cell is the box border-to-border
    // (6000 tw at 720) - the nested border moves to 720 + 2000 =
    // 2720 and the pen to 2830.
    let dir = TempDir::new("tbljc-nested-center");
    let composed = compose_nested(&dir, r#"<w:jc w:val="center"/>"#);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "one line in the nested cell");
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        2830,
        "the nested pen sits at the centered border plus the cell margin"
    );
}

#[test]
fn left_keeps_the_current_pen() {
    // start/left (and absent) keep the border at the box left: the
    // pen stays at 830 (the current behavior, golden x0 = 72.0).
    let dir = TempDir::new("tbljc-top-left");
    let composed = compose_top(&dir, r#"<w:jc w:val="left"/>"#);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        830,
        "left/start keeps the border at the flow-box left"
    );
}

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

//! L1 tests of the floating table's BESIDE LANE (task T28o, law O1
//! - DOCK-ADV series, ratifica differita alla revisione di serie).
//! The law comes from the T28o passo 0 probes
//! (`TMP\t28\t28o-passo0\verbale-passo0.md`, the DDS1 replica and
//! the room bisection): the trailing paragraph after a nested
//! floating table goes BESIDE the float only when the lane past
//! the fromText band is positive
//! (`cell width - right margin - float width - rightFromText`);
//! without a lane it PUSHES below the footprint (the T28h L4
//! predicate) and reserves its stack - including its
//! `w:spacing w:before` at the footprint anchor, the errata of the
//! bare `footprint + ascent` formula. The T28m M3c collapse is the
//! lane-positive regime (the empty paragraph beside is invisible).
//!
//! Fixture arithmetic (the tfloating probe-face numbers): ascent
//! 176 / descent 44, text top 720, b0 = 1173, bt = 10, host content
//! top 1183; the float (tblpY 53): top filetto 1236, F1 = 1422,
//! F2 = 1652, content bottom 1696, footprint end 1706; CTRL = 1359.
//! A filling float (3800 over a 3784 content box, fromText 180)
//! leaves the lane at 4000 - 108 - 3800 - 180 = -88: the pushed
//! tail with before 68 anchors at 1706 + 68 + 176 = 1950, its
//! bottom 1994 moves row 1 to 1994 + 10 + 176 = 2180.
//!
//! RED stage: runtime - the M3c collapse is unconditional, so the
//! lane-less empty tail disappears (row 1 at 1892) and the pushed
//! text tail anchors without its before (1882, row 1 at 2112).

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

/// An empty paragraph declaring `w:spacing w:before="68"`.
fn before_tail() -> String {
    r#"<w:p><w:pPr><w:spacing w:before="68"/></w:pPr></w:p>"#.to_string()
}

/// The nested floating table: one column, two rows, tblpY 53, the
/// given width, the fromText band declared at 180.
fn floating_nested(width: i32) -> String {
    let row = |text: &str| {
        format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            ),
            width,
            para(text)
        )
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="53""#,
            r#" w:leftFromText="180" w:rightFromText="180"/>"#,
            r#"<w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid>{}{}</w:tbl>"#,
        ),
        width,
        width,
        row("F1"),
        row("F2")
    )
}

/// The two-column outer table: row 0 hosts the float plus the given
/// trailing paragraph in cell 0 and CTRL in cell 1; row 1 carries
/// one text paragraph per cell (the row-height observer).
fn outer(float_width: i32, trailing: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        floating_nested(float_width),
        trailing,
        para("CTRL"),
        para("R1A"),
        para("R1B")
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
fn an_empty_tail_without_a_lane_pushes_below_the_footprint() {
    // O1b (the DDS1 geometry): the float fills the cell and the
    // fromText band leaves no lane (4000 - 108 - 3800 - 180 = -88),
    // so the EMPTY trailing paragraph pushes below the footprint:
    // its pilcrow anchors at 1706 + before 68 + ascent 176 = 1950
    // and its bottom (1994) moves row 1 to 1994 + 10 + 176 = 2180 -
    // not the M3c collapse of the RED stage (row 1 at 1892).
    let dir = TempDir::new("lane-noroom");
    let composed = fixture(&dir, &outer(3800, &before_tail()));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1422, 1652, 1950, 2180, 2180],
        "the lane-less empty tail pushes with its before: {:?}",
        baselines(&composed)
    );
}

#[test]
fn an_empty_tail_with_a_lane_collapses() {
    // O1a (the M3c regime, pinned): a 2000-wide float leaves the
    // lane at 4000 - 108 - 2000 - 180 = 1712 - the empty trailing
    // paragraph goes beside (invisible) and the exit reserves the
    // footprint alone: row 1 anchors at 1706 + 10 + 176 = 1892.
    // This pin survives the O1 gate.
    let dir = TempDir::new("lane-room");
    let composed = fixture(&dir, &outer(2000, &before_tail()));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1422, 1652, 1892, 1892],
        "the roomy lane keeps the M3c collapse: {:?}",
        baselines(&composed)
    );
}

#[test]
fn a_pushed_text_tail_carries_its_before() {
    // O1b on a text tail (the T28h L4 push keeps applying to text
    // whatever the lane - M3a stays a declared lacuna): the
    // footprint anchor now includes the arriving paragraph's
    // `w:spacing w:before` - TAILW anchors at 1706 + 68 + 176 =
    // 1950 (not the bare 1882 of the RED stage), row 1 at 2180.
    let dir = TempDir::new("lane-text-before");
    let tail = format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="68"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">TAILW</w:t></w:r></w:p>"#,
        ),
    );
    let composed = fixture(&dir, &outer(3800, &tail));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1422, 1652, 1950, 2180, 2180],
        "the pushed tail anchors with its before: {:?}",
        baselines(&composed)
    );
}

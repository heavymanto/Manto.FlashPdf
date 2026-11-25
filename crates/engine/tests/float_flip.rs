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

//! L1 tests of the floating table's PUSH FLIP (task T28q, law Q1 -
//! errata of the T28h L4, DOCK-ADV series, ratifica differita alla
//! revisione di serie).
//! The law comes from the T28q passo 0 surgery on the REAL DDS1
//! (`TMP\t28\t28q-passo0\verbale-passo0.md`): the trailing paragraph
//! of a float-hosting cell pushes below the footprint while the
//! float's top is above the tail's NATURAL BLOCK bottom -
//! `w:spacing w:before` plus the FIRST line's full advance. The
//! T28h L4 predicate compared the bare first-line ASCENT and
//! ignored `before`: on the real DDS1 c2 (before 68, 9-pt line) the
//! flip fired at 169 tw instead of 275, the tail collapsed and the
//! header exit lost its 275-tw reserve (the measured -272).
//!
//! Fixture arithmetic (the tfloating probe-face numbers): ascent
//! 176 / descent 44, text top 720, b0 = 1173, bt = 10, host content
//! top 1183. The float at tblpY Y: filetto top 1183 + Y, F1 = 1183 +
//! Y + 186, F2 = F1 + 230, footprint end 1183 + Y + 470. The cell
//! paragraphs inherit the Grigliatabella line 240 auto (the table
//! style's pPr wins over docDefaults, T17b), so the tail's first
//! line advances 220 and the flip sits at `before + 220` above the
//! content top (288 with before 68), not at the ascent (176).
//!
//! RED stage: runtime - the L4 ascent predicate stops pushing at
//! tblpY 176, so every float anchored between the ascent and the
//! natural block bottom collapses its tail (row 1 at footprint +
//! 186 instead of footprint + before + 406).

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

/// An empty paragraph declaring the given `w:spacing w:before`.
fn before_tail(before: i32) -> String {
    format!(
        r#"<w:p><w:pPr><w:spacing w:before="{}"/></w:pPr></w:p>"#,
        before
    )
}

/// The nested floating table anchored at the given tblpY: one
/// column, two rows, the filling width (lane -88), fromText 180.
fn floating_nested_at(width: i32, tblp_y: i32) -> String {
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
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="{}""#,
            r#" w:leftFromText="180" w:rightFromText="180"/>"#,
            r#"<w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid>{}{}</w:tbl>"#,
        ),
        tblp_y,
        width,
        width,
        row("F1"),
        row("F2")
    )
}

/// The two-column outer table: row 0 hosts the float anchored at
/// `tblp_y` plus the given trailing paragraph in cell 0 and CTRL in
/// cell 1; row 1 carries one text paragraph per cell (the row-height
/// observer).
fn outer_at(tblp_y: i32, trailing: &str) -> String {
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
        floating_nested_at(3800, tblp_y),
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
fn a_tail_pushes_while_the_float_top_is_above_its_natural_block() {
    // Q1: tblpY 200 sits between the ascent (176, the old L4 flip)
    // and the natural block bottom (68 + 276 = 344) - the float
    // still overlaps the tail's natural block, so the tail PUSHES:
    // pilcrow at footprint 1853 + before 68 + ascent 176 = 2097,
    // row 1 at 2097 + 44 + 10 + 176 = 2327.
    let dir = TempDir::new("flip-push-200");
    let composed = fixture(&dir, &outer_at(200, &before_tail(68)));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1569, 1799, 2097, 2327, 2327],
        "the tail pushes below the footprint: {:?}",
        baselines(&composed)
    );
}

#[test]
fn the_line_advance_alone_carries_the_flip() {
    // Q1 without `before`: the flip sits at the bare line advance
    // (276) - a float at tblpY 200 still overlaps the tail's first
    // line, so the tail pushes: pilcrow at 1853 + 0 + 176 = 2029,
    // row 1 at 2029 + 44 + 10 + 176 = 2259.
    let dir = TempDir::new("flip-push-200-nobefore");
    let composed = fixture(&dir, &outer_at(200, &before_tail(0)));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1569, 1799, 2029, 2259, 2259],
        "the bare line advance carries the flip: {:?}",
        baselines(&composed)
    );
}

#[test]
fn the_flip_includes_the_trailing_before() {
    // Q1: `before` widens the natural block - the cell paragraphs
    // inherit the Grigliatabella line 240 auto, so the bare line
    // advance is 220 and before 68 lifts the flip to 288: a float
    // at tblpY 250 pushes WITH the before (250 < 288) - pilcrow at
    // footprint 1903 + 68 + 176 = 2147, row 1 at 2147 + 44 + 10 +
    // 176 = 2377. (Fixture erratum: the RED draft used tblpY 300
    // with the docDefaults line 276 - the table style's pPr wins
    // over docDefaults for cell paragraphs, T17b - and expected a
    // push the law does not make: the flip is 288, not 344.)
    let dir = TempDir::new("flip-push-250");
    let composed = fixture(&dir, &outer_at(250, &before_tail(68)));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1619, 1849, 2147, 2377, 2377],
        "the before joins the flip: {:?}",
        baselines(&composed)
    );
}

#[test]
fn a_tail_stops_pushing_once_the_float_passes_its_natural_block() {
    // Q1 pin: tblpY 360 is past the natural block bottom (344) -
    // the float starts below the tail's block, nothing overlaps:
    // the tail re-anchors at the content top (1359) and the exit
    // reserves the footprint alone (row 1 at 2013 + 10 + 176 =
    // 2199). (Fixture arithmetic erratum: F1 = 1183 + 360 + 186 =
    // 1729, F2 = 1959 - the RED draft slipped both by 10.)
    let dir = TempDir::new("flip-nopush-360");
    let composed = fixture(&dir, &outer_at(360, &before_tail(68)));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1359, 1729, 1959, 2199, 2199],
        "past the natural block the tail does not push: {:?}",
        baselines(&composed)
    );
}

#[test]
fn without_before_the_flip_stops_at_the_line_advance() {
    // Q1 pin: at tblpY 300 with before 0 the flip is the bare line
    // advance (220, the Grigliatabella line 240 auto on the probe
    // face) - the float passes it, the tail re-anchors at the
    // content top and row 1 anchors at the footprint: 1953 + 10 +
    // 176 = 2139.
    let dir = TempDir::new("flip-nopush-300");
    let composed = fixture(&dir, &outer_at(300, &before_tail(0)));
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1359, 1669, 1899, 2139, 2139],
        "without before the flip is the line advance: {:?}",
        baselines(&composed)
    );
}

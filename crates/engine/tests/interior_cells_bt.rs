// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-ENTRY-BT-BIS, `TMP\g3\wt-entrybtbis\`): the end-to-end
//! twin of the layout suite `entry_bt_bis.rs` - the interior row
//! boundary consumes the CELLS' effective shared-edge conflict, not
//! the style-insideH aggregate. The feed (`cells_top_tw`, the
//! seed-less per-column max of the composed rows' conflicts) and
//! the walk are exercised together on the synthetic matrix the LO
//! sonda measured (`synprobe-out.txt`, auto geometry):
//!
//! | interior cells (above bottom / below top) | LO's consumption |
//! |---|---|
//! | absent / absent | 10 (the inherited insideH sz4) |
//! | sz2 / sz2 | 5 (the conflict) |
//! | sz8 / sz8 | 20 (a declared side wins verbatim) |
//!
//! The pitch between two consecutive single-line rows is
//! `stack (220) + consumption`, font-exact and position-free: the
//! probe face A=176/D=44, cellMar top/bottom 0, no trHeight. Row 0
//! carries the same declared bottom as the interior rows' tops (the
//! shared edge) and an ABSENT top (its entry inherits the table
//! side in every variant, so the pitches isolate the interior
//! consumption).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar>"#,
            r#"<w:tblBorders>"#,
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

/// One cell paragraph: probe face, single line.
fn cell_p(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

fn side(name: &str, sz: i32) -> String {
    format!(r#"<w:{name} w:val="single" w:sz="{sz}" w:space="0" w:color="auto"/>"#)
}

/// The `w:tcBorders` of one row's cell: an optional declared top
/// and bottom (the shared-edge pair of the matrix).
fn borders(top: Option<i32>, bottom: Option<i32>) -> String {
    let mut inner = String::new();
    if let Some(sz) = top {
        inner.push_str(&side("top", sz));
    }
    if let Some(sz) = bottom {
        inner.push_str(&side("bottom", sz));
    }
    if inner.is_empty() {
        String::new()
    } else {
        format!(r#"<w:tcBorders>{inner}</w:tcBorders>"#)
    }
}

fn row(top: Option<i32>, bottom: Option<i32>, text: &str, atleast: Option<i32>) -> String {
    let trpr = match atleast {
        Some(h) => format!(r#"<w:trPr><w:trHeight w:val="{h}"/></w:trPr>"#),
        None => String::new(),
    };
    format!(
        concat!(
            r#"<w:tr>{}<w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/>"#,
            r#"{}</w:tcPr>{}</w:tc></w:tr>"#,
        ),
        trpr,
        borders(top, bottom),
        cell_p(text)
    )
}

fn table(rows: &[String]) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>{}</w:tbl>"#,
            r#"<w:p><w:r><w:t>FINE</w:t></w:r></w:p>"#,
        ),
        rows.concat()
    )
}

fn compose_body(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The first two line pitches of the page (the table's three rows
/// are the three lowest lines; the trailing body paragraph sits
/// below the table and never enters the asserted deltas).
/// `atleast`: an optional declared `w:trHeight` (atLeast) on every
/// row - the box-own seat's geometry (the pitch there is
/// `own + H + delta-bt`, the synprobe atLeast matrix).
fn interior_pitches(dir: &TempDir, sz: Option<i32>, atleast: Option<i32>) -> Vec<i32> {
    let composed = compose_body(
        dir,
        &table(&[
            row(None, sz, "uno", atleast),
            row(sz, sz, "due", atleast),
            row(sz, sz, "tre", atleast),
        ]),
    );
    let page = &composed.document.pages[0];
    let mut baselines: Vec<i32> = page
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    baselines.sort_unstable();
    baselines.dedup();
    baselines.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn the_interior_pitch_consumes_the_cells_conflict() {
    // The law: the style carries insideH sz4 (10 tw) - with every
    // interior cell declaring sz2 tops and bottoms (the L4-169
    // shape) the shared-edge conflict is 5 and the row pitch is
    // stack 220 + 5 = 225, not the aggregate's 230.
    let dir = TempDir::new("entrybtbis-thin");
    let pitches = interior_pitches(&dir, Some(2), None);
    assert_eq!(
        &pitches[..2],
        &[225, 225],
        "the interior rows consume the cells' conflict (sz2 = 5 tw), not the insideH seed"
    );
}

#[test]
fn absent_cells_pin_the_inherited_side() {
    // The corpus shape: no `w:tcBorders` - the conflict inherits
    // the boundary side and equals the aggregate (pitch 230, the
    // historical reading the certified corpus freezes).
    let dir = TempDir::new("entrybtbis-absent");
    let pitches = interior_pitches(&dir, None, None);
    assert_eq!(
        &pitches[..2],
        &[230, 230],
        "absent cells inherit the insideH side (the aggregate reading)"
    );
}

#[test]
fn a_thicker_declared_conflict_wins_verbatim() {
    // The sz8 point: a declared side thicker than the table side
    // wins verbatim - the conflict IS the consumption in both
    // readings (pitch 240, the synprobe thick parity).
    let dir = TempDir::new("entrybtbis-thick");
    let pitches = interior_pitches(&dir, Some(8), None);
    assert_eq!(
        &pitches[..2],
        &[240, 240],
        "a thicker declared side wins verbatim (sz8 = 20 tw)"
    );
}

#[test]
fn the_atleast_pitch_reads_the_cells_own_term() {
    // The law's second seat: under a declared atLeast height the
    // row pitch is `own + H + delta-bt` (the box carries the OWN
    // top filetto) - the own term reads the CELLS' own effective
    // top max, seed-less. thin (sz2 cells under the insideH sz4):
    // own 5 + 567 -> 572 (the seeded aggregate would read 577, the
    // L4-169 residual +5 tw on every row below the first).
    let dir = TempDir::new("entrybtbis-thin-atl");
    let pitches = interior_pitches(&dir, Some(2), Some(567));
    assert_eq!(
        &pitches[..2],
        &[572, 572],
        "the atLeast box's own term reads the cells' own top max, not the side seed"
    );
}

#[test]
fn the_atleast_pitch_absent_cells_pin_the_inherited_side() {
    // The corpus pin under the declared box: absent cells inherit
    // the side - the seed-less own EQUALS the seeded aggregate
    // (pitch 577, the historical reading).
    let dir = TempDir::new("entrybtbis-absent-atl");
    let pitches = interior_pitches(&dir, None, Some(567));
    assert_eq!(
        &pitches[..2],
        &[577, 577],
        "absent cells keep the inherited own (the aggregate reading under atLeast)"
    );
}

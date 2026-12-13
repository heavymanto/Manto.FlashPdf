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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TBLW-SCALE (G3 lotto 33, bucket WRAP-CELLA - verbale
//! `TMP\g3\wt-wrapcella\verbale.md` par. 2.3, ratifica differita):
//! a declared `w:tblW` in DXA BELOW the grid sum scales every
//! column proportionally - the same W3 machine of the percentage
//! law (T28n): rounded cumulative boundaries, the last column
//! absorbing the remainder. Measured black-box on the golden
//! master headless (probes `scale_multicol.py`/`scale-out.txt`,
//! the 11-column L4-148 replica, and `tblw_scale_probe.py`):
//!
//! - the scaled boundary_1 of the 11-column replica (grid sum
//!   12227, tblW 12096) is 510 = round(516 x 12096 / 12227), the
//!   marker columns M1..M10 at the rounded cumulative boundaries
//!   (within the +/-3 tw LibreOffice quantization the verbale
//!   pins, `scale-out.txt`: cum_round matches every x0_LO);
//! - `tblW = 0` dxa is AUTO (the probe `zero-0`: the columns sit
//!   at the declared grid exactly like the control - errata of
//!   the verbale census, whose 6-doc list counted the tblW=0
//!   tables of L4-105/L4-108);
//! - `tblW >= gridsum` never scales in excess (probe F6/F7 of
//!   the verbale, `vernier4-out.txt`);
//! - a NESTED table scales too (probe `nested-1500` of
//!   `tblw_scale_probe.py`: the nested boundary_1 lands at
//!   round(1500 x 1500 / 3000) = 750, text at origin + 750 +
//!   110 - the measured law has NO host gate, unlike the
//!   percentage);
//! - the wrap room of a cell follows the scaled column, so a
//!   word the declared grid kept whole splits under the scaled
//!   room (the L2-046/L4-148 driver: 6/6 and 58 cut/whole
//!   decisions predicted by the law, verbale par. 2.3).
//!
//! Exposure (census `TMP\g3\wt-wrapcella-impl\census-v2-out.txt`,
//! nesting-aware, own grid): 4 docs G3 / 8 tables (L2-046,
//! L4-148, L4-149, L4-156 x5), 0/128 certificato+laundered, 0
//! DOCK-ADV (the acts' outer tables declare tblW == own gridsum).
//!
//! RED stage: runtime - `compose_table` scales the grid only for
//! `TableWidth::Percent` (T28n W1-W3); `TableWidth::Fixed` falls
//! into `_ => table.grid.clone()` and the declared width is
//! ignored, so every expectation below observes the UNSCALED
//! grid instead.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the tfloating fixture, verbatim (pct_width
/// precedent): Grigliatabella borders sz4 (bt 10), cellMar 108.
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

/// A top-level table: the given dxa `tblW`, the given grid, one
/// word per cell (one paragraph each).
fn table(tblw: i32, grid: &[i32], words: &[&str]) -> String {
    let cols = grid
        .iter()
        .map(|g| format!(r#"<w:gridCol w:w="{g}"/>"#))
        .collect::<String>();
    let cells = grid
        .iter()
        .zip(words)
        .map(|(g, w)| {
            format!(
                concat!(
                    r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>"#,
                    r#"{}</w:tc>"#,
                ),
                g,
                para(w)
            )
        })
        .collect::<String>();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid>{}</w:tblGrid><w:tr>{}</w:tr></w:tbl>"#,
        ),
        tblw, cols, cells
    )
}

fn fixture(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: Vec::new(),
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

/// The sorted x origins of the first-page text lines.
fn line_xs(composed: &Composed) -> Vec<i32> {
    let mut v: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.runs[0].x_tw.get())
        .collect();
    v.sort();
    v
}

fn first_horizontal(composed: &Composed) -> (i32, i32) {
    composed.document.pages[0]
        .tables
        .iter()
        .flat_map(|table| &table.horizontals)
        .map(|stroke| (stroke.x0_tw.get(), stroke.x1_tw.get()))
        .min_by_key(|(x0, _)| *x0)
        .expect("the table draws its filetti")
}

#[test]
fn a_dxa_tblw_below_the_grid_scales_the_columns() {
    // Grid [4000, 6000], tblW 5000: boundary_1 = round(4000 x
    // 5000 / 10000) = 2000. The border edge sits at 612 (tblInd 0
    // - first margin 108): AAAA at 612 + 108 + 2 = 722, BBBB at
    // 612 + 2000 + 110 = 2722, the filetto spans 607..5617
    // (612 + 5000 + 5). (Fixture correction: the first draft
    // expected 6117 - an arithmetic slip, 612 + 5000 is 5612.)
    let dir = TempDir::new("tblw-lt");
    let body = table(5000, &[4000, 6000], &["AAAA", "BBBB"]);
    let composed = fixture(&dir, &body);
    assert_eq!(line_xs(&composed), vec![722, 2722], "the scaled columns");
    assert_eq!(first_horizontal(&composed), (607, 5617), "the scaled width");
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a dxa tblW converts: {:?}",
        composed.decision
    );
}

#[test]
fn the_scaled_room_cuts_the_word_the_grid_kept_whole() {
    // The L2-046/L4-148 driver in miniature: cell 0 holds a
    // 17-character word (17 x 110 = 1870 tw of advance at the
    // probe face, 500 units at 11 pt). The DECLARED grid keeps it
    // whole (room 4000 - 216 = 3784); the SCALED column does not
    // (room 2000 - 216 = 1784 < 1870) - the emergency cut splits
    // the word after 16 characters (1760 <= 1784), so cell 0
    // renders TWO lines and the page carries three.
    let dir = TempDir::new("tblw-cut");
    let word = "a".repeat(17);
    let body = table(5000, &[4000, 6000], &[&word, "BBBB"]);
    let composed = fixture(&dir, &body);
    let xs = line_xs(&composed);
    assert_eq!(xs.len(), 3, "the scaled room cuts the word: {xs:?}");
    assert_eq!(xs, vec![722, 722, 2722], "two cell-0 lines and BBBB");
}

#[test]
fn the_eleven_column_replica_pins_the_quantization() {
    // The L4-148 Encamped replica (verbale `scale-out.txt`): grid
    // [516, 1072, 1560, 1660, 650, 716, 1260, 1350, 716, 1431,
    // 1296] sum 12227, tblW 12096. The rounded cumulative
    // boundaries are [510, 1571, 3114, 4756, 5400, 6108, 7354,
    // 8690, 9398, 10814, 12096] (the cum_round column of the
    // probe, within the +/-3 tw LibreOffice quantization), so the
    // text of column k sits at 612 + (the boundary BEFORE it) +
    // 110 and the filetto ends at 612 + 12096 + 5. (Fixture
    // corrections, both mine: the first draft listed the boundary
    // AFTER each column - every expected x one column too far
    // right - and used the digit label "227" for column 0, which
    // the probe face does not map (the orchestration rule: letter
    // labels only); "AA" advances 220 <= the scaled room 294 and
    // stays whole.)
    let dir = TempDir::new("tblw-11col");
    let grid = [516, 1072, 1560, 1660, 650, 716, 1260, 1350, 716, 1431, 1296];
    let words = [
        "AA", "M1", "M2", "M3", "M4", "M5", "M6", "M7", "M8", "M9", "M10",
    ];
    let body = table(12096, &grid, &words);
    let composed = fixture(&dir, &body);
    assert_eq!(
        line_xs(&composed),
        vec![
            722, 1232, 2293, 3836, 5478, 6122, 6830, 8076, 9412, 10120, 11536
        ],
        "the scaled 11-column boundaries"
    );
    assert_eq!(first_horizontal(&composed), (607, 12713), "the tblW width");
}

#[test]
fn a_zero_dxa_tblw_is_auto() {
    // The probe `zero-0`: a `w:w="0"` dxa declaration is AUTO -
    // the columns sit at the declared grid exactly like the
    // control (boundary_1 = 4000, BBBB at 4722). Errata of the
    // verbale census: the tblW=0 tables of L4-105/L4-108 are NOT
    // exposed to the law.
    let dir = TempDir::new("tblw-zero");
    let body = table(0, &[4000, 6000], &["AAAA", "BBBB"]);
    let composed = fixture(&dir, &body);
    assert_eq!(line_xs(&composed), vec![722, 4722], "the grid columns");
}

#[test]
fn a_dxa_tblw_at_or_above_the_grid_keeps_the_columns() {
    // Probes F6/F7 of the verbale: tblW >= gridsum never scales
    // in excess - the columns stay at the declared grid. (The
    // drawn width of the over-declaration is unmeasured: the
    // assertion reads the columns only.)
    let dir = TempDir::new("tblw-ge");
    let body = table(12000, &[4000, 6000], &["AAAA", "BBBB"]);
    let composed = fixture(&dir, &body);
    assert_eq!(line_xs(&composed), vec![722, 4722], "the grid columns");
}

#[test]
fn a_nested_dxa_tblw_below_the_grid_scales_too() {
    // The probe `nested-1500`: the law has NO host gate - a
    // nested table declaring tblW below its own grid sum scales
    // inside the host cell exactly like a top-level one. Nested
    // grid [4000, 6000] with tblW 5000 in an 8000 host cell:
    // boundary_1 = 2000, so the two nested cell texts sit 2000 tw
    // apart (the anchor cancels in the difference).
    let dir = TempDir::new("tblw-nested");
    let nested = table(5000, &[4000, 6000], &["AAAA", "BBBB"]);
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="8000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        nested
    );
    let composed = fixture(&dir, &body);
    let xs = line_xs(&composed);
    assert_eq!(xs.len(), 2, "the nested table renders its two cells");
    assert_eq!(xs[1] - xs[0], 2000, "the scaled nested boundary");
}

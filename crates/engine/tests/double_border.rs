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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the L-DUPBORDER law through the engine pipeline (G3
//! diag-c2 law 6, ratifica differita). The verbale read the L2-057
//! missing ink as "two adjacent borders at different coordinates";
//! the falsification probes (`TMP\g3\dupborder\`, LO dedicated
//! profile) corrected the reading: the two LO lines are the TWO
//! PENS of ONE `w:val="double"` border - `vsingle` (double ->
//! single) drops the pair, `onlybot` (a single declared double)
//! keeps it identical, `dbl12` scales it (two sz/8 pens, centers
//! 2x sz/8 apart, total 3x sz/8). The anchor probe (rows pinned by
//! `hRule=exact`) places the pens: the FIRST pen coincides with
//! the single's `[b, b+w]` band, the second sits at `[b+2w, b+3w]`
//! - same boundary top, 3x the single's total ink.
//!
//! Scope: the law touches the STROKE EMISSION of `render_table` and,
//! since L-DOUBLE, the ROW PITCH of the interior advance: the
//! `side_pitch_tw` metric (3*sz/8 for a double) feeds the row
//! boundaries, while `side_border_tw` (the pen width, boxes,
//! anchors) keeps reading `sz/8`. The relation with T28k: the
//! shared-edge conflict still resolves to ONE winner at the
//! coincident coordinate (a double-vs-double boundary draws two
//! pens, not four); the only conflict amendment is a TIE-BREAK - at equal
//! thickness the `double` style wins (the measured L2-057 16/17
//! boundary: chain insideH single sz=4 above, double sz=4 below)
//! - the thickness is identical, so the pen width does not move.
//!
//! Fixture numbers: the T17e/T28k probe face (text left 720,
//! L = 612, R = 4612, X1 = 2612, b0 = 1173, chain bt = 10,
//! hb = 5, cell baseline 1359, one-line stack 220, e0 = 1403,
//! second row baseline 1589, closing 1633).
//!
//! RED stage: runtime - the double style reaches the resolved
//! cell borders today, but `render_table` emits one pen per
//! boundary regardless of the style.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the T17e fixture, verbatim (T28k).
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

/// One probe run at 11 pt.
fn run(text: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r>"#,
        ),
        text
    )
}

fn para(text: &str) -> String {
    format!("<w:p>{}</w:p>", run(text))
}

/// One cell with raw `w:tcPr` properties.
fn cell_pr(paragraphs: &str, tcpr: &str) -> String {
    format!(
        concat!(r#"<w:tc><w:tcPr><w:tcW w:w="2000" w:type="dxa"/>{}</w:tcPr>{}</w:tc>"#,),
        tcpr, paragraphs
    )
}

fn cell(paragraphs: &str) -> String {
    cell_pr(paragraphs, "")
}

fn row(cells: &str) -> String {
    format!("<w:tr>{cells}</w:tr>")
}

fn table(grid: &[i32], rows: &str) -> String {
    let cols: String = grid
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid>{}</w:tblGrid>{}</w:tbl>"#,
        ),
        cols, rows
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

fn horizontals(composed: &Composed) -> Vec<(i32, i32, i32, i32)> {
    composed.document.pages[0]
        .tables
        .iter()
        .flat_map(|table| &table.horizontals)
        .map(|stroke| {
            (
                stroke.x0_tw.get(),
                stroke.x1_tw.get(),
                stroke.top_tw.get(),
                stroke.thickness_tw.get(),
            )
        })
        .collect()
}

fn baselines(composed: &Composed) -> Vec<i32> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

const DOUBLE_BOTTOM: &str =
    r#"<w:tcBorders><w:bottom w:val="double" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders>"#;
const DOUBLE_TOP: &str =
    r#"<w:tcBorders><w:top w:val="double" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders>"#;

#[test]
fn a_double_boundary_draws_both_pens() {
    // The law (L-DOUBLE, golden master): a resolved `double`
    // boundary renders TWO pens of sz/8 - the first on the
    // single's own band [b, b+w], the second at [b+2w, b+3w]. The
    // row pitch reads the separate `side_pitch_tw` (3*sz/8 for a
    // double), so the interior row 2 moves by the golden amount:
    // single4 1589 (LO 745,24), double4 1609 (LO 744,24, +20 tw),
    // double8 1639 (LO 742,74, +50 tw) - the golden deltas, exact.
    // The closing filet follows the same pitch (1633 -> 1653 at
    // double4). The `hRule` of the fixture is unset: the rows
    // are auto, the pitch is the border law alone.
    let dir = TempDir::new("dbl-bottom");
    let body = table(
        &[2000, 2000],
        &(row(&(cell_pr(&para("alpha"), DOUBLE_BOTTOM) + &cell_pr(&para("beta"), DOUBLE_BOTTOM)))
            + &row(&(cell(&para("gamma")) + &cell(&para("delta"))))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        horizontals(&composed),
        vec![
            (607, 4617, 1173, 10),
            (617, 4607, 1403, 10),
            (617, 4607, 1423, 10),
            (607, 4617, 1653, 10)
        ]
    );
    assert_eq!(
        baselines(&composed),
        vec![896, 1359, 1359, 1609, 1609],
        "the row 2 baseline moves by the golden double4 delta (+20 tw)"
    );

    // The T28k relation: at the coincident coordinate the conflict
    // still resolves to ONE winner - both sides declaring the same
    // double draws the same two pens, never four.
    let both_dir = TempDir::new("dbl-both");
    let both_body = table(
        &[2000, 2000],
        &(row(&(cell_pr(&para("alpha"), DOUBLE_BOTTOM) + &cell_pr(&para("beta"), DOUBLE_BOTTOM)))
            + &row(&(cell_pr(&para("gamma"), DOUBLE_TOP) + &cell_pr(&para("delta"), DOUBLE_TOP)))),
    );
    let both = fixture(&both_dir, &both_body);
    assert_eq!(horizontals(&both), horizontals(&composed));

    // The exterior sites read the same law: a one-row table whose
    // cell declares the top AND bottom double draws two pens at
    // the top exterior (1173/1193) and two at the closing
    // (1423/1443), both spanning the exterior width [607, 4617].
    let ext_dir = TempDir::new("dbl-exterior");
    let ext_body = table(
        &[2000, 2000],
        &row(&(cell_pr(
            &para("alpha"),
            r#"<w:tcBorders><w:top w:val="double" w:sz="4" w:space="0" w:color="auto"/><w:bottom w:val="double" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders>"#,
        ) + &cell_pr(
            &para("beta"),
            r#"<w:tcBorders><w:top w:val="double" w:sz="4" w:space="0" w:color="auto"/><w:bottom w:val="double" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders>"#,
        ))),
    );
    let ext = fixture(&ext_dir, &ext_body);
    assert_eq!(
        horizontals(&ext),
        vec![
            (607, 4617, 1173, 10),
            (607, 4617, 1193, 10),
            (607, 4617, 1423, 10),
            (607, 4617, 1443, 10)
        ]
    );
    // L-DOUBLE at the ENTRY (R-18 family, probes F-*: a double sz=4
    // top opens the table 30 tw above the first line, not 10): the
    // first row and the closing move by the same +20 tw. The closing
    // was pinned at 1403/1423 before the entry was measured.
    assert_eq!(baselines(&ext), vec![896, 1379, 1379]);
}

#[test]
fn coincident_borders_keep_the_stronger_dedup() {
    // The pin: at coincident coordinates the current behavior
    // stays. Plain chain singles draw ONE pen per boundary (three
    // strokes for the 2x2 table) - the dedup is untouched.
    let plain_dir = TempDir::new("pin-plain");
    let plain = fixture(
        &plain_dir,
        &table(
            &[2000, 2000],
            &(row(&(cell(&para("alpha")) + &cell(&para("beta"))))
                + &row(&(cell(&para("gamma")) + &cell(&para("delta"))))),
        ),
    );
    assert_eq!(
        horizontals(&plain),
        vec![
            (607, 4617, 1173, 10),
            (617, 4607, 1403, 10),
            (607, 4617, 1633, 10)
        ]
    );

    // A THICKER single still wins over a double (T28k law L2: the
    // thicker visible resolution wins; the double preference is a
    // tie-break only, it never overrides the thickness - the row
    // metrics keep the winner's 20). One pen of 20 at 1403, the
    // below row anchored one max-bt lower (baseline 1599,
    // closing 1643), exactly like the single-vs-single conflict.
    let thick_dir = TempDir::new("pin-thicker");
    let thick = fixture(
        &thick_dir,
        &table(
            &[2000, 2000],
            &(row(&(cell_pr(
                &para("alpha"),
                r#"<w:tcBorders><w:bottom w:val="single" w:sz="8" w:space="0" w:color="auto"/></w:tcBorders>"#,
            ) + &cell_pr(
                &para("beta"),
                r#"<w:tcBorders><w:bottom w:val="single" w:sz="8" w:space="0" w:color="auto"/></w:tcBorders>"#,
            ))) + &row(
                &(cell_pr(&para("gamma"), DOUBLE_TOP) + &cell_pr(&para("delta"), DOUBLE_TOP))
            )),
        ),
    );
    assert_eq!(
        horizontals(&thick),
        vec![
            (607, 4617, 1173, 10),
            (617, 4607, 1403, 20),
            (607, 4617, 1643, 10)
        ]
    );
    assert_eq!(baselines(&thick), vec![896, 1359, 1359, 1599, 1599]);
}

#[test]
fn an_odd_border_size_truncates_to_whole_twips() {
    // L-PENTRUNC (19 probes G-*, sz 1 to 24): one pen is 2.5 tw per
    // eighth, TRUNCATED - sz=5 takes 12 tw, not 13 - and a double is
    // three truncated pens (36). The error added up row by row.
    let dir = TempDir::new("pen-trunc");
    let pitch = |style: &str, size: u32| {
        let side = |name: &str| {
            format!(r#"<w:{name} w:val="{style}" w:sz="{size}" w:space="0" w:color="auto"/>"#)
        };
        let borders = format!(
            "<w:tcBorders>{}{}</w:tcBorders>",
            side("top"),
            side("bottom")
        );
        let line = |text: &str| row(&cell_pr(&para(text), &borders));
        let composed = fixture(&dir, &table(&[4000], &(line("alpha") + &line("gamma"))));
        let baselines = baselines(&composed);
        baselines[2] - baselines[1] - 220
    };
    assert_eq!(pitch("single", 4), 10);
    assert_eq!(pitch("single", 5), 12);
    assert_eq!(pitch("single", 7), 17);
    assert_eq!(pitch("single", 8), 20);
    assert_eq!(pitch("double", 5), 36);
    assert_eq!(pitch("double", 8), 60);
}

/// Three rows, the first two merged in the first column; the merged
/// cells carry the given properties.
fn merged_baselines(tag: &str, first: &str, last: &str) -> Vec<i32> {
    let merged = |state: &str, tcpr: &str| cell_pr(&para("m"), &format!("{state}{tcpr}"));
    let dir = TempDir::new(tag);
    let composed = fixture(
        &dir,
        &table(
            &[2000, 2000],
            &(row(&(merged(r#"<w:vMerge w:val="restart"/>"#, first) + &cell(&para("alpha"))))
                + &row(&(merged("<w:vMerge/>", last) + &cell(&para("beta"))))
                + &row(&(cell(&para("gamma")) + &cell(&para("delta"))))),
        ),
    );
    let mut baselines = baselines(&composed);
    baselines.dedup();
    baselines
}

#[test]
fn a_merged_cell_shows_the_bottom_of_its_last_row_under_its_first() {
    // L-VMERGE-BOTTOM (R-19 par. 9, probes 120 and 121): the cell that
    // opens a vertical merge faces the row below with the bottom border
    // of the LAST merged cell. A double there costs its 20 tw twice: at
    // the end of the merge and under its first row.
    assert_eq!(
        merged_baselines("merge-last", "", DOUBLE_BOTTOM),
        vec![896, 1359, 1609, 1859]
    );
    // The bottom declared by the first cell never shows.
    assert_eq!(
        merged_baselines("merge-first", DOUBLE_BOTTOM, ""),
        vec![896, 1359, 1589, 1819]
    );
}

/// The strokes of the only table: x, top, bottom, thickness.
fn verticals(composed: &Composed) -> Vec<(i32, i32, i32, i32)> {
    let strokes = &composed.document.pages[0].tables[0].verticals;
    let of = |v: &pdf_out::RenderTableVertical| {
        let (top, bottom) = (v.y0_tw.get(), v.y1_tw.get());
        (v.x_tw.get(), top, bottom, v.thickness_tw.get())
    };
    strokes.iter().map(of).collect()
}

#[test]
fn a_double_vertical_border_draws_two_pens() {
    // L-DOUBLEV (R-19, sonda609.py): the pens stand a whole pen away from
    // the edge; at a double corner the outer meets the outer.
    let side =
        |name: &str| format!(r#"<w:{name} w:val="double" w:sz="8" w:space="0" w:color="auto"/>"#);
    let frame = ["top", "left", "bottom", "right"].map(side).concat();
    let borders = format!("<w:tcBorders>{frame}</w:tcBorders>");
    let dir = TempDir::new("double-vertical");
    let composed = fixture(
        &dir,
        &table(&[4000], &row(&cell_pr(&para("alpha"), &borders))),
    );
    let across = horizontals(&composed);
    assert_eq!(across.len(), 4, "{across:?}");
    let (top, bottom) = (across[0].2, across[3].2 + 20);
    let (left, right) = (across[0].0 + 30, across[0].1 - 30);
    // The outer pens of the frame, then the inner ones.
    assert_eq!(across[0].0, across[3].0);
    assert_eq!((across[1].0, across[1].1), (left + 10, right - 10));
    assert_eq!((across[2].0, across[2].1), (left + 10, right - 10));
    assert_eq!(
        verticals(&composed),
        vec![
            (left - 20, top, bottom, 20),
            (left + 20, top + 40, bottom - 40, 20),
            (right - 20, top + 40, bottom - 40, 20),
            (right + 20, top, bottom, 20),
        ]
    );
}

#[test]
fn a_wide_cell_meets_the_bottoms_of_all_the_cells_above() {
    // L-WIDEBELOW (R-19, sonda609.py): the row makes room for the thickest
    // bottom above it, and every column draws its own.
    let thick = concat!(
        r#"<w:tcBorders><w:bottom w:val="single" w:sz="24" w:space="0" w:color="auto"/>"#,
        r#"</w:tcBorders>"#
    );
    let wide = row(&cell_pr(&para("wide"), r#"<w:gridSpan w:val="3"/>"#));
    let below = |thick_at: Option<usize>| {
        let above: String = (0..3)
            .map(|at| cell_pr(&para("a"), if Some(at) == thick_at { thick } else { "" }))
            .collect();
        let dir = TempDir::new("wide-below");
        let rows = row(&above) + &wide;
        let composed = fixture(&dir, &table(&[2000, 2000, 2000], &rows));
        let line = *baselines(&composed).last().expect("the wide line");
        let pens: Vec<(i32, i32, i32, i32)> = horizontals(&composed)
            .into_iter()
            .filter(|stroke| stroke.3 == 60)
            .collect();
        (line, pens)
    };
    let (plain, none) = below(None);
    assert!(none.is_empty());
    for at in 0..3 {
        let (line, pens) = below(Some(at));
        assert_eq!(line, plain + 50, "the thick bottom over column {at}");
        assert_eq!(pens.len(), 1, "{pens:?}");
        let width = pens[0].1 - pens[0].0;
        assert!((1980..=2020).contains(&width), "one column: {width}");
    }
}

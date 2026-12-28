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

//! L-EMPTYROW-H (G3 campaign, law of the verbale
//! `TMP\g3\diag-render\verbale.md` L6, emendamento T28c laws L1/L4):
//! the `bt` term of the atLeast declared box is the row's OWN top
//! filetto - the max of the table side the row faces and its own
//! cells' `w:tcBorders` tops, WITHOUT the shared-edge conflict with
//! the row above's bottoms. A `nil` own top contributes ZERO: the
//! box is `own + m_top + max(stack, H) + m_bot`, not
//! `boundary_bt + ...`.
//!
//! Sonda (black-box, LO 26.2.6.3, `TMP\g3\engine-laws\sonda-emptyrow*`):
//! the real L3-066 rows (tcBorders `top nil` + bottom single sz4,
//! trHeight 300 atLeast, cellMar 0/0) render at a 300-tw pitch in
//! the golden master while our engine gives 310 (the boundary
//! aggregate). The bisect on the real document (`m4` in
//! `sonda-emptyrow-bisect.txt`) isolates the `nil` top as the only
//! mutation that moves the pitch to 310; `hideMark`, the nbsp runs,
//! `tblLayout fixed` and the compatibility mode are all inert. The
//! synthetic matrix (`sonda-emptyrow2-report.txt`): nil top + H 300
//! -> 300, nil top + H 2000 -> 2000, nil top + margins 57 + H 600 ->
//! 714 = 0 + 57 + 600 + 57, single top + H 300 -> 310 (the T28c
//! pin, reconciled: on the symmetric fixtures and on the DOCK-ADV
//! acts the own top EQUALS the boundary, the two formulas coincide).
//!
//! The content ANCHOR keeps the boundary reading (the f01/f10 word
//! deltas: the words sit at `b + boundary_bt` in both engines, the
//! box pitch alone moves) - pinned here. The natural rows keep the
//! boundary pitch (f04: nil-top natural rows pitch at
//! `boundary + stack`). The centering box reads the own term
//! (arithmetic coherence with the new box; the nil-top vAlign
//! variant is at the measurement noise floor, declared lacuna).
//!
//! Probe face: A = 176 tw, D = 44, single-line stack = 220.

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
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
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

/// The L3-066 shape: every side single sz4 EXCEPT the top, which the
/// caller declares (`nil` or `single`) - the own-vs-boundary split.
fn borders(top: &str) -> String {
    format!(
        concat!(
            r#"<w:tcBorders>"#,
            r#"<w:top w:val="{}" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tcBorders>"#,
        ),
        top
    )
}

/// One row: the top border flavor, an optional declared atLeast
/// height, optional vertical cell margins.
fn row(top: &str, text: &str, height: Option<i32>, mar: Option<i32>) -> String {
    let trpr = match height {
        Some(h) => format!(r#"<w:trPr><w:trHeight w:val="{h}"/></w:trPr>"#),
        None => String::new(),
    };
    let margins = match mar {
        Some(m) => format!(
            concat!(
                r#"<w:tcMar><w:top w:w="{}" w:type="dxa"/>"#,
                r#"<w:bottom w:w="{}" w:type="dxa"/></w:tcMar>"#,
            ),
            m, m
        ),
        None => String::new(),
    };
    format!(
        concat!(
            r#"<w:tr>{}<w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/>"#,
            r#"{}{}</w:tcPr>{}</w:tc></w:tr>"#,
        ),
        trpr,
        borders(top),
        margins,
        cell_p(text)
    )
}

fn table(rows: &[String]) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>"#,
            r#"{}<w:p><w:r><w:t>FINE</w:t></w:r></w:p></w:tbl>"#,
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

/// The sorted, deduplicated horizontal filetto positions of one
/// rendered table - the grid the sonda measured (top-down order is
/// irrelevant: only the deltas are asserted).
fn grid_ys(table: &pdf_out::RenderTable) -> Vec<i32> {
    let mut ys: Vec<i32> = table
        .horizontals
        .iter()
        .map(|stroke| stroke.top_tw.get())
        .collect();
    ys.sort_unstable();
    ys.dedup();
    ys
}

#[test]
fn atleast_floor_reads_the_own_top_filetto() {
    // The law: row 1 declares `top nil` (own top 0) with a single
    // sz4 bottom, so its shared-edge boundary stays 10 (the row 0
    // bottom wins) - the ANCHOR keeps the boundary reading while
    // the atLeast floor drops it. Stack 220 < H 300: the box is
    // 0 + max(220, 300) = 300, the row 2 top follows at +300.
    let dir = TempDir::new("emptyrow-nil-atl300");
    let composed = compose_body(
        &dir,
        &table(&[
            row("single", "uno", None, None),
            row("nil", "due", Some(300), None),
            row("nil", "tre", Some(300), None),
            row("single", "qua", None, None),
        ]),
    );
    let page = &composed.document.pages[0];
    assert_eq!(page.tables.len(), 1);
    // The horizontal filetti are the grid the sonda measured: the
    // pitch of the nil-top atLeast rows is 300 (own 0 + max(220,
    // 300)), the natural rows keep the boundary pitch 230.
    let grid = grid_ys(&page.tables[0]);
    let deltas: Vec<i32> = grid.windows(2).map(|w| w[1] - w[0]).collect();
    assert_eq!(
        deltas,
        vec![230, 300, 300, 230],
        "the nil-top atLeast rows pitch at 300, the natural rows at 230"
    );
    // The anchor pin: the content still sits one BOUNDARY filetto
    // below the row top (the f01/f10 word deltas) - row 1's line
    // anchors at grid[1] + 10 + 176, NOT at the own-top position
    // grid[1] + 176.
    assert!(
        page.lines
            .iter()
            .any(|l| l.baseline_tw.get() == grid[1] + 10 + 176),
        "the nil-top row anchors its line one boundary bt below the top"
    );
    assert!(
        !page
            .lines
            .iter()
            .any(|l| l.baseline_tw.get() == grid[1] + 176),
        "the anchor never reads the own (nil) top"
    );

    // The natural-pitch guard (f04): consecutive nil-top NATURAL
    // rows pitch at boundary + stack = 230, unchanged.
    let dir = TempDir::new("emptyrow-nil-natural");
    let composed = compose_body(
        &dir,
        &table(&[
            row("single", "uno", None, None),
            row("nil", "due", None, None),
            row("nil", "tre", None, None),
        ]),
    );
    let page = &composed.document.pages[0];
    let grid = grid_ys(&page.tables[0]);
    let deltas: Vec<i32> = grid.windows(2).map(|w| w[1] - w[0]).collect();
    assert_eq!(
        deltas,
        vec![230, 230, 230],
        "the natural nil-top rows keep the boundary pitch"
    );
}

#[test]
fn atleast_floor_with_margins_reads_the_own_top() {
    // The margins variant (f03): own 0 + 57 + max(220, 600) + 57 =
    // 714. The single-top control keeps the T28c/T28k reading
    // 10 + 57 + 600 + 57 = 724 (the reconciliation guard: on the
    // symmetric fixtures the two formulas coincide).
    let dir = TempDir::new("emptyrow-nil-atl600-mar57");
    let composed = compose_body(
        &dir,
        &table(&[
            row("single", "uno", None, None),
            row("nil", "due", Some(600), Some(57)),
        ]),
    );
    let page = &composed.document.pages[0];
    let grid = grid_ys(&page.tables[0]);
    let deltas: Vec<i32> = grid.windows(2).map(|w| w[1] - w[0]).collect();
    assert_eq!(deltas, vec![230, 714], "own 0 + 57 + max(220, 600) + 57");

    let dir = TempDir::new("emptyrow-single-atl600-mar57");
    let composed = compose_body(
        &dir,
        &table(&[
            row("single", "uno", None, None),
            row("single", "due", Some(600), Some(57)),
        ]),
    );
    let page = &composed.document.pages[0];
    let grid = grid_ys(&page.tables[0]);
    let deltas: Vec<i32> = grid.windows(2).map(|w| w[1] - w[0]).collect();
    assert_eq!(
        deltas,
        vec![230, 724],
        "the single-top control keeps bt 10 + 57 + 600 + 57"
    );
}

#[test]
fn the_text_above_the_floor_keeps_the_border_it_hangs_from() {
    // `sonda447.py`: the own top belongs to the declared floor alone. Text
    // taller than the floor (220 against 100) starts below the filetto of
    // the row above and the row ends under it.
    let dir = TempDir::new("emptyrow-nil-atl100");
    let rows = |floor: i32| {
        [
            row("single", "uno", None, None),
            row("nil", "due", Some(floor), None),
            row("single", "tre", None, None),
        ]
    };
    let deltas = |floor: i32| -> Vec<i32> {
        let composed = compose_body(&dir, &table(&rows(floor)));
        let grid = grid_ys(&composed.document.pages[0].tables[0]);
        grid.windows(2).map(|w| w[1] - w[0]).collect()
    };
    assert_eq!(deltas(100), vec![230, 230, 230]);
    // Between the two the larger wins.
    assert_eq!(deltas(225), vec![230, 230, 230]);
    assert_eq!(deltas(235), vec![230, 235, 230]);
}

#[test]
fn a_bottom_aligned_text_ends_with_its_row_under_a_border_from_above() {
    // `sonda449.py`: the text aligns in the room below the filetto it
    // really has above, so the bottom ones step like their rows.
    let dir = TempDir::new("emptyrow-valign");
    let low = |top: &str| {
        row(top, "due", Some(600), None)
            .replace("</w:tcPr>", r#"<w:vAlign w:val="bottom"/></w:tcPr>"#)
    };
    let rows = [
        row("single", "uno", None, None),
        low("nil"),
        low("nil"),
        row("single", "tre", None, None),
    ];
    let composed = compose_body(&dir, &table(&rows));
    let page = &composed.document.pages[0];
    let grid = grid_ys(&page.tables[0]);
    let text = |at: usize| {
        let inside = |y: i32| y > grid[at] && y < grid[at + 1];
        let mut lines = page.lines.iter().map(|l| l.baseline_tw.get());
        lines.find(|y| inside(*y)).expect("the row has a line")
    };
    assert_eq!(grid[2] - grid[1], 600);
    assert_eq!(grid[2] - text(1), grid[1] - text(0));
}

#[test]
fn hf_atleast_floor_reads_the_own_top() {
    // The header/footer twin (flatten_hf_table): the same law on
    // the part-table path. The header anchors its table at 360; the
    // row 0 line sits at 360 + 10 + 176 = 546, the row 1 line at
    // 590 + 10 + 176 = 776, and the row 2 line follows the nil-top
    // box: 590 + 600 + 10 + 176 = 1376 (today 1386 - the boundary
    // reading).
    assert_eq!(
        hf_baselines("emptyrow-hf-nil-atl600", 600),
        vec![546, 776, 1376],
        "the third part line follows the own-top box (600, not 610)"
    );
    // Text above the floor: 590 + 10 + 220 + 10 + 176 (`sonda447.py`).
    assert_eq!(
        hf_baselines("emptyrow-hf-nil-atl100", 100),
        vec![546, 776, 1006]
    );
}

/// The baselines of a header table whose second row has this floor.
fn hf_baselines(name: &str, floor: i32) -> Vec<i32> {
    let dir = TempDir::new(name);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let header = format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">"#,
            r#"<w:tbl><w:tblPr><w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/>"#,
            r#"<w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>"#,
            r#"{}{}{}</w:tbl></w:hdr>"#,
        ),
        support::W_NS,
        row("single", "aa", None, None),
        row("nil", "bb", Some(floor), None),
        row("single", "cc", None, None),
    );
    let spec = DocxSpec::a4(&["Corpo"])
        .with_styles(&styles())
        .with_header(&header);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");

    {
        let mut v: Vec<i32> = composed.document.pages[0]
            .lines
            .iter()
            // The header table's cell lines sit at the cell content
            // box (~830); the body paragraph starts at the text
            // left (722, pgMar 720 + the 2-tw emission calibration)
            // - the x filter keeps the part table lines only.
            .filter(|l| l.runs.first().is_some_and(|r| r.x_tw.get() >= 800))
            .map(|l| l.baseline_tw.get())
            .collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}

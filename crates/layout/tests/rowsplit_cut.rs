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

//! L1 suite of law L-ROWSPLIT-CUT (campaign DOCX-NEW, verbale
//! `TMP\g3\rowsplit-impl\verbale-passo0.md`): the multi-cell row
//! split. The measured laws, in the tables.rs fixture arithmetic
//! (A=200, D=100, single=300, bt=10, line pitch 300, natural
//! single-line row 310 tw, fit bottom = 5000 - 10):
//!
//! - **LAW 1 (the horizontal cut)**: the row split is ONE horizontal
//!   cut at the fit bottom - EVERY cell places all its lines whose
//!   `baseline + D` fits, even when an earlier cell already
//!   overflowed (LO probes p3_ctl/p4_mid: the shallow later cell
//!   keeps its line at the page bottom; the real L7-243 Shkoder row
//!   keeps cell5 '-' and cell6 '3+5+6' at y 496.9);
//! - **LAW 2 (the continuation re-anchor)**: each cell with a
//!   residual re-anchors its own remaining stack at the fragment's
//!   content top with the cell's natural rhythm; the FIRST remaining
//!   paragraph's `w:before` applies at that anchor - a mid-paragraph
//!   split included (LO probe p1_gap: the residual line sits at
//!   fragment top + exactly its before 560 tw; probe p5_mpara: the
//!   before re-applies even when the paragraph started on the
//!   previous page). Cells with no residual contribute NOTHING to
//!   the fragment (no duplication).
//!
//! The candidate reading of the rowfit REPORT §4.2 ("re-slottate
//! sequenzialmente") is superseded: the staircase, the slice re-base
//! and the bare re-anchor are all refuted by the p1_gap probe.
//!
//! RED stage: runtime - `place_row_lines` returns at the FIRST
//! failing line, so the later cells' fitting lines are lost from the
//! page, the resume cursor is single-cell (later cells re-place
//! their already-placed lines in the fragment) and the resumed
//! fragment drops the first remaining paragraph's before.

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, SectionFrame, TableCellFlow,
    TableFlow, TableRowFlow, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The standard frame: text top 1000, bottom 5000 (fit bottom 4990
/// after the row's bottom border).
fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 6000,
        column_count: 1,
        column_gap_tw: 0,
        column_widths_tw: Vec::new(),
        column_gaps_tw: Vec::new(),
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    }
}

/// The cell line metrics: A=200, D=100, single=300 twips.
fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 300,
        blank_single_tw: 0,
    }
}

fn single() -> LineRule {
    LineRule::Auto { line: 240 }
}

fn cell_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 108,
        box_width_tw: 2784,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn cell_para(lines: usize, before: i32) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 240,
        contextual_spacing: false,
        style_id: None,
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: single(),
        spacing_before_tw: before,
        spacing_after_tw: 0,
        border_bottom: None,
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

fn cell(paras: Vec<CellParagraphFlow>) -> TableCellFlow {
    TableCellFlow {
        paragraphs: paras,
        blocks: Vec::new(),
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

/// One filler row (single cell, one line): pitch 310 tw, so filler
/// row N (0-based) opens at top 1000 + 310N.
fn filler() -> TableRowFlow {
    TableRowFlow {
        cells: vec![cell(vec![cell_para(1, 0)])],
        tr_height: None,
        tbl_header: false,
        cant_split: false,
        keep_with_next: false,
        border_top_tw: 10,
        cells_top_tw: 10,
        own_border_top_tw: 10,
        cells_own_top_tw: 10,
        border_bottom_tw: 10,
        cells_bottom_tw: 10,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
        anchor_footprint_tw: None,
    }
}

fn split_row(cells: Vec<TableCellFlow>) -> TableRowFlow {
    TableRowFlow {
        cells,
        tr_height: None,
        tbl_header: false,
        cant_split: false,
        keep_with_next: false,
        border_top_tw: 10,
        cells_top_tw: 10,
        own_border_top_tw: 10,
        cells_own_top_tw: 10,
        border_bottom_tw: 10,
        cells_bottom_tw: 10,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
        anchor_footprint_tw: None,
    }
}

fn table(rows: Vec<TableRowFlow>) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![3000, 3000],
        entry_bt_tw: (rows).first().map(|r| r.border_top_tw).unwrap_or(0),
        rows,
        nested: None,
    }
}

fn doc(tables: Vec<TableFlow>) -> Document {
    Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum: false,
        web_view: false,
        vml_lines: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: Notes::none(0),
        paragraphs: Vec::new(),
        tables,
        blocks: vec![FlowBlock::Table(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

/// The (cell, paragraph, line, baseline) tuples of a placed row
/// fragment, in placement order.
fn tuples(row: &layout::PageTableRow) -> Vec<(usize, usize, usize, i32)> {
    row.lines
        .iter()
        .map(|l| (l.cell, l.paragraph, l.line, l.baseline_tw))
        .collect()
}

#[test]
fn later_cells_keep_their_fitting_lines_at_the_cut() {
    // LAW 1 (probe p4_mid, the real Shkoder row): 10 fillers bring
    // the split row's content top to 4110 (baselines 4310 + 300k,
    // fit bottom 4990). Cell0's line 2 (bottom 5010) overflows, but
    // cell1's two shallow lines (bottoms 4410/4710) fit - the
    // horizontal cut keeps them on the page.
    let rows: Vec<TableRowFlow> = (0..10)
        .map(|_| filler())
        .chain([split_row(vec![
            cell(vec![cell_para(4, 0)]),
            cell(vec![cell_para(2, 0)]),
        ])])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2, "the row splits across the pages");
    let fragment = &pages[0].tables[0].rows[10];
    assert!(fragment.split, "the row split");
    assert_eq!(
        tuples(fragment),
        vec![
            (0, 0, 0, 4310),
            (0, 0, 1, 4610),
            (1, 0, 0, 4310),
            (1, 0, 1, 4610),
        ],
        "every cell keeps the lines that fit the cut"
    );
}

#[test]
fn the_continuation_re_anchors_each_cells_residual_stack() {
    // LAW 2 (probe p1_gap): cell0 keeps two lines (its third
    // overflows), cell1 keeps its first paragraph (the second, with
    // before 560, anchors at 5170 and overflows). The continuation
    // re-anchors cell0's residual line bare (its paragraph carries
    // no before) at the fragment content top (1010 + A = 1210), and
    // cell1's residual paragraph at content top + ITS before
    // (1010 + 560 + 200 = 1770) - the measured +28.0 pt of the
    // p1_gap probe. Cell1's placed paragraph does NOT return.
    let rows: Vec<TableRowFlow> = (0..10)
        .map(|_| filler())
        .chain([split_row(vec![
            cell(vec![cell_para(3, 0)]),
            cell(vec![cell_para(1, 0), cell_para(1, 560)]),
        ])])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2);
    let fragment = &pages[0].tables[0].rows[10];
    assert_eq!(
        tuples(fragment),
        vec![(0, 0, 0, 4310), (0, 0, 1, 4610), (1, 0, 0, 4310)],
        "cell1's fitting line stays at the cut"
    );
    let cont = &pages[1].tables[0].rows[0];
    assert_eq!(cont.row, 10, "the continuation re-opens the split row");
    assert_eq!(
        tuples(cont),
        vec![(0, 0, 2, 1210), (1, 1, 0, 1770)],
        "each cell's residual re-anchors at the fragment top, the \
         first remaining paragraph's before riding on it"
    );
}

#[test]
fn an_empty_cell_row_with_a_geometric_failure_still_cuts() {
    // G3 (law L-ROWSPLIT-CUT law 1, the real L7-244 Federacija
    // regression): a row carrying a text-less cell cuts horizontally
    // when the failure is GEOMETRIC (the line's own bottom
    // overflows, no after term) - LibreOffice keeps the later
    // cells' first lines at the cut (cell5 '-' and cell6 '0+0' at
    // the L7-244 p9 bottom) and the continuation carries every
    // residual. The LARGE empty-cell exception applies only to the
    // AFTER-DRIVEN failure (the trailing-after split, pinned by the
    // `table_split_fit` suite): the first GREEN cut the row but the
    // empty-cell early return dropped the later cells' lines
    // entirely (content loss: '0+0' nowhere in the PDF).
    let mut split = split_row(vec![
        cell(vec![cell_para(3, 0)]),
        cell(vec![cell_para(1, 0)]),
        cell(vec![cell_para(1, 0), cell_para(1, 300)]),
    ]);
    split.has_empty_cell = true;
    let rows: Vec<TableRowFlow> = (0..10).map(|_| filler()).chain([split]).collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2);
    let fragment = &pages[0].tables[0].rows[10];
    assert_eq!(
        tuples(fragment),
        vec![
            (0, 0, 0, 4310),
            (0, 0, 1, 4610),
            (1, 0, 0, 4310),
            (2, 0, 0, 4310)
        ],
        "the geometric failure cuts: every cell keeps its fitting lines"
    );
    let cont = &pages[1].tables[0].rows[0];
    assert_eq!(cont.row, 10);
    assert_eq!(
        tuples(cont),
        vec![(0, 0, 2, 1210), (2, 1, 0, 1510)],
        "the continuation carries every residual - the empty cell's row \
         loses no content, the residual paragraph's before riding on it"
    );
}

#[test]
fn a_mid_paragraph_resume_re_applies_the_paragraph_before() {
    // LAW 2, the mid-paragraph case (probe p5_mpara): cell0's second
    // paragraph (before 560) places two lines on the page (anchors
    // 4550/4850, the before consumed between the paragraphs); its
    // remaining lines re-anchor at the fragment content top WITH the
    // before again (1010 + 560 + 200 = 1770, then 2070) - the
    // measured Ad@frag_top + 28.0 pt. Cell1's shallow line stays at
    // the cut and never returns.
    let rows: Vec<TableRowFlow> = (0..8)
        .map(|_| filler())
        .chain([split_row(vec![
            cell(vec![cell_para(1, 0), cell_para(4, 560)]),
            cell(vec![cell_para(1, 0)]),
        ])])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2);
    let fragment = &pages[0].tables[0].rows[8];
    assert_eq!(
        tuples(fragment),
        vec![
            (0, 0, 0, 3690),
            (0, 1, 0, 4550),
            (0, 1, 1, 4850),
            (1, 0, 0, 3690)
        ],
        "the before-anchored lines and cell1's shallow line stay"
    );
    let cont = &pages[1].tables[0].rows[0];
    assert_eq!(cont.row, 8);
    assert_eq!(
        tuples(cont),
        vec![(0, 1, 2, 1770), (0, 1, 3, 2070)],
        "the split paragraph's remaining lines re-anchor with its \
         before at the fragment top"
    );
}

#[test]
fn a_first_line_with_before_that_overflows_moves_the_whole_row() {
    // L-ROWSPLIT-WHOLE (probe `TMP\rowsplit\probe`, the real L4-085 row
    // 9): cell0's first line carries `w:spacing w:before` and its box
    // overflows the fit bottom; cell1's own first line would fit.
    // LibreOffice moves the WHOLE row to the next page; the per-cell
    // cut kept cell1's line on this page.
    let rows: Vec<TableRowFlow> = (0..10)
        .map(|_| filler())
        .chain([split_row(vec![
            cell(vec![cell_para(1, 1000)]),
            cell(vec![cell_para(2, 0)]),
        ])])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2, "the row moves to the next page");
    assert_eq!(
        pages[0].tables[0].rows.len(),
        10,
        "no fragment of the row stays on the first page"
    );
    let moved = &pages[1].tables[0].rows[0];
    assert!(!moved.split, "the moved row is whole");
}

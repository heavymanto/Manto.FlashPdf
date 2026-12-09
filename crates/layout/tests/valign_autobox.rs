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

//! G3 (law L-VALIGN-AUTOBOX, the L-VMERGE-VALIGN follow-up - the
//! residuo L2-054 and the guardia phenomenon on L2-045, verbale
//! `TMP\g3\vmerge\verbale-passo0.md`): the vAlign stack of a cell
//! whose last paragraph carries `auto N >= 240` reads the line's
//! FULL scaled box - the single line box plus the rule's departing
//! extra, the same height the cell contributes to the row
//! (L-LINEXIT-CELL). LibreOffice models the auto-N line as a box
//! scaled N/240 with the baseline at the scaled ascent, so a
//! bottom/center cell in a row driven by the SAME auto line never
//! shifts (the stack fills the row: the valigma matrix CC/BB read
//! +0.00 while we shifted +276 tw = the extra); under a declared
//! trHeight the shift reads `(box - full_box)` and
//! `floor((box - full_box)/2)` (GG 272 = 810 - 538, HH half).
//! Single-line cells keep the T28f arithmetic verbatim (the matrix
//! EE/FF and the whole tvalign.rs suite pin it).
//!
//! The frame arithmetic (A=200, D=100, single=300, bt=10, content
//! top 1010, natural single baseline 1210): an `auto 480` line
//! carries extra `(480-240)/240 * 300 = 300`, so its full box is
//! 600 and a row driven by one such line is `1310 + 300 - 1010 =
//! 600` tall.

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, SectionFrame, TableCellFlow, TableFlow,
    TableRowFlow, paginate,
};
use mantoconvert_units::Twips;
use shaping::{LineMetrics, LineRule};

fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 6000,
        column_count: 1,
        column_gap_tw: 0,
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    }
}

fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        descent_pt: 5.0,
        single_tw: 300,
    }
}

fn cell_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 108,
        box_width_tw: 2784,
        page_break_after: false,
    }
}

fn cell_para(lines: usize, rule: LineRule) -> CellParagraphFlow {
    CellParagraphFlow {
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        line_rule: rule,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

fn auto480() -> LineRule {
    LineRule::Auto { line: 480 }
}

fn single240() -> LineRule {
    LineRule::Auto { line: 240 }
}

/// One plain driver cell of `lines` auto-480 lines (vAlign Top).
fn driver_cell(lines: usize) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para(lines, auto480())],
        blocks: Vec::new(),
        v_align: VAlign::Top,
        vmerge_host: false,
    }
}

/// The cell under test: `lines` auto-480 lines carrying the vAlign.
fn valign_cell(lines: usize, v_align: VAlign, rule: LineRule) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para(lines, rule)],
        blocks: Vec::new(),
        v_align,
        vmerge_host: false,
    }
}

fn row(cells: Vec<TableCellFlow>) -> TableRowFlow {
    TableRowFlow {
        cells,
        tr_height: None,
        tbl_header: false,
        cant_split: false,
        border_top_tw: 10,
        own_border_top_tw: 10,
        border_bottom_tw: 10,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
    }
}

fn atleast(val: i32) -> Option<TrHeight> {
    Some(TrHeight {
        val: Twips::new(val),
        rule: HeightRule::AtLeast,
    })
}

/// A plain single-240 tail row: keeps the row under test OFF the
/// table's last seat (L-CELL-EXIT-LEAD reads the reduced lead
/// `(N - 240)` there, not the full departing extra - the law's row
/// must be an interior row like the real supplementary tables).
fn tail_row() -> TableRowFlow {
    row(vec![
        valign_cell(1, VAlign::Top, single240()),
        valign_cell(1, VAlign::Top, single240()),
    ])
}

fn table(rows: Vec<TableRowFlow>) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        exit_single_tw: 240,
        grid: vec![3000, 3000],
        rows,
        nested: None,
    }
}

fn doc(tables: Vec<TableFlow>) -> Document {
    Document {
        float_push: Vec::new(),
        spacing_sum: false,
        textboxes: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: layout::Notes::none(0),
        paragraphs: Vec::new(),
        tables,
        blocks: vec![FlowBlock::Table(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

fn cell_baselines(placed: &layout::PageTableRow, cell: usize) -> Vec<i32> {
    placed
        .lines
        .iter()
        .filter(|line| line.cell == cell)
        .map(|line| line.baseline_tw)
        .collect()
}

#[test]
fn bottom_autoline_stack_reads_the_full_box() {
    // The L2-045 law (the guardia phenomenon, 25 rows of table e-3):
    // the row is driven by the driver's own auto-480 line (row 600 =
    // full box 600), so the BOTTOM cell's stack fills the row - the
    // label sits on the driver's baseline exactly (the valigma CC
    // probe: LibreOffice +0.00, our pre-law engine +276 tw = the
    // departing extra). Expected: both baselines 1210.
    let pages = run(&doc(vec![table(vec![
        row(vec![
            valign_cell(1, VAlign::Bottom, auto480()),
            driver_cell(1),
        ]),
        tail_row(),
    ])]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![1210]);
    assert_eq!(cell_baselines(placed, 1), vec![1210]);
}

#[test]
fn center_autoline_stack_reads_the_full_box() {
    // The center twin (the valigma BB probe: LibreOffice +0.00, our
    // pre-law engine +143): the full box fills the row, the center
    // shift is zero - the centered label sits on the driver's
    // baseline.
    let pages = run(&doc(vec![table(vec![
        row(vec![
            valign_cell(1, VAlign::Center, auto480()),
            driver_cell(1),
        ]),
        tail_row(),
    ])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![1210]);
    assert_eq!(cell_baselines(placed, 1), vec![1210]);
}

#[test]
fn bottom_autoline_under_declared_box_reads_the_full_box() {
    // The declared-height twin (the valigma GG probe: LibreOffice's
    // shift 272 = 810 - 538, the full box, not the single): the box
    // is 2000, the stack 600 -> offset 1400, the A line moves to
    // 2610 (the pre-law single-box reading moved it to 2910).
    let pages = run(&doc(vec![table(vec![
        TableRowFlow {
            cells: vec![valign_cell(1, VAlign::Bottom, auto480()), driver_cell(1)],
            tr_height: atleast(2000),
            tbl_header: false,
            cant_split: false,
            border_top_tw: 10,
            own_border_top_tw: 10,
            border_bottom_tw: 10,
            margin_top_tw: 0,
            margin_bottom_tw: 0,
            has_empty_cell: false,
        },
        tail_row(),
    ])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![2610]);
    // The top-anchored driver keeps its natural anchor.
    assert_eq!(cell_baselines(placed, 1), vec![1210]);
}

#[test]
fn multiline_autoline_stack_reads_the_full_box() {
    // A two-line auto-480 cell: the stack is the first line's top to
    // the LAST line's full box - advance 600 (natural 300 + extra
    // 300) plus the final line's 300 + extra 300 = 1200 against the
    // 3-line driver's 1800 box: the bottom offset is 600, the
    // baselines land at 1810 and 2410 (the pre-law reading omitted
    // the final extra: stack 900, offset 900).
    let pages = run(&doc(vec![table(vec![
        row(vec![
            valign_cell(2, VAlign::Bottom, auto480()),
            driver_cell(3),
        ]),
        tail_row(),
    ])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![1810, 2410]);
}

#[test]
fn single_line_cells_keep_the_t28f_arithmetic() {
    // The pin (the valigma FF probe and the whole tvalign.rs suite):
    // a single-240 line carries no extra - the bottom stack stays
    // the single box 300 in the auto-480-driven row 600, offset
    // 300, the A line moves to 1510. The law must not move the
    // single-rule cells.
    let pages = run(&doc(vec![table(vec![
        row(vec![
            valign_cell(1, VAlign::Bottom, single240()),
            driver_cell(1),
        ]),
        tail_row(),
    ])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![1510]);
    assert_eq!(cell_baselines(placed, 1), vec![1210]);
}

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

//! G3 (laws L-EXIT-bis x L-VALIGN-AUTOBOX, adjudicated - the merge
//! conflict resolution, verbale `TMP\g3\vmergefix\`): the vAlign
//! stack of a cell whose last paragraph carries `auto N >= 240`
//! reads the line box plus the S-LEAD `trunc((N-240)/240 * S)` with
//! S = the DOCUMENT-DEFAULT single (`TableFlow::exit_single_tw`,
//! 240 in this fixture - the degenerate convention) - the same
//! font-free term the table-exit boundary reads (L-EXIT-bis), on
//! EVERY row. The pre-merge vmerge law read the FULL scaled box
//! (the line's own single): an S~single artifact of the valigma
//! matrix (TNR 12pt cells whose single matched the default's S -
//! the sonda7 probes in the real environment discriminate: a
//! declared-box host centers at `(box - single - S)/2`, 1598tw
//! measured against the full-line 1448 refuted; the region's text
//! rows sit at single+S and a one-line host lands exactly on the
//! middle row's baseline). Single-line cells keep the T28f
//! arithmetic verbatim (the matrix EE/FF and the whole tvalign.rs
//! suite pin it).
//!
//! The frame arithmetic (A=200, D=100, single=300, bt=10, content
//! top 1010, natural single baseline 1210): an `auto 480` line
//! carries the S-lead `(480-240)/240 * 240 = 240`, so its stack box
//! is 300 + 240 = 540 while a row driven by one such line reads
//! `1310 + 240 - 1010 = 540` tall (G3 L-TBLROW-STACK repins the
//! interior row-height seat on the same S-lead - the row box and
//! the vAlign stack now read the SAME term, the consistent pair the
//! vmergefix adjudication had left declared; the pre-law row box
//! kept the full cell extra, 600).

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

fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 300,
        blank_single_tw: 0,
    }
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

fn cell_para(lines: usize, rule: LineRule) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 240,
        contextual_spacing: false,
        style_id: None,
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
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
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

/// The cell under test: `lines` auto-480 lines carrying the vAlign.
fn valign_cell(lines: usize, v_align: VAlign, rule: LineRule) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para(lines, rule)],
        blocks: Vec::new(),
        v_align,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

fn row(cells: Vec<TableCellFlow>) -> TableRowFlow {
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
fn bottom_autoline_stack_reads_the_default_single_lead() {
    // The L2-045 law (the guardia phenomenon, 25 rows of table e-3),
    // REPINNED by the exitbis x vmerge adjudication
    // (`TMP\g3\vmergefix\`, the sonda7 P1/P2 probes): the vAlign
    // stack carries the auto-N trailing as the S-lead
    // `trunc((N-240)/240 * S)` with S = the DOCUMENT-DEFAULT single
    // (`exit_single_tw`, 240 in this fixture) - NOT the line's full
    // box. The pre-merge "full box" reading was an S~single artifact
    // of the valigma matrix (TNR 12pt cells whose single matched the
    // default's S). Stack 300 + 240 = 540 in the 540 row (G3
    // L-TBLROW-STACK: the row box carries the same S-lead - the
    // pre-law row read 600 with the full cell extra) -> the BOTTOM
    // offset is 0, the label sits at the driver's baseline (the
    // driver stays top-anchored at 1210; the pre-L-TBLROW-STACK pin
    // read 1270 against the 600 row).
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
fn center_autoline_stack_reads_the_default_single_lead() {
    // The center twin (the valigma BB probe, repinned as above): the
    // stack 540 in the 540 row (L-TBLROW-STACK) centers at
    // (540 - 540) / 2 = 0 - the centered label sits at the driver's
    // baseline (the pre-law pin read 1240 against the 600 row).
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
fn bottom_autoline_under_declared_box_reads_the_default_single_lead() {
    // The declared-height twin (the valigma GG probe, REPINNED by the
    // adjudication - the sonda7 P1 probe is this shape in the real
    // environment: TNR 24pt cells, trHeight box, the measured offset
    // (box - single - S) / 2 = 1598tw against the full-line reading
    // 1448 refuted): the box is 2000, the stack 300 + 240 = 540 ->
    // offset 1460, the A line moves to 2670 (the pre-adjudication
    // full-box reading moved it to 2610; the pre-law single-box
    // reading to 2910).
    let pages = run(&doc(vec![table(vec![
        TableRowFlow {
            cells: vec![valign_cell(1, VAlign::Bottom, auto480()), driver_cell(1)],
            tr_height: atleast(2000),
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
        },
        tail_row(),
    ])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![2670]);
    // The top-anchored driver keeps its natural anchor.
    assert_eq!(cell_baselines(placed, 1), vec![1210]);
}

#[test]
fn multiline_autoline_stack_reads_the_default_single_lead() {
    // A two-line auto-480 cell (REPINNED by the adjudication): the
    // stack is the first line's top to the LAST line's box plus the
    // S-lead - advance 600 (natural 300 + the interior extra 300,
    // the line-pitch seat, untouched) plus the final line's 300 +
    // S-lead 240 = 1140 against the 3-line driver's 1740 box (G3
    // L-TBLROW-STACK: the driver row reads A 200 + 2x600 + D 100 +
    // S-lead 240; the pre-law box carried the full extra, 1800):
    // the bottom offset is 600, the baselines land at 1810 and 2410
    // (the pre-adjudication full-box trailing read 1200/600; the
    // pre-law reading omitted the trailing entirely: 900/900).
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
    // the single box 300 in the auto-480-driven row 540 (G3
    // L-TBLROW-STACK: the S-lead row box; the pre-law row read 600),
    // offset 240, the A line moves to 1450. The law must not move
    // the single-rule cells.
    let pages = run(&doc(vec![table(vec![
        row(vec![
            valign_cell(1, VAlign::Bottom, single240()),
            driver_cell(1),
        ]),
        tail_row(),
    ])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![1450]);
    assert_eq!(cell_baselines(placed, 1), vec![1210]);
}

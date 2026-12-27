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

//! L1 suite of the cell vertical alignment in the paginator (task
//! T28f, campaign DOCK-ADV/T28 = G3 real/, I-06 amendment -
//! ratifica differita alla revisione di serie). The laws come from
//! the T28f passo 0 black-box probes on the golden master
//! (`TMP\t28\t28f\passo0\verbale-passo0.md`), in the tables.rs
//! fixture arithmetic (A=200, D=100, single=300, bt=10, natural
//! single-line baseline 1210, content top 1010):
//!
//! - **VF1 (center)**: the cell's stack shifts by
//!   `floor((box - stack) / 2)` inside the row's CONTENT box -
//!   `[content_top, content_top + row stack height]`, the declared
//!   `max(stack, H)` under atLeast, `H` under exact, the floating
//!   reservations included, the cell margins EXCLUDED (probe4:
//!   m200 delta 43.65 pt = floor((2000-253)/2), the
//!   margins-inclusive reading 48.7 pt is rejected); the shift is
//!   continuous, not line-quantized (probe1 q4: +1.5 lines);
//! - **VF2 (bottom)**: `offset = box - stack` - the stack attests
//!   at the box floor (probe4: delta 87.35 pt = 2000-253 exact);
//! - **VF3 (quirk)**: the cell hosting a nested table does NOT
//!   center (probe1: float_center == float_top);
//! - **VF4 (RE-PINNED by G3 law L-VALIGN-SPLITFRAG)**: a row that
//!   splits centers the vAlign cells whose stack COMPLETES inside a
//!   fragment against that fragment's own content box (the placed
//!   stack, extended to the raw atLeast value clamped at the fit
//!   bottom); so do the cells that go on (L-VALIGN-EACHPIECE). The
//!   old "fragments never shift" convention was a never-measured
//!   lacuna - the real L4-145 Minke/Delphinapterus rows and the
//!   step18-22 synthetic probes now measure the law
//!   (`TMP\g3\hdranchor-bis\`).
//!
//! RED stage: compile-time - the `TableCellFlow.v_align` field
//! does not exist yet.

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    CellBlock, CellParagraphFlow, Document, FlowBlock, LineFlow, NestedGeometry, Notes,
    PageTableRow, SectionFrame, TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use mantoconvert_units::Twips;
use shaping::{LineMetrics, LineRule};

/// The standard frame: text top 1000, bottom 5000.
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

fn cell_para(lines: usize) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 240,
        contextual_spacing: false,
        style_id: None,
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: single(),
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

/// One plain cell of `lines` lines (vAlign Top).
fn plain_cell(lines: usize) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para(lines)],
        blocks: Vec::new(),
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

/// One cell of `lines` lines carrying the vAlign under test.
fn valign_cell(lines: usize, v_align: VAlign) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para(lines)],
        blocks: Vec::new(),
        v_align,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

/// One row of the given cells (no declared height, no margins).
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

/// The baselines of one cell's lines in a placed row.
fn cell_baselines(placed: &PageTableRow, cell: usize) -> Vec<i32> {
    placed
        .lines
        .iter()
        .filter(|line| line.cell == cell)
        .map(|line| line.baseline_tw)
        .collect()
}

#[test]
fn center_shifts_the_stack_continuously() {
    // VF1, natural row: the driver's stack is A + 2*single + D =
    // 900, the centered cell's stack 300 -> offset floor(600/2) =
    // 300: the A line moves from 1210 to 1510 (probe1: A1 lands on
    // the middle slot, +1 line for a 3-line driver, +1.5 for 4 -
    // continuous, not quantized).
    let pages = run(&doc(vec![table(vec![row(vec![
        valign_cell(1, VAlign::Center),
        plain_cell(3),
    ])])]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![1510]);
    assert_eq!(cell_baselines(placed, 1), vec![1210, 1510, 1810]);
    // The rendering box moves with the baseline.
    assert_eq!(placed.lines[0].box_tw.y0_tw, 1310);
}

#[test]
fn center_under_atleast_reads_the_declared_box() {
    // VF1 + T28c L1: the box is max(stack, H) = 2000 -> offset
    // floor((2000 - 300)/2) = 850: the A line moves to 2060, the
    // top-anchored driver stays at 1210 (probe3 atl2000_center).
    let pages = run(&doc(vec![table(vec![TableRowFlow {
        cells: vec![valign_cell(1, VAlign::Center), plain_cell(1)],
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
    }])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![2060]);
    assert_eq!(cell_baselines(placed, 1), vec![1210]);
}

#[test]
fn center_rounds_the_offset_down() {
    // VF1 rounding: H = 2001 -> box - stack = 1701 (odd) ->
    // floor(1701/2) = 850, the same 2060 as H = 2000 (probe3/
    // probe4: 873.5 -> 873 and 23.5 -> 23, two independent odd
    // cases; round-half-up would read 2061).
    let pages = run(&doc(vec![table(vec![TableRowFlow {
        cells: vec![valign_cell(1, VAlign::Center), plain_cell(1)],
        tr_height: atleast(2001),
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
    }])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![2060]);
}

#[test]
fn bottom_attests_to_the_stack_box_floor() {
    // VF2: offset = box - stack = 1700 -> the A line moves to
    // 2910 and its bottom (2910 + D 100) attests exactly at the
    // box floor content_top + 2000 = 3010 (probe4
    // m200_atl2000_bottom: delta 87.35 pt = 2000 - 253).
    let pages = run(&doc(vec![table(vec![TableRowFlow {
        cells: vec![valign_cell(1, VAlign::Bottom), plain_cell(1)],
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
    }])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![2910]);
    assert_eq!(
        placed.lines[0].box_tw.y0_tw + placed.lines[0].box_tw.height_tw,
        3010
    );
}

#[test]
fn margins_do_not_enter_the_centering_box() {
    // VF1: the margins wrap the content box but do not enter the
    // centering arithmetic - content top 1000 + 10 + 200 = 1210,
    // natural baseline 1410, box still 2000 -> offset 850: the A
    // line reads 2260 (probe4 m200_atl2000: delta 43.65 pt, the
    // margins-inclusive reading 48.7 pt is rejected; masym: the
    // asymmetric margins change nothing).
    let pages = run(&doc(vec![table(vec![TableRowFlow {
        cells: vec![valign_cell(1, VAlign::Center), plain_cell(1)],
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
        margin_top_tw: 200,
        margin_bottom_tw: 200,
        has_empty_cell: false,
        anchor_footprint_tw: None,
    }])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![2260]);
    assert_eq!(cell_baselines(placed, 1), vec![1410]);
}

#[test]
fn the_cell_hosting_a_table_does_not_center() {
    // VF3 quirk: a cell whose blocks contain a nested table never
    // centers - the paragraph keeps its natural anchor 1210
    // against the 3-line driver that would shift it by 300
    // (probe1: float_center == float_top).
    let host_cell = TableCellFlow {
        paragraphs: vec![cell_para(1)],
        blocks: vec![CellBlock::Paragraph(0), CellBlock::Table(1)],
        v_align: VAlign::Center,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    };
    let nested = TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![1500, 1500],
        // L-ENTRY-BT flip: the single nested row's bt 10 (an inline
        // construction, so the derived form cannot clone it).
        entry_bt_tw: 10,
        rows: vec![TableRowFlow {
            cells: vec![plain_cell(1)],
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
        }],
        nested: Some(NestedGeometry {
            left_rel_tw: 108,
            clip_rel_tw: 3010,
        }),
    };
    let mut host = table(vec![row(vec![host_cell, plain_cell(3)])]);
    host.grid = vec![3000, 3000];
    let pages = run(&doc(vec![host, nested]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(placed, 0), vec![1210]);
}

#[test]
fn first_fragment_centers_the_completing_cell() {
    // VF4 RE-PINNED (G3, law L-VALIGN-SPLITFRAG,
    // `TMP\g3\hdranchor-bis\`): a row that splits centers the
    // vAlign cells whose stack COMPLETES inside the first
    // fragment against the fragment's own content box - the
    // placed stack (13 lines = 3900 tw here), NOT the whole row
    // box (the 20-line row would read 5700 and land the line at
    // 3310: refuted by the real L4-145 Minke row, where the
    // 3-line row centers its 1-line cells at +5.5 pt = half of
    // the 2-line fragment, not the +11 of the whole row) and NOT
    // the natural anchor (the old VF4 convention, pinned "never
    // measured: zero real instances" - the L4-145 and
    // Delphinapterus rows now measure it). The synthetic twin
    // (step18 frag70: 62-line fragment, 1-line center cell) puts
    // the X at exactly floor((62-1)/2) = +30.5 lines.
    let pages = run(&doc(vec![table(vec![row(vec![
        valign_cell(1, VAlign::Center),
        plain_cell(20),
    ])])]));
    assert_eq!(pages.len(), 2, "the 20-line driver splits the row");
    let first = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(first, 0), vec![3010]);
    assert_eq!(
        cell_baselines(first, 1).len(),
        13,
        "the driver lines that fit: 1210..4810"
    );
}

#[test]
fn first_fragment_bottom_anchors_at_the_fragment_floor() {
    // L-VALIGN-SPLITFRAG, the bottom face (step18 frag70b: the
    // bottom cell's line attests at the fragment's LAST line):
    // offset = box - stack = 3900 - 300 = 3600 -> the baseline
    // lands on the fragment's deepest driver line, 4810.
    let pages = run(&doc(vec![table(vec![row(vec![
        valign_cell(1, VAlign::Bottom),
        plain_cell(20),
    ])])]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(first, 0), vec![4810]);
}

#[test]
fn first_fragment_centers_the_two_line_cell() {
    // L-VALIGN-SPLITFRAG (step18 frag70c2: the 2-line center cell
    // sits at floor((62-2)/2) = +30 lines): stack 600, offset
    // (3900 - 600) / 2 = 1650 -> [2860, 3160].
    let pages = run(&doc(vec![table(vec![row(vec![
        valign_cell(2, VAlign::Center),
        plain_cell(20),
    ])])]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(first, 0), vec![2860, 3160]);
}

#[test]
fn residual_cell_that_fills_the_fragment_stays_at_its_top() {
    // L-VALIGN-SPLITFRAG (the real Minke row's cell4/cell6: the
    // cells whose lines fill the fragment have no room to move in):
    // the 20-line center cell places 13 lines and keeps them at
    // 1210..4810, exactly like the top-anchored driver.
    let pages = run(&doc(vec![table(vec![row(vec![
        valign_cell(20, VAlign::Center),
        plain_cell(20),
    ])])]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0].rows[0];
    assert_eq!(
        cell_baselines(first, 0),
        (0..13).map(|k| 1210 + 300 * k).collect::<Vec<_>>()
    );
}

#[test]
fn atleast_below_the_fragment_keeps_the_fragment_box() {
    // L-VALIGN-SPLITFRAG (the real Minke row: trHeight 301
    // atLeast under a 440-tw fragment): the raw declared value
    // only EXTENDS the fragment box, never shrinks it - the
    // offset stays the fragment's (3900 - 300) / 2 = 1800 ->
    // 3010 (step21 atl7000: +31.00L, identical to nodecl).
    let pages = run(&doc(vec![table(vec![TableRowFlow {
        cells: vec![valign_cell(1, VAlign::Center), plain_cell(20)],
        tr_height: atleast(1000),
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
    }])]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(first, 0), vec![3010]);
}

#[test]
fn atleast_above_the_fragment_clamps_to_the_fit_bottom() {
    // L-VALIGN-SPLITFRAG (step20-22: the declared box above the
    // fragment extends to min(H, the fit room) - the LO sweep
    // 13900/13920/13950 lands the X at exactly (H - 11 pt) / 2,
    // and 20000/30000 both clamp at the page bottom): the room
    // is row_fit_bottom 4990 - content_top 1010 = 3980, the box
    // max(3900, min(20000, 3980)) = 3980, offset (3980 - 300) /
    // 2 = 1840 -> 3050.
    let pages = run(&doc(vec![table(vec![TableRowFlow {
        cells: vec![valign_cell(1, VAlign::Center), plain_cell(20)],
        tr_height: atleast(20000),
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
    }])]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0].rows[0];
    assert_eq!(cell_baselines(first, 0), vec![3050]);
}

#[test]
fn continuation_completing_cell_centers_against_the_continuation_box() {
    // L-VALIGN-SPLITFRAG, the continuation face (step19 cont65:
    // the C-cell residuals that complete on the second page
    // center against the CONTINUATION's own box - top + 27.5 pt
    // = floor((8 lines - 3 lines) / 2), measured IDENTICAL in
    // both engines): the 16-line center cell splits 13 + 3, the
    // driver 13 + 7; the continuation box is the driver's
    // 7-line stack 2100, the center stack 900, offset 600 ->
    // [1810, 2110, 2410] on page 2. A pin of the measured
    // current behaviour (the completion branch already reads the
    // natural fragment box on resume).
    let pages = run(&doc(vec![table(vec![row(vec![
        valign_cell(16, VAlign::Center),
        plain_cell(20),
    ])])]));
    assert_eq!(pages.len(), 2);
    let second = &pages[1].tables[0].rows[0];
    assert_eq!(cell_baselines(second, 0), vec![1810, 2110, 2410]);
}

/// The baselines a cell of 20 lines takes on both pages of its split row,
/// `height` tall at least.
fn split_baselines(v_align: VAlign, height: i32) -> (Vec<i32>, Vec<i32>) {
    let mut split = row(vec![valign_cell(20, v_align)]);
    split.tr_height = atleast(height);
    let pages = run(&doc(vec![table(vec![split])]));
    assert_eq!(pages.len(), 2);
    let piece = |page: usize| cell_baselines(&pages[page].tables[0].rows[0], 0);
    (piece(0), piece(1))
}

#[test]
fn every_piece_of_a_split_row_aligns_its_own_lines() {
    // L-VALIGN-EACHPIECE (R-18, `sonda264.py`..`sonda266.py`): the lines a
    // cell takes on a page align inside the piece of the row on that page,
    // whether the cell goes on or not.
    let (top, top_rest) = split_baselines(VAlign::Top, 7000);
    let (center, center_rest) = split_baselines(VAlign::Center, 7000);
    let (bottom, bottom_rest) = split_baselines(VAlign::Bottom, 7000);
    assert_eq!((top.len(), top_rest.len()), (13, 7));
    // 13 lines of 300 tw on a piece of 3980 (both strokes out): 80 to spare.
    assert_eq!((center[0] - top[0], bottom[0] - top[0]), (40, 80));
    // The rest of the declared height is the piece of the second page.
    let spare = bottom_rest[0] - top_rest[0];
    assert!((800..=920).contains(&spare), "{spare}");
    assert_eq!(center_rest[0] - top_rest[0], spare / 2);
}

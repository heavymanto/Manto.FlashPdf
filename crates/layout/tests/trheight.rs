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

//! L1 suite of the declared row height in the paginator (task T28c,
//! campaign DOCK-ADV, I-06 amendment - ratifica differita alla
//! revisione di serie). The laws come from the T28c passo 0
//! black-box probes on the golden master
//! (`TMP\t28\t28c\passo0\verbale-passo0.md`), in the tables.rs
//! fixture arithmetic (A=200, D=100, single=300, bt=10, natural
//! single-line row 310 tw):
//!
//! - **L1 (atLeast, H >= stack)**: the row's content area is
//!   `max(stack, H)` tall: `e = b + bt + max(stack, H)`, the text
//!   stays top-anchored (probe atl2000: pitch 2010 tw = H + bt;
//!   atl1500: 1510 tw);
//! - **L2 (atLeast, H < stack)**: no-op (atl200 == ctrl);
//! - **L3 (exact)**: the row box is exactly H from the top border,
//!   `e = b + H`, the content anchors naturally and may overflow
//!   below, painted, not clipped (exact2000/1500/200);
//! - **L4 (fit)**: the fit test reads the inflated height (atLeast:
//!   `bt + max(stack, H)`; exact: `H`) - a row whose box does not
//!   fit moves WHOLE to the next page, no line-granular split
//!   (atlfit, atl4split, exact4split).
//!
//! RED stage: runtime - the `TableRowFlow.tr_height` vocabulary
//! exists but the paginator ignores it.

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, SectionFrame, TableCellFlow,
    TableFlow, TableRowFlow, paginate,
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

/// One single-column row of `lines` lines with an optional declared
/// height.
fn row(lines: usize, tr_height: Option<TrHeight>) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para(lines)],
            blocks: Vec::new(),
            v_align: VAlign::Top,
            vmerge_host: false,
            vmerge_rows: 0,
            blank: false,
            opens_blank: false,
        }],
        tr_height,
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

fn exact(val: i32) -> Option<TrHeight> {
    Some(TrHeight {
        val: Twips::new(val),
        rule: HeightRule::Exact,
    })
}

fn table(rows: Vec<TableRowFlow>) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![6000],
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

#[test]
fn atleast_inflates_the_content_bottom() {
    // Law L1: stack=300, H=2000 -> the content area is 2000 tall:
    // e = 1000 + 10 + 2000 = 3010, the row height 2010 (probe
    // atl2000: pitch 2010 tw). The text stays top-anchored at the
    // natural baseline 1210; the next row anchors below the box.
    let pages = run(&doc(vec![table(vec![row(1, atleast(2000)), row(1, None)])]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].height_tw, 2010);
    assert_eq!(placed.rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(placed.rows[1].top_tw, 3010);
    assert_eq!(placed.rows[1].lines[0].baseline_tw, 3220);
}

#[test]
fn atleast_below_the_stack_is_a_noop() {
    // Law L2: H=200 < stack=300 -> the geometry is the natural one
    // (probe atl200 == ctrl).
    let pages = run(&doc(vec![table(vec![row(1, atleast(200)), row(1, None)])]));
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].height_tw, 310);
    assert_eq!(placed.rows[1].top_tw, 1310);
}

#[test]
fn exact_sets_the_row_box() {
    // Law L3: e = b + H = 2500 with H=1500 (probe exact1500: pitch
    // exactly 1500 tw, no border term); the line stays at its
    // natural anchor.
    let pages = run(&doc(vec![table(vec![row(1, exact(1500)), row(1, None)])]));
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].height_tw, 1500);
    assert_eq!(placed.rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(placed.rows[1].top_tw, 2500);
    assert_eq!(placed.rows[1].lines[0].baseline_tw, 2710);
}

#[test]
fn exact_smaller_than_the_stack_overflows() {
    // Law L3: H=200 < the two-line stack (natural e 1610) - the box
    // stays 200, BOTH lines still place at their natural anchors and
    // the next row overlaps them (probe exact200: R1 baseline sits
    // inside R0's text).
    let pages = run(&doc(vec![table(vec![row(2, exact(200)), row(1, None)])]));
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].height_tw, 200);
    assert_eq!(placed.rows[0].lines.len(), 2);
    assert_eq!(placed.rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(placed.rows[0].lines[1].baseline_tw, 1510);
    assert_eq!(placed.rows[1].top_tw, 1200);
    assert_eq!(placed.rows[1].lines[0].baseline_tw, 1410);
}

#[test]
fn atleast_row_that_does_not_fit_moves_whole() {
    // Law L4: 11 natural rows bring the boundary to 4410; the tall
    // row's single line would fit (e 4720 <= 5000) but its box
    // (4410 + 10 + 2000 = 6420) does not - the row moves WHOLE to
    // page 2 (probe atlfit/atl4split: no line-granular split).
    let rows: Vec<TableRowFlow> = (0..11)
        .map(|_| row(1, None))
        .chain([row(1, atleast(2000)), row(1, None)])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2, "the tall row opens a second page");
    assert_eq!(pages[0].tables[0].rows.len(), 11);
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 11);
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(second.rows[0].height_tw, 2010);
    assert_eq!(second.rows[0].lines.len(), 1, "the line moved with the row");
    assert_eq!(second.rows[1].top_tw, 3010);
}

#[test]
fn exact_row_that_does_not_fit_moves_whole() {
    // Law L4 with exact: the box 4410 + 1500 = 5910 does not fit -
    // whole move (probe exact4split).
    let rows: Vec<TableRowFlow> = (0..11)
        .map(|_| row(1, None))
        .chain([row(1, exact(1500)), row(1, None)])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2);
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 11);
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(second.rows[0].height_tw, 1500);
    assert_eq!(second.rows[1].top_tw, 2500);
}

#[test]
fn atleast_row_that_fits_places_on_the_page() {
    // The complement of the whole-move law: 6 natural rows bring the
    // boundary to 2860, the box 2860 + 10 + 2000 = 4870 fits - the
    // tall row places on page 1 and the following row (top 4870,
    // baseline 5080) moves to page 2.
    let rows: Vec<TableRowFlow> = (0..6)
        .map(|_| row(1, None))
        .chain([row(1, atleast(2000)), row(1, None)])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0];
    assert_eq!(first.rows.len(), 7);
    assert_eq!(first.rows[6].top_tw, 2860);
    assert_eq!(first.rows[6].height_tw, 2010);
    assert_eq!(pages[1].tables[0].rows[0].row, 7);
    assert_eq!(pages[1].tables[0].rows[0].top_tw, 1000);
}

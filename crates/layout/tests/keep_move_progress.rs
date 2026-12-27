// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C1 (G3 stability, L4-081/L4-101): the keep-move whole-move
//! loop. A row taller than the page splits across two pages; the
//! pending row after it fails the fit and whole-moves WITH the
//! header-keep retract (T28u law L-B) - the table restarts from
//! its headers, the tall row splits again, the pending row fails
//! again: the identical sequence repeats forever, the page count
//! grows unbounded (the measure: 2100+ pages for a 7-page
//! document, a 7.8 GB allocation on the L4-101 twin).
//!
//! The progress rule of the keep-move: the retract never fires
//! TWICE for the same pending row - a second consecutive
//! whole-move of the same row proves the retract useless (the
//! identical geometry repeats), so the row moves alone to the
//! fresh page instead. The measured single-retract behaviour of
//! the law L-B pins is untouched (they exercise ONE retract).

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, SectionFrame, TableCellFlow,
    TableFlow, TableRowFlow, paginate,
};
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

fn cell_para(lines: usize) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 240,
        contextual_spacing: false,
        style_id: None,
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: LineRule::Auto { line: 240 },
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

fn row(lines: usize, tbl_header: bool) -> TableRowFlow {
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
        tr_height: None,
        tbl_header,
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

#[test]
fn the_keep_move_retract_never_loops_on_a_page_taller_row() {
    // The header run (rows 0-1, tblHeader) + the TALL row 2 (40
    // lines: the page holds ~12, so it splits across 3+ pages) +
    // the pending row 3 (6 lines: never fits after the tall row's
    // fragments). Without the progress rule the pending row
    // whole-moves with the keep retract, the table restarts, the
    // tall row splits again - forever. The paginate must
    // TERMINATE (the test itself is the pin: a hang is the bug).
    let rows = vec![
        row(1, true),
        row(1, true),
        row(40, false),
        row(6, false),
        row(6, false),
    ];
    let pages = paginate(&doc(vec![table(rows)])).expect("a valid document must paginate");
    // The pagination completes: every row places, the page count is
    // bounded (the tall row spans ~4 pages, the rest follows).
    assert!(
        pages.len() < 15,
        "the page count stays bounded: {}",
        pages.len()
    );
    // The tall row's fragments exist (split rows with continuation).
    let tall_fragments: Vec<_> = pages
        .iter()
        .flat_map(|p| p.tables.iter().flat_map(|t| t.rows.iter()))
        .filter(|r| r.row == 2)
        .collect();
    assert!(
        tall_fragments.len() >= 3,
        "the tall row splits across pages: {}",
        tall_fragments.len()
    );
    // The pending rows place too.
    let last_rows: Vec<_> = pages
        .iter()
        .flat_map(|p| p.tables.iter().flat_map(|t| t.rows.iter()))
        .filter(|r| r.row == 4)
        .collect();
    assert!(!last_rows.is_empty(), "the row after the tall row places");
}

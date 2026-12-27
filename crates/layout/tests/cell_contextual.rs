// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the contextualSpacing boundary INSIDE a table cell
//! (law L-CELL-CONTEXT, the layout twin of the engine's
//! `cell_boundary_spacing_tw`): two paragraphs of the SAME style in a
//! cell, the first carrying the flag, drop the `after` at their
//! boundary exactly as the body does (T16a). The paginator's
//! `cell_step` used to read `max(after, before)` blindly, so the
//! L5-209 cell paragraphs kept a 6 pt after the Word cascade removed.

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

fn cell_para(style: &str, contextual: bool) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 240,
        contextual_spacing: contextual,
        style_id: Some(style.to_string()),
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: LineRule::Auto { line: 240 },
        spacing_before_tw: 0,
        spacing_after_tw: 120,
        border_bottom: None,
        lines: vec![cell_line()],
    }
}

fn two_paragraph_row(first: CellParagraphFlow, second: CellParagraphFlow) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![first, second],
            blocks: Vec::new(),
            v_align: VAlign::Top,
            vmerge_host: false,
            vmerge_rows: 0,
            blank: false,
            opens_blank: false,
        }],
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

fn run_cell(row: TableRowFlow) -> Vec<i32> {
    let table = TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![6000],
        entry_bt_tw: row.border_top_tw,
        rows: vec![row],
        nested: None,
    };
    let document = Document {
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
        tables: vec![table],
        blocks: vec![FlowBlock::Table(0)],
    };
    let pages = paginate(&document).expect("a valid document must paginate");
    pages[0].tables[0]
        .rows
        .iter()
        .flat_map(|r| r.lines.iter())
        .map(|l| l.baseline_tw)
        .collect()
}

#[test]
fn same_style_contextual_cell_paragraphs_drop_the_boundary_after() {
    // Row content top 1010; line 1 baseline 1210 (A 200). Both
    // paragraphs share style "Compact" and the first carries the
    // flag: its after (120) dies at the boundary, the step is the
    // bare single 300 -> line 2 at 1510. Without the law it would
    // be 1210 + 100 + 120 + 200 = 1630.
    let row = two_paragraph_row(cell_para("Compact", true), cell_para("Compact", true));
    assert_eq!(run_cell(row), vec![1210, 1510]);
}

#[test]
fn foreign_style_cell_paragraphs_keep_the_boundary_after() {
    // Different styles: the flag owns nothing, the after lives.
    let row = two_paragraph_row(cell_para("Compact", true), cell_para("Body", false));
    assert_eq!(run_cell(row), vec![1210, 1630]);
}

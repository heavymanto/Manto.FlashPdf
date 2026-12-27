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

//! L1 tests of the row height's trailing `spacing_after` in the
//! paginator (T31i-c-1, law L-CELL-AFTER - the layout twin of the
//! engine's `cell_height` fix; ratifica differita): a cell whose
//! blocks all place in a row fragment carries its LAST paragraph's
//! `w:spacing w:after` into the row height, so the NEXT row anchors
//! that much lower. The black-box evidence is the transition table
//! of the real 2608.30231v1 (the Compact style, before/after 36:
//! LibreOffice's 18.1 pt data-row pitch against our 15.6 - the
//! verbale `TMP\t31\t31i\verbale-t31ib.md`).
//!
//! RED stage: runtime - `place_row_lines` accumulates the row
//! height from the placed lines only; the trailing after never
//! lands (the next row anchors at the content bottom).

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, SectionFrame, TableCellFlow,
    TableFlow, TableRowFlow, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The trheight.rs frame: text area 1000..5000, one column from
/// x=1000, 6000 tw wide.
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

/// A=200, D=100, single=300.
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

fn cell_para_after(lines: usize, after: i32) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 240,
        contextual_spacing: false,
        style_id: None,
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: single(),
        spacing_before_tw: 0,
        spacing_after_tw: after,
        border_bottom: None,
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

fn row_after(after: i32) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para_after(1, after)],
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
fn the_next_row_anchors_below_the_trailing_after() {
    // Three rows: the first two carry after 200, the last 0. The
    // row-1 content bottom is 1310 (baseline 1210 + D 100); its
    // after 200 extends the row to 1510, so row 2's content top is
    // 1510 + bt 10 = 1520 and its baseline 1720; row 2's bottom
    // 1820 + after 200 = 2020, row 3's content top 2030, baseline
    // 2230.
    let pages = run(&doc(vec![table(vec![
        row_after(200),
        row_after(200),
        row_after(0),
    ])]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    let lines: Vec<i32> = placed
        .rows
        .iter()
        .flat_map(|r| r.lines.iter())
        .map(|l| l.baseline_tw)
        .collect();
    assert_eq!(
        lines,
        vec![1210, 1720, 2230],
        "each row's after pushes the next row's anchor down"
    );
}

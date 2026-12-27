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
//! T31i-c-2 (law L-EXACT-AFTER, verbale `TMP\l-ssim-007-082\verbale-passo0.md`,
//! probe after ereditato 2026-12-16): in a row declared `exact`, the
//! `w:spacing w:after` of the cell's last paragraph does NOT extend the
//! outgoing table boundary. LibreOffice drops it at the exit; the
//! declared box already reserves the whole row. The L4-082 real case
//! (Normal after 160 tw, `<w:p/>` cell in a 6400 tw exact row) pushes
//! the following heading +8 pt in our render. The T31i-c-1 law
//! (after in the row height) stays intact for auto rows.
//!
//! RED stage: runtime - the exit adds `trailing_after` (160) below the
//! exact box, so the trailing paragraph lands 160 tw lower than LO.

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use mantoconvert_units::Twips;
use shaping::{LineMetrics, LineRule};

fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 1000,
        text_bottom_tw: 12000,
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

fn single() -> LineRule {
    LineRule::Auto { line: 240 }
}

fn line(box_width_tw: i32, box_left_tw: i32) -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw,
        box_width_tw,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn cell_para(after: i32) -> CellParagraphFlow {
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
        lines: vec![line(5784, 108)],
    }
}

fn exact(val: i32) -> Option<TrHeight> {
    Some(TrHeight {
        val: Twips::new(val),
        rule: HeightRule::Exact,
    })
}

fn row(after: i32, tr_height: Option<TrHeight>) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para(after)],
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

fn table(row: TableRowFlow) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![6000],
        entry_bt_tw: row.border_top_tw,
        rows: vec![row],
        nested: None,
    }
}

fn trailing() -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: single(),
        keep_with_next: false,
        keep_lines: false,
        contextual_spacing: false,
        num_id: None,
        style_key: None,
        widow_control: true,
        border_bottom: None,
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        page_break_before: false,
        begins_with_page_break: false,
        lines: vec![line(6000, 1000)],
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
        notes: Notes::none(1),
        paragraphs: vec![trailing()],
        tables,
        blocks: vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

#[test]
fn exact_row_exit_ignores_the_cell_trailing_after() {
    // L4-082 shape: one exact 6400 row whose cell paragraph inherits
    // after 160 tw from Normal. The row box is 1000 top..., content top
    // 1010, box 6400 -> the row ends at 1010 + 6400 - 10 = 7400 + border
    // 10 = 7410 (the declared box, the after excluded). LibreOffice puts
    // the trailing paragraph's baseline at 7410 + A 200 = 7610; the
    // trailing after 160 must not add to it.
    let pages = run(&doc(vec![table(row(160, exact(6400)))]));
    assert_eq!(pages.len(), 1);
    assert_eq!(
        pages[0].lines[0].baseline_tw, 7610,
        "exact row: the cell's trailing after does not extend the exit"
    );
}

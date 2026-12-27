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
//! T31i-c-3 (law L-ATLEAST-AFTER, L4-107 tabella->STEP 2b, sonda
//! `TMP\l-ssim-018-107\sonda-l4`): in a row declared `atLeast` whose
//! box DOMINATES the content, the cell's trailing `w:spacing w:after`
//! already sits inside the declared box (the box is `max(content, H)`
//! and the after is part of the content it reserves). The exit must
//! not add it a second time. Measured against LibreOffice: with after
//! 200 and H 486 the STEP paragraph lands 10 pt lower than with after
//! 0 in our render, while LO lands at the same y in both.
//!
//! Arithmetic (hand-computed before the RED): table top 1000, row
//! border top bt 10 -> content top 1010. Box = bt 10 + max(content
//! 300 + after 200 = contents below H, H 1000) = 1000 -> the row box
//! ends 1010 + 1000 = 2010, plus the bottom border 10 = 2020. The
//! paragraph after the table is a single line with ascent A 200, so
//! its baseline is 2020 + 200 = 2220. The double-counted after would
//! read 2420.
//!
//! RED stage: runtime - the exit adds `trailing_after` (200) on top
//! of the atLeast box, so the paragraph baseline reads 2420.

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

fn atleast(val: i32) -> Option<TrHeight> {
    Some(TrHeight {
        val: Twips::new(val),
        rule: HeightRule::AtLeast,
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
fn atleast_box_that_dominates_absorbs_the_cell_trailing_after() {
    let pages = run(&doc(vec![table(row(200, atleast(1000)))]));
    assert_eq!(pages.len(), 1);
    assert_eq!(
        pages[0].lines[0].baseline_tw, 2220,
        "atLeast box that dominates: the cell's trailing after is already in the box"
    );
}
#[test]
fn atleast_box_below_the_content_keeps_the_cell_trailing_after() {
    // Control: H 100 is below the content (300 + after 200), so the box
    // is the content itself and the after sits below it - the exit keeps
    // it. Content top 1010; content 500 (300 + after 200) dominates H 100,
    // so the row box ends 1010 + 500 = 1510 with the after in it, plus the
    // bottom border 10 = 1520; baseline 1520 + A 200 = 1720.
    let pages = run(&doc(vec![table(row(200, atleast(100)))]));
    assert_eq!(pages[0].lines[0].baseline_tw, 1720);
}

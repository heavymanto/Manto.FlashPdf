// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TBLROW-112 (RED): a row whose `atLeast` height is smaller than the
//! footprint of a margin-relative anchor placed in one of its cells
//! grows to that footprint (the L4-112 probe: declared 844 tw, anchor
//! posOffsetV 46990 EMU + cy 903605 EMU = 1497 tw; the title below
//! sits at 716.34 pt only when the row measures 1497 tw).

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, SectionFrame, TableCellFlow,
    TableFlow, TableRowFlow, paginate,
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

fn anchored_row(tr_val: i32, footprint: Option<i32>) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![CellParagraphFlow {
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
                lines: vec![cell_line()],
            }],
            blocks: Vec::new(),
            v_align: VAlign::Top,
            vmerge_host: false,
            vmerge_rows: 0,
            blank: false,
            opens_blank: false,
        }],
        tr_height: Some(TrHeight {
            val: Twips::new(tr_val),
            rule: HeightRule::AtLeast,
        }),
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
        anchor_footprint_tw: footprint,
    }
}

fn document(tr_val: i32, footprint: Option<i32>) -> Document {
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
        tables: vec![TableFlow {
            floating_y_tw: None,
            top_float: None,
            section: 0,
            border_bottom_tw: 10,
            left_offset_tw: -108,
            grid: vec![6000],
            entry_bt_tw: 10,
            rows: vec![anchored_row(tr_val, footprint)],
            nested: None,
        }],
        blocks: vec![FlowBlock::Table(0)],
    }
}

fn first_row_height(tr_val: i32, footprint: Option<i32>) -> i32 {
    let pages = paginate(&document(tr_val, footprint)).expect("a valid document must paginate");
    pages[0].tables[0].rows[0].height_tw
}

#[test]
fn a_row_grows_to_a_margin_anchor_footprint_beyond_its_atleast_height() {
    // The footprint enters the same max as the declared height, inside
    // the same border-top wrap (own_bt 10): 10 + 1497.
    assert_eq!(first_row_height(844, Some(1497)), 1507);
}

#[test]
fn without_a_footprint_the_atleast_height_still_rules() {
    // 10 (own border top) + 844 (declared atLeast).
    assert_eq!(first_row_height(844, None), 854);
}

#[test]
fn a_footprint_below_the_atleast_height_changes_nothing() {
    assert_eq!(first_row_height(844, Some(500)), 854);
}

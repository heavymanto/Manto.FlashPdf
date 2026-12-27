// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of law L-EXIT-CELLS (lotto 27, G3 hunt L5-200-RHYTHM): the
//! plain table exit's bottom band seed reads the departing row's
//! CELLS' effective bottom sides - per column a declared side
//! verbatim (`nil` suppressing, a `single` replacing the table side
//! even when thinner), an absent side inheriting the table-side
//! boundary the row faces - never the unconditional aggregate
//! `TableRowFlow.border_bottom_tw` (the max of the table side and
//! the cells' direct bottoms, where a cell `nil` cannot suppress
//! the seed and a weaker cell side cannot replace it).
//!
//! The measured matrix (`TMP\g3\wt-l5rhythm27\probe_exit_band.txt`,
//! LO 26.8.3.1 headless dedicated profile, the zona1x fixture with
//! L5-200's row 1 verbatim, trHeight 783 atLeast):
//!
//! | case | table bottom | cell bottoms | LO band | pre-law MC |
//! |---|---|---|---|---|
//! | E1 | sz 8 | nil + nil | 0 | 20 tw (defect) |
//! | E2 | sz 8 | absent + absent | 20 tw | 20 tw |
//! | E3 | sz 8 | sz 16 + sz 16 | 40 tw | 40 tw |
//! | E4 | sz 8 | sz 4 + sz 4 | 10 tw | 20 tw (defect) |
//! | E5 | sz 8 | nil + absent | 20 tw | 20 tw |
//! | E6 | nil | nil + nil | 0 | 0 |
//!
//! The E4 razor: a declared cell side REPLACES the table side (LO
//! reserves sz/8 = 10 tw, not the max 20) - the exit mirrors the
//! L-ENTRY-BT reading at the opening (the p6c probe: cells sz 8
//! under a table-side sz 32 push 1 pt in LO). The real carrier is
//! L5-200 (`SAMPLES\DOCX-G3-CORPUS`, the lotto 25/22 verbali): all
//! three tables carry a table-side sz 8 bottom while every last-row
//! cell declares `<w:bottom w:val="nil"/>` - LO reserves 0, the
//! aggregate seed read 20 tw at each exit (+3.0 pt of the +3.15 pt
//! p1 flow drift; `mutate-run.txt`, the A5/C1/F1 mutations: LO never
//! moves on the table-side removal, MC moves -1.0 pt).
//!
//! The seats that KEEP the aggregate reading (pinned elsewhere, not
//! amended here): the row-box/fit arithmetic (T28k/T28c/T28u), the
//! float footprint band (`float_ink`, T28s-ter) and the float-open
//! boundary (`cells_bottom_tw`, L-FLOAT-Y-ENTRY - the vocabulary
//! this law reuses as its seed). The nested/host additions of the
//! exit pile keep the T22i/T28s-bis reading (declared lacuna: the
//! E-matrix measured only the departing row's own band).
//!
//! The fixture arithmetic is the exit_border.rs one: A=200, D=100,
//! single=300, bt=10, single-line cell baseline 1210, the exit
//! baseline = 1510 + the reserved band.

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, paginate,
};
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
        box_width_tw: 5784,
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

fn para(lines: usize) -> ParagraphFlow {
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
        lines: (0..lines)
            .map(|_| LineFlow {
                metrics: body(),
                box_left_tw: 108,
                box_width_tw: 5784,
                page_break_after: false,
                column_break_after: false,
                image_height_tw: None,
            })
            .collect(),
    }
}

/// One row whose CELLS' effective bottom band and the AGGREGATE
/// differ (the exposure shape: the cells declare, the table side
/// disagrees). `cells` is the law's seed; `agg` is the T28s-bis
/// aggregate the pre-law exit read.
fn row_split(cells: i32, agg: i32) -> TableRowFlow {
    TableRowFlow {
        cells: vec![plain_cell(1)],
        tr_height: None,
        tbl_header: false,
        cant_split: false,
        keep_with_next: false,
        border_top_tw: 10,
        cells_top_tw: 10,
        own_border_top_tw: 10,
        cells_own_top_tw: 10,
        border_bottom_tw: agg,
        cells_bottom_tw: cells,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
        anchor_footprint_tw: None,
    }
}

fn doc_split(cells: i32, agg: i32) -> Document {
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
        paragraphs: vec![para(1)],
        tables: vec![TableFlow {
            floating_y_tw: None,
            top_float: None,
            section: 0,
            border_bottom_tw: 0,
            left_offset_tw: -108,
            grid: vec![6000],
            entry_bt_tw: 10,
            rows: vec![row_split(cells, agg)],
            nested: None,
        }],
        blocks: vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    }
}

fn exit_baseline(cells: i32, agg: i32) -> i32 {
    let pages = paginate(&doc_split(cells, agg)).expect("a valid document must paginate");
    assert_eq!(pages.len(), 1);
    pages[0].lines[0].baseline_tw
}

#[test]
fn nil_cell_bottoms_suppress_the_table_side_at_exit() {
    // E1, the L5-200 carrier shape: every last-row cell declares
    // `nil` under a table-side sz 8 - the reserved band is 0 and the
    // exit anchors at the plain boundary (1510). Pre-law: the
    // aggregate seed reads 20 tw (1530).
    assert_eq!(exit_baseline(0, 20), 1510);
}

#[test]
fn a_weaker_declared_cell_bottom_replaces_the_table_side() {
    // E4: cells sz 4 under a table-side sz 8 - the declared side
    // REPLACES the table side (10 tw, not the max 20): exit 1520.
    // Pre-law: the aggregate seed reads 20 tw (1530).
    assert_eq!(exit_baseline(10, 20), 1520);
}

#[test]
fn an_absent_cell_bottom_inherits_the_table_side_at_exit() {
    // E2 control: absent cell bottoms inherit the table-side
    // boundary - the effective band equals the aggregate (20 tw),
    // the exit keeps the T28s-bis value.
    assert_eq!(exit_baseline(20, 20), 1530);
}

#[test]
fn a_nil_table_side_with_nil_cells_keeps_the_plain_exit() {
    // E6 control: everything suppressed - the plain boundary.
    assert_eq!(exit_baseline(0, 0), 1510);
}

#[test]
fn a_stronger_declared_cell_bottom_matches_the_aggregate() {
    // E3 control: cells sz 16 over a table-side sz 8 - the effective
    // max equals the aggregate (40 tw); the exit keeps 1550.
    assert_eq!(exit_baseline(40, 40), 1550);
}

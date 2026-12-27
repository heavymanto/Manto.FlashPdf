// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the departing row's bottom band in the paginator's
//! table exit (task T28s-bis stadio 2b, I-06 amendment - ratifica
//! differita alla revisione di serie). The law: the paragraph
//! following a table reserves the departing row's effective bottom
//! band INSTEAD of the departing table's table-level bottom - the
//! ancestors of a nested departure keep their table-level pile
//! (declared, zero instances). Measured by the T28s-bis probe
//! `exit-borders.txt`: flipping the last row's cell bottoms
//! sz 4 -> 8 moves the following paragraph by the full 10 tw; the
//! real REN3 outer (table `none` + cell sz 4) reserved 10 tw less
//! than the golden master.
//!
//! G3 errata (law L-EXIT-CELLS, lotto 27 - `exit_cells_band.rs`):
//! the SEED of that band reads the departing row's cells' effective
//! bottoms (`cells_bottom_tw`), not this aggregate - the fixtures
//! here set the two equal so every value below is unchanged (the
//! exposure shape, a cell `nil` or weaker `single` under a thicker
//! table side, belongs to the amending suite).
//!
//! The fixture arithmetic is the tables.rs one: A=200, D=100,
//! single=300, bt=10, single-line baseline 1210, content top 1010.
//!
//! RED stage: compile-time - `TableRowFlow.border_bottom_tw` does
//! not exist; the law test then fails at runtime (the exit reads
//! the table-level band).

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, PageTableRow, ParagraphFlow,
    SectionFrame, TableCellFlow, TableFlow, TableRowFlow, paginate,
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

/// One row with the given bottom band.
fn row(band: i32) -> TableRowFlow {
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
        border_bottom_tw: band,
        cells_bottom_tw: band,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
        anchor_footprint_tw: None,
    }
}

fn table(band: i32) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 0,
        left_offset_tw: -108,
        grid: vec![6000],
        // L-ENTRY-BT flip: the single row's bt (a construction, so
        // the derived form cannot clone it).
        entry_bt_tw: row(band).border_top_tw,
        rows: vec![row(band)],
        nested: None,
    }
}

fn doc(band: i32) -> Document {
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
        tables: vec![table(band)],
        blocks: vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

fn cell_baselines(placed: &PageTableRow) -> Vec<i32> {
    placed.lines.iter().map(|line| line.baseline_tw).collect()
}

#[test]
fn the_exit_reserves_the_departing_rows_bottom_band() {
    // The table's cell line anchors at 1210; the following
    // paragraph's exit = boundary(D 100 + A 200) + the row's band
    // (10) -> 1520. The table-level band of this fixture is 0, so
    // the pre-fix exit reads 1510 - the REN3 outer defect.
    let pages = run(&doc(10));
    assert_eq!(pages.len(), 1);
    let table = &pages[0].tables[0];
    assert_eq!(cell_baselines(&table.rows[0]), vec![1210]);
    assert_eq!(pages[0].lines[0].baseline_tw, 1520);
}

#[test]
fn the_exit_band_scales() {
    // Band 20 -> 1530 (the sz-8 probe: the full width).
    let pages = run(&doc(20));
    assert_eq!(pages[0].lines[0].baseline_tw, 1530);
}

#[test]
fn a_zero_band_keeps_the_historical_exit() {
    // Band 0 (the corpus shape: no cell borders, table side read
    // by the row aggregate as the table-level value) - pin.
    let pages = run(&doc(0));
    assert_eq!(pages[0].lines[0].baseline_tw, 1510);
}

/// One host row (band 0) whose second cell hosts a shallow nested
/// table (one row, band 10): the host's own paragraph is the
/// deepest line, so the departing unit is the HOST's row - and the
/// exit pile must still carry the hosted nested table's last-row
/// band (the REN3 outer shape: own band 0 + nested 10, the
/// measured -9.7 tw real deficit).
fn nested_host_doc() -> Document {
    let nested = TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 0,
        left_offset_tw: -108,
        grid: vec![2000],
        // L-ENTRY-BT flip: the single nested row's bt 10 (an inline
        // construction, so the derived form cannot clone it).
        entry_bt_tw: 10,
        rows: vec![TableRowFlow {
            cells: vec![TableCellFlow {
                paragraphs: vec![CellParagraphFlow {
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
                    lines: vec![cell_line()],
                }],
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
        }],
        nested: Some(layout::NestedGeometry {
            left_rel_tw: 108,
            clip_rel_tw: 2108,
        }),
    };
    // The host: two cells - the first a deep own paragraph, the
    // second hosting the nested table above.
    let host_cell_own = plain_cell(2);
    let host_cell_nested = TableCellFlow {
        paragraphs: Vec::new(),
        blocks: vec![layout::CellBlock::Table(1)],
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    };
    let host = TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 0,
        left_offset_tw: -108,
        grid: vec![3000, 3000],
        // L-ENTRY-BT flip: the single row's bt 10 (the `rows` expr
        // moves the host cells, so the derived form cannot clone it).
        entry_bt_tw: 10,
        rows: vec![TableRowFlow {
            cells: vec![host_cell_own, host_cell_nested],
            tr_height: None,
            tbl_header: false,
            cant_split: false,
            keep_with_next: false,
            border_top_tw: 10,
            cells_top_tw: 10,
            own_border_top_tw: 10,
            cells_own_top_tw: 10,
            border_bottom_tw: 0,
            cells_bottom_tw: 0,
            margin_top_tw: 0,
            margin_bottom_tw: 0,
            has_empty_cell: false,
            anchor_footprint_tw: None,
        }],
        nested: None,
    };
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
        tables: vec![host, nested],
        blocks: vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    }
}

#[test]
fn the_exit_pile_carries_the_hosted_nested_bands() {
    // The host's own second line (baseline 1510) is the deepest
    // unit; the exit = boundary(300) + own band (0) + the hosted
    // nested table's last-row band (10) -> 1820. The bare reading
    // (own band only) gives 1810 - the REN3 defect.
    let pages = run(&nested_host_doc());
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].lines[0].baseline_tw, 1820);
}

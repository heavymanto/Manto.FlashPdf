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

//! L1 suite of the header-row repetition in the paginator (task T28c,
//! campaign DOCK-ADV, I-06 amendment - ratifica differita alla
//! revisione di serie). The laws come from the T28c passo 0
//! black-box probes on the golden master
//! (`TMP\t28\t28c\passo0\verbale-passo0.md`), in the tables.rs
//! fixture arithmetic (A=200, D=100, single=300, bt=10, natural
//! single-line row 310 tw, 12 rows per 1000..5000 page):
//!
//! - **L5**: the maximal run of consecutive `tblHeader` rows starting
//!   at row 0 of a top-level table repeats at the top of every
//!   continuation page of the table's stint, anchored at the page's
//!   table top with identical internal geometry; the body continues
//!   below the repeated run's content bottom (probes hdr, hdrmulti,
//!   atlfit);
//! - **L6**: a `tblHeader` row outside the leading run never repeats
//!   (probes hdrmid, hdrrun).
//!
//! RED stage: runtime - the `TableRowFlow.tbl_header` vocabulary
//! exists but the paginator ignores it.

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

/// One single-line row; `header` marks `tblHeader`.
fn row(header: bool) -> TableRowFlow {
    TableRowFlow {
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
        tbl_header: header,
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

/// A header row with an exact declared height (the REN3 shape:
/// header run with `exact 284`).
fn exact_header(val: i32) -> TableRowFlow {
    TableRowFlow {
        tr_height: Some(TrHeight {
            val: Twips::new(val),
            rule: HeightRule::Exact,
        }),
        ..row(true)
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
fn header_row_repeats_on_the_continuation_page() {
    // Law L5: 25 rows (header + 24 body): page 1 carries rows 0..11;
    // page 2 re-opens with the HEADER at the page's table top (row 0,
    // top 1000) and the body continues below it (row 12 at 1310);
    // page 3 repeats the header again.
    let rows: Vec<TableRowFlow> = std::iter::once(row(true))
        .chain((0..24).map(|_| row(false)))
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 3);
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 0, "the header repeats");
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(second.rows[0].height_tw, 310);
    assert!(!second.rows[0].continuation);
    assert_eq!(second.rows[1].row, 12, "the body continues after it");
    assert_eq!(second.rows[1].top_tw, 1310);
    assert_eq!(pages[2].tables[0].rows[0].row, 0);
}

#[test]
fn nonleading_header_row_does_not_repeat() {
    // Law L6: the flag on row 1 (row 0 is a normal row) is outside
    // the leading run - page 2 continues with the pending body row
    // only (probe hdrmid).
    let rows: Vec<TableRowFlow> = vec![row(false), row(true)]
        .into_iter()
        .chain((0..24).map(|_| row(false)))
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 3);
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 12, "no header repeats");
    assert_eq!(second.rows[0].top_tw, 1000);
    assert!(second.rows.iter().all(|r| r.row != 0 && r.row != 1));
}

#[test]
fn leading_run_repeats_whole() {
    // Law L5: rows 0,1,2 all carry the flag - the whole run repeats
    // on page 2 (probe hdrmulti) and the body starts below it.
    let rows: Vec<TableRowFlow> = (0..3)
        .map(|_| row(true))
        .chain((0..24).map(|_| row(false)))
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 0);
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(second.rows[1].row, 1);
    assert_eq!(second.rows[1].top_tw, 1310);
    assert_eq!(second.rows[2].row, 2);
    assert_eq!(second.rows[2].top_tw, 1620);
    assert_eq!(second.rows[3].row, 12, "the body continues below the run");
    assert_eq!(second.rows[3].top_tw, 1930);
    let third = &pages[2].tables[0];
    assert_eq!(third.rows[0].row, 0);
    assert_eq!(third.rows[1].row, 1);
    assert_eq!(third.rows[2].row, 2);
}

#[test]
fn interrupted_run_repeats_only_the_leading_part() {
    // Law L6: rows 0,1 header, row 2 normal, row 3 header - only the
    // maximal LEADING run repeats (probe hdrrun: H3 stays out).
    let rows: Vec<TableRowFlow> = vec![row(true), row(true), row(false), row(true)]
        .into_iter()
        .chain((0..24).map(|_| row(false)))
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 0);
    assert_eq!(second.rows[1].row, 1);
    assert_eq!(second.rows[2].row, 12, "row 3 never repeats");
    assert_eq!(second.rows[2].top_tw, 1620);
    assert!(
        !second.rows.iter().any(|r| r.row == 3),
        "the interrupted header row stays out of the repetition"
    );
}

#[test]
fn all_header_rows_run_is_inert() {
    // Law L5 edge (probe allhdr): when the leading run covers the
    // WHOLE table, the repetition never fires - a table made only
    // of header rows continues plainly on the next page (the
    // golden master starts page 2 with R49, no repeated row). The
    // REN3 shape: the 14-row table carries 14/14 header flags.
    let rows: Vec<TableRowFlow> = (0..25).map(|_| row(true)).collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 3);
    let second = &pages[1].tables[0];
    assert_eq!(
        second.rows[0].row, 12,
        "the continuation page starts with the pending row, nothing repeats"
    );
    assert_eq!(second.rows[0].top_tw, 1000);
    let placed: Vec<usize> = second.rows.iter().map(|r| r.row).collect();
    let mut distinct = placed.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(placed, distinct, "no row may appear twice on the same page");
    assert!(
        (12..24).all(|r| placed.contains(&r)),
        "the page carries the pending body rows 12..23: {placed:?}"
    );
    assert!(
        !placed.contains(&0),
        "row 0 belongs to page 1 only - the whole-table run is inert"
    );
}

#[test]
fn repeated_header_carries_its_declared_height() {
    // Laws L5 + L3: the REN3 shape - a header row with `exact 284`
    // (284 tw box, e 1284): page 2 repeats it with the same height
    // and the body continues at 1284.
    let rows: Vec<TableRowFlow> = std::iter::once(exact_header(284))
        .chain((0..24).map(|_| row(false)))
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 0);
    assert_eq!(
        second.rows[0].height_tw, 284,
        "the repetition keeps the law L3 box"
    );
    assert_eq!(second.rows[1].row, 12);
    assert_eq!(second.rows[1].top_tw, 1284);
}

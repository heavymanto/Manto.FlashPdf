// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the header-keep law (task T28u, campaign DOCK-ADV,
//! I-06 amendment - ratifica differita alla revisione di serie).
//!
//! Law L-B (measured black-box on the golden master, REN3 p1/p2:
//! the TASSI table - 3 rows, all `tblHeader`, `trHeight 300
//! atLeast` - opens at the p1 bottom, its first two rows fit, the
//! data row does not: the reference moves the WHOLE table to p2
//! (header rows never stay alone at a page bottom), while the
//! 14-row all-header RIEPILOGO splits plainly - `TMP\t28\t28u\`):
//! every `tblHeader` row keeps with the row after it. When a row
//! fails to fit and every row of the table placed on the page sits
//! inside the leading `tblHeader` run, the table start moves to
//! the next page - UNLESS the table opened at the page's top
//! already (the move would make no progress: the plain split of
//! the T28c `allhdr` probe and of the 14-row RIEPILOGO).
//!
//! Fixture arithmetic (the tblheader.rs convention): A=200, D=100,
//! single=300, rows 310 tw, page 1000..5000, 12 rows per page.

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

fn body_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 0,
        box_width_tw: 6000,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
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
        lines: (0..lines).map(|_| body_line()).collect(),
    }
}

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
                lines: vec![LineFlow {
                    metrics: body(),
                    box_left_tw: 108,
                    box_width_tw: 2784,
                    page_break_after: false,
                    column_break_after: false,
                    image_height_tw: None,
                }],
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

/// The REN3 TASSI shape: a header row with `trHeight 300 atLeast`.
fn atl_header(val: i32) -> TableRowFlow {
    TableRowFlow {
        tr_height: Some(TrHeight {
            val: Twips::new(val),
            rule: HeightRule::AtLeast,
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

fn doc(tables: Vec<TableFlow>, paras: Vec<ParagraphFlow>) -> Document {
    let mut blocks = Vec::new();
    for i in 0..paras.len() {
        blocks.push(FlowBlock::Paragraph(i));
    }
    for i in 0..tables.len() {
        blocks.push(FlowBlock::Table(i));
    }
    let n = paras.len();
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
        notes: Notes::none(n),
        paragraphs: paras,
        tables,
        blocks,
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

#[test]
fn header_rows_never_stay_alone_at_the_page_bottom() {
    // 11 body lines (bottom 4300) + [hdr, hdr, body x4]: rows 0,1
    // fit (4300..4920), row 2 does not (4920+310 > 5000) - the law
    // moves the whole table start to page 2.
    let rows = vec![row(true), row(true)]
        .into_iter()
        .chain((0..4).map(|_| row(false)))
        .collect();
    let pages = run(&doc(vec![table(rows)], vec![para(11)]));
    assert_eq!(pages.len(), 2, "the table restarts on page 2");
    assert!(
        pages[0].tables.is_empty(),
        "page 1 keeps no header row alone: {:?}",
        pages[0].tables
    );
    let second = &pages[1].tables[0];
    assert_eq!(second.rows.len(), 6, "all six rows place on page 2");
    assert_eq!(second.rows[0].row, 0);
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(second.rows[5].row, 5);
}

#[test]
fn the_ren3_tassi_shape_moves_whole() {
    // The real shape: THREE rows all flagged `tblHeader`, the last
    // one the data row, `trHeight 300 atLeast`. Rows 0,1 fit at the
    // page bottom, row 2's declared box does not - the whole table
    // moves (LO renders TASSI APPLICATI + column header + data on
    // page 2, `TMP\t28\t28u\band-diff.txt`).
    let rows: Vec<TableRowFlow> = (0..3).map(|_| atl_header(300)).collect();
    let pages = run(&doc(vec![table(rows)], vec![para(11)]));
    assert_eq!(pages.len(), 2);
    assert!(
        pages[0].tables.is_empty(),
        "the header run never stays alone: {:?}",
        pages[0].tables
    );
    let second = &pages[1].tables[0];
    assert_eq!(second.rows.len(), 3, "all three rows on page 2");
    assert_eq!(second.rows[0].row, 0);
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(second.rows[2].row, 2);
}

#[test]
fn a_body_row_below_the_header_keeps_the_split() {
    // Pin: 10 body lines (bottom 4000) let rows 0,1,2 place - the
    // header has its body row, row 3 fails, the split stays: no
    // retraction, page 2 re-opens with the repeated run.
    let rows = vec![row(true), row(true)]
        .into_iter()
        .chain((0..4).map(|_| row(false)))
        .collect();
    let pages = run(&doc(vec![table(rows)], vec![para(10)]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0];
    assert_eq!(
        first.rows.iter().map(|r| r.row).collect::<Vec<_>>(),
        vec![0, 1, 2],
        "the header plus one body row stay on page 1"
    );
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 0, "the run repeats on page 2");
    assert!(second.rows.iter().any(|r| r.row == 3));
}

#[test]
fn a_table_opening_at_the_page_top_splits_plainly() {
    // Pin (the progress rule): a table alone on the page opens at
    // the area top - moving it to the next page would place the
    // same rows, so the header run splits plainly (the T28c allhdr
    // probe and the 14-row RIEPILOGO).
    let rows = vec![row(true), row(true)]
        .into_iter()
        .chain((0..22).map(|_| row(false)))
        .collect();
    let pages = run(&doc(vec![table(rows)], Vec::new()));
    assert!(pages.len() >= 2);
    let first = &pages[0].tables[0];
    assert_eq!(first.rows[0].row, 0, "the table opens on page 1");
    assert_eq!(first.rows.len(), 12, "twelve rows fit the page");
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 0, "the run repeats on page 2");
    assert!(second.rows.iter().any(|r| r.row == 12));
}

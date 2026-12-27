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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the table threading through columns (ADV1, papers of
//! 26-27 Nov 2026). The T22a declared degradation pinned every table
//! of a multi-column section to the column-1 origin - on the
//! scientific papers (pandoc wraps whole TikZ figures in one-cell
//! tables) that EMPTIES the right column of the page and doubles the
//! page count (2608.31041v1: 30 pages vs LibreOffice's 19).
//!
//! The measured law (`TMP\adv1\passo0\lo_thread_law.py`, LO render of
//! the real paper): the table threads through the section's columns
//! like the paragraphs - LibreOffice continues the cell text from
//! column 1 straight into column 2 on the SAME page, the
//! continuation re-anchoring at the column top; the flow after the
//! table continues in the current column.
//!
//! Frame: text area 1000..5000, two columns of 2940 tw (gap 120).
//! Rows: border 10, one cell line A=200/D=100 single 300 - row
//! height 310. Twelve rows fit a column (row 11 top 4410, bottom
//! 4720; row 12 would top 4720 and bottom 5030 > 5000).

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, Page, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use shaping::{LineMetrics, LineRule};

fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 2940,
        column_count: 2,
        column_gap_tw: 120,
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

fn text_row() -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para(1)],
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

fn table(rows: usize) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![3000, 3000],
        // L-ENTRY-BT flip: every text row carries bt 10.
        entry_bt_tw: 10,
        rows: (0..rows).map(|_| text_row()).collect(),
        nested: None,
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
        widow_control: false,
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
                box_left_tw: 0,
                box_width_tw: 2940,
                page_break_after: false,
                column_break_after: false,
                image_height_tw: None,
            })
            .collect(),
    }
}

fn doc(paragraphs: Vec<ParagraphFlow>, tables: Vec<TableFlow>, blocks: Vec<FlowBlock>) -> Document {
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
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables,
        blocks,
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

#[test]
fn table_threads_through_the_columns() {
    // Fifteen rows: rows 0..11 fill column 1 (tops 1000..4410), row
    // 12 does not fit and CONTINUES AT THE COLUMN-2 TOP (b = 1000,
    // the continuation flag set) with rows 13 and 14 below it. One
    // page, two table fragments - the column-2 stint opens its own
    // entry (a different left), the flow after the table continues
    // in column 2 below the table.
    let pages = run(&doc(
        vec![para(1)],
        vec![table(15)],
        vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    ));
    assert_eq!(pages.len(), 1, "the table threads: no second page");
    let page = &pages[0];
    assert_eq!(page.tables.len(), 2, "one stint per column");
    let col1 = &page.tables[0];
    let col2 = &page.tables[1];
    assert_eq!(col1.left_tw, 892, "column-1 left: 1000 - 108");
    assert_eq!(col1.rows.len(), 12);
    assert_eq!(col1.rows[0].top_tw, 1000);
    assert_eq!(col1.rows[11].top_tw, 4410);
    assert!(!col1.rows[0].continuation);
    assert_eq!(col2.left_tw, 3952, "column-2 left: 1000 + 2940 + 120 - 108");
    assert_eq!(col2.rows.len(), 3);
    assert_eq!(col2.rows[0].row, 12, "row 12 re-opens in column 2");
    assert_eq!(
        col2.rows[0].top_tw, 1000,
        "the continuation anchors at the column top"
    );
    assert!(col2.rows[0].continuation);
    assert_eq!(col2.rows[2].row, 14);
    // The cell line boxes sit inside their own column.
    assert_eq!(col1.rows[0].lines[0].box_tw.x0_tw, 1000);
    assert_eq!(col2.rows[0].lines[0].box_tw.x0_tw, 4060);
    // The paragraph after the table continues in column 2: the
    // departing line of row 14 sits at baseline 1830 (1620 + bt 10
    // + A 200); the exit step adds D 100 + A 200 + extra 0 + the
    // border pile 10 - 1830 + 310 = 2140.
    let after = &page.lines[0];
    assert_eq!(after.paragraph, 0);
    assert_eq!(after.baseline_tw, 2140);
    assert_eq!(after.box_tw.x0_tw, 4060, "the flow continues in column 2");
}

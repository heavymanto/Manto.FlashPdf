// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3.
//
// There is NO WARRANTY, to the extent permitted by law; see the GNU
// Affero General Public License for more details.
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! L-PAGINE-DRIFT (L6-242, golden `TMP\g3\refs-g3-all`): a PAGE-anchored
//! top-level floating table that does NOT spill keeps the flow of the
//! paragraph after it at the natural position. The golden renders the
//! caption "Table S1." at y 56.9 above the table (header at 105.8): the
//! L-TFPUSH barrier, measured on paragraph-anchored floats, must not
//! reach page-anchored ones.

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, TopFloat, paginate,
};
use shaping::{LineMetrics, LineRule};

fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 1000,
        text_bottom_tw: 5040,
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
        box_width_tw: 5784,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn cell_para() -> CellParagraphFlow {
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
        lines: vec![cell_line()],
    }
}

fn row() -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para()],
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

fn table(rows: usize, float: TopFloat) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: Some(float),
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![6000],
        entry_bt_tw: 10,
        rows: (0..rows).map(|_| row()).collect(),
        nested: None,
    }
}

fn flow_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 0,
        box_width_tw: 5784,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn flow_para() -> ParagraphFlow {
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
        lines: vec![flow_line()],
        page_break_before: false,
        begins_with_page_break: false,
    }
}

/// The L6-242 shape: the table block first, then the caption paragraph.
/// `float_push` marks the caption exactly as the engine does for any
/// top-level float today (compose.rs marks the first content paragraph
/// after a floating table, without looking at `vertAnchor`).
fn doc(t: TableFlow) -> Document {
    Document {
        float_push: vec![1],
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
        notes: Notes::none(2),
        paragraphs: vec![flow_para(), flow_para()],
        tables: vec![t],
        blocks: vec![
            FlowBlock::Table(0),
            FlowBlock::Paragraph(0),
            FlowBlock::Paragraph(1),
        ],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

fn line_top(page: &layout::Page, paragraph: usize) -> i32 {
    page.lines
        .iter()
        .find(|l| l.paragraph == paragraph)
        .unwrap_or_else(|| panic!("paragraph {paragraph} places a line on the page"))
        .box_tw
        .y0_tw
}

fn float(y_tw: i32, page_h: i32) -> TopFloat {
    TopFloat {
        x_tw: 0,
        y_tw,
        x_page: true,
        y_page: true,
        page_height_tw: page_h,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    }
}

/// Golden L6-242: four rows never spill; the float at tblpY 2000 on a
/// 7000 page. The caption stays at the natural page-top position, above
/// the float's top edge (2000), not below its exit.
#[test]
fn page_anchored_float_does_not_push_the_following_paragraph() {
    let float = TopFloat {
        x_page: false,
        ..float(2000, 7000)
    };
    let pages = run(&doc(table(4, float)));
    assert_eq!(pages.len(), 1, "four rows never spill");
    let caption_top = line_top(&pages[0], 1);
    assert!(
        caption_top < 2000,
        "the caption stays above the page-anchored float (golden L6-242): {caption_top}"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-EXIT-TOPBORDER, L4-079 SSIM 0,863 - the table-exit
//! boundary above a bordered paragraph): the paragraph that follows
//! a table reserves its own top border above its line, exactly as
//! the paragraph-to-paragraph boundary already does (L-BORDERTOP).
//! The measured law on LibreOffice (probe matrix `TMP\diag-131\probe`
//! and `probe2`, pypdf baseline channel): the top term is
//! `space_pt + width_eighths/8` for a single border (sz4/space4 =
//! 4,5 pt) and `space_pt + 3*width_eighths/8` for a double border
//! (sz4/space4 = 5,5 pt, sz8/space4 = 7,0 pt, sz4/space1 = 2,5 pt).
//! The double factor is the only place the paragraph-to-paragraph
//! law also changes; the table exit adds nothing today (the whole
//! 4,5/5,5 pt gap of the L4-079 page 4 divergence).
//!
//! RED stage: the table exit ignores `border_top` (assertion fails,
//! 4,5 pt short) and the double factor is absent from `border_top_tw`
//! (assertion fails, 1 tw short on sz4 and 2 tw on sz8 after the exit
//! is fixed). Fast lane.

use docx_model::{BorderBottom, BorderStyle};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, ParagraphFlow, SectionFrame,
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
        box_width_tw: 5784,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn cell_para() -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 0,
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
    }
}

fn row() -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para()],
            blocks: Vec::new(),
            v_align: docx_model::VAlign::Top,
            vmerge_host: false,
            vmerge_rows: 0,
            blank: false,
            opens_blank: false,
        }],
        tr_height: None,
        tbl_header: false,
        cant_split: false,
        keep_with_next: false,
        border_top_tw: 0,
        cells_top_tw: 0,
        own_border_top_tw: 0,
        cells_own_top_tw: 0,
        border_bottom_tw: 0,
        cells_bottom_tw: 0,
        anchor_footprint_tw: None,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
    }
}

fn table() -> TableFlow {
    let r = row();
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 0,
        left_offset_tw: 0,
        grid: vec![6000],
        entry_bt_tw: 0,
        rows: vec![r],
        nested: None,
    }
}

fn para(border_top: Option<BorderBottom>) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: LineRule::Auto { line: 240 },
        keep_with_next: false,
        keep_lines: false,
        contextual_spacing: false,
        num_id: None,
        style_key: None,
        widow_control: true,
        border_bottom: None,
        border_top,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        page_break_before: false,
        begins_with_page_break: false,
        lines: vec![cell_line()],
    }
}

fn top(style: BorderStyle, width_eighths: u8, space_pt: u8) -> BorderBottom {
    BorderBottom {
        style,
        width_eighths,
        space_pt,
        color: None,
    }
}

fn baseline_after_table(border_top: Option<BorderBottom>) -> i32 {
    let document = Document {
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
        paragraphs: vec![para(border_top)],
        tables: vec![table()],
        blocks: vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    };
    let pages = paginate(&document).expect("a valid document must paginate");
    pages[0].lines[0].baseline_tw
}

#[test]
fn the_exit_reserves_a_single_top_border_above_the_arriving_paragraph() {
    // Bare exit: table row baseline 1210 (border 0, content top 1000,
    // A 200), the exit adds D 100 + A 200 of the arriving line - the
    // reference without a border sits at 1210 + 100 + 200 = 1510 -
    // the single sz4/space4 top adds 90 tw (4,5 pt) above the line.
    let plain = baseline_after_table(None);
    let bordered = baseline_after_table(Some(top(BorderStyle::Single, 4, 4)));
    assert_eq!(
        bordered - plain,
        90,
        "law L-EXIT-TOPBORDER: single sz4/space4 = 4,5 pt = 90 tw above \
         the arriving line, the table exit reserves it like the \
         paragraph boundary does (L-BORDERTOP)"
    );
}

#[test]
fn the_exit_reserves_a_double_top_border_with_three_eighths_of_the_width() {
    // LibreOffice: double sz4/space4 = 5,5 pt = 110 tw, double
    // sz8/space4 = 7,0 pt = 140 tw. The double term is space +
    // 3*sz/8 pt, not space + sz/8.
    let plain = baseline_after_table(None);
    let double4 = baseline_after_table(Some(top(BorderStyle::Double, 4, 4)));
    let double8 = baseline_after_table(Some(top(BorderStyle::Double, 8, 4)));
    assert_eq!(double4 - plain, 110, "double sz4/space4 = 5,5 pt");
    assert_eq!(double8 - plain, 140, "double sz8/space4 = 7,0 pt");
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-EXIT-bis, `TMP\g3\exitbis\verbale-passo0.md` - the
//! L2-060 regression): the table exit anchors the next paragraph
//! BELOW the departing row's trailing lead, and the lead scales on
//! the DOCUMENT-DEFAULT single (`TableFlow::exit_single_tw`), not on
//! the cell font and not flat.
//!
//! The probe matrix (baseline channel, `probe2..8`): LibreOffice's
//! exit keeps `trunc((N - 240)/240 * S)` where S = 12.60 pt at an
//! 11 pt document default and 25.25 pt at 22 pt - INDEPENDENT of the
//! cell font and size (Arial 10/11/22, TNR 12, Calibri 11 all give
//! the same S), of the mark, of the arriving paragraph, of every
//! border/margin/rule mutation; only the docDefaults latin SIZE
//! moves it (doc G doubles it, doc Q/P isolate sz from szCs). The
//! standard-metrics reading: S = 2355/2048 em x the default size
//! (253 tw at 11 pt, LO's own value 1 tw below its quantization).
//!
//! The L2-060 regression (226 words moved, -1.95 pt from the first
//! table exit): the cell paragraphs inherit `auto 276` from Normal -
//! the exit under-reserved the whole lead (the faithful replica
//! `exitFAITH` measures LO 31.05 pt vs our 29.15 pt = -38 tw). The
//! L-CELL-EXIT-LEAD reading "the exit adds ZERO rule lead" is the
//! defect: the row keeps carrying the lead, the exit must carry it
//! TOO (once - the T28p box slack subtracts it, see the GREEN).
//!
//! The original `(N - 240)/20` flat calibration was an artifact of
//! the L2-047 bisection: the golden's real F: row measures
//! baseline->border 15.45 pt = D 2.60 + lead 12.60 + band (the
//! "+12.0 exact" came from the trHeight-288-lifted mutant baseline;
//! `golden047.py`). At the hermetic convention
//! `exit_single_tw: 240` the S formula degenerates to the flat
//! arithmetic, so the existing row pins keep their values.

use docx_model::VAlign;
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

/// A=200, D=100, single=300 (the exit_border.rs body).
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

fn cell_para(lines: usize, rule: LineRule, lead: i32) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: lead,
        contextual_spacing: false,
        style_id: None,
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: rule,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

fn row(rule: LineRule, lead: i32) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para(1, rule, lead)],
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

fn table(rule: LineRule, lead: i32) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![6000],
        // L-ENTRY-BT flip: the single row's bt (the `rows` expr is a
        // construction, so the derived form cannot clone it).
        entry_bt_tw: row(rule, lead).border_top_tw,
        rows: vec![row(rule, lead)],
        nested: None,
    }
}

fn para() -> ParagraphFlow {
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
        lines: vec![cell_line()],
    }
}

fn doc(rule: LineRule, lead: i32) -> Document {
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
        paragraphs: vec![para()],
        tables: vec![table(rule, lead)],
        blocks: vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

#[test]
fn the_table_exit_carries_the_last_row_trailing_lead() {
    // The L2-060 shape: a one-row table whose cell paragraph carries
    // `auto 276` (inherited from Normal on the real document), the
    // document default single 252 tw (an 11 pt default). The row
    // anchors at the area top: border 10, content top 1010,
    // baseline 1210. The exit step is the natural boundary (D 100 +
    // A 200) plus the departing row's band 10 plus the TRAILING LEAD
    // `trunc((276 - 240)/240 * 252)` = 37: the paragraph after the
    // table lands at 1210 + 310 + 37 = 1557. The pre-law exit
    // carried zero lead (1520) - the whole L2-060 regression (-38 tw
    // on the faithful replica, -1.95 pt on the real document).
    let pages = run(&doc(LineRule::Auto { line: 276 }, 252));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(
        pages[0].lines[0].baseline_tw, 1557,
        "the exit anchors below the last row's trailing lead: \
          trunc((276-240)/240*252) = 37 tw (L-EXIT-bis, L2-060)"
    );
}

#[test]
fn the_trailing_lead_scales_with_the_document_default_single() {
    // The formula discriminator (the probe matrix: only the
    // document-default SIZE moves the lead - every font, mark,
    // border, margin and rule mutation is inert). `auto 480` at
    // exit_single_tw 240 (the degenerate flat value the hermetic
    // park declares) carries 240 tw; the same rule at 480 carries
    // 480 tw - the flat law cannot distinguish the two documents.
    // Row heights: 10 + 200 + 100 + lead; exits: 1210 + 310 + lead.
    let flat = run(&doc(LineRule::Auto { line: 480 }, 240));
    assert_eq!(flat[0].tables[0].rows[0].height_tw, 550);
    assert_eq!(
        flat[0].lines[0].baseline_tw, 1760,
        "exit_single_tw 240: lead = trunc(240/240*240) = 240"
    );
    let scaled = run(&doc(LineRule::Auto { line: 480 }, 480));
    assert_eq!(scaled[0].tables[0].rows[0].height_tw, 790);
    assert_eq!(
        scaled[0].lines[0].baseline_tw, 2000,
        "exit_single_tw 480: lead = trunc(240/240*480) = 480 - the \
          lead scales on the document default, not on the cell font"
    );
}

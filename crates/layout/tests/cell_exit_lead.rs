// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-CELL-EXIT-LEAD, `TMP\g3\diag-c2\verbale.md` section
//! 2.5 - the supplementary-tables cluster): the LAST row of a table
//! whose cell paragraph declares `w:line=N auto` (N > 240) carries
//! only `(N - 240)/20` pt of trailing lead below the ink (NOT the
//! full font-proportional rule extra - that is the INTERIOR pitch
//! law, L-LINEXIT-CELL), and the table exit adds ZERO rule lead:
//! the paragraph after the table anchors at the natural boundary
//! only.
//!
//! The bisection (L2-047, the F: row `trHeight 288 atLeast`,
//! `line 480 auto`, probes `probe_exitgap` / `probe_lastrow` /
//! `lastrow_h`): LibreOffice grows the last row 26.9 pt against
//! 14.9 pt at single - exactly `+12.0 = (480 - 240)/20` - and the
//! caption after the table sits at `row_bottom + 0.7` pt, while we
//! measured `+13.9`: the full extra inside the row PLUS the exit
//! boundary's extra (the double count). The v-line240 mutant (only
//! the last row's cell paragraph dropped to 240) closes the whole
//! document gap to -0.4 pt; trHeight, vAlign and tcMar are
//! innocent; the empty paragraph after the table is equal height in
//! both engines.
//!
//! Relation to L-LINEXIT-CELL (`c3c_cell_line_extra.rs`): a
//! COMPLETION with an errata on its exit pin. The interior pitch
//! keeps the full extra (the L2-045 measurement: 27.6 pt rows -
//! the first two tests of that suite stay green); the LAST row's
//! trailing lead and the exit are THIS law's territory.
//!
//! RED stage: runtime - `place_row_lines` carries the full
//! departing extra into every row's content bottom and the exit
//! boundary reserves it again through
//! `shaping::boundary_advance_tw`.

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The exit_border.rs frame: text area 1000..5000, one column from
/// x=1000, 6000 tw wide.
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

/// The law's rule: proportional 200% (`auto 480`).
fn doubled() -> LineRule {
    LineRule::Auto { line: 480 }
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

/// A cell paragraph at the given rule, `after` 0 (the L2-047 cell
/// shape: the spacing lives in the rule, not the after).
fn cell_para(lines: usize, rule: LineRule) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 240,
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

fn row(lines: usize, rule: LineRule) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para(lines, rule)],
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
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

fn doc(rows: Vec<TableRowFlow>) -> Document {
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
        tables: vec![table(rows)],
        blocks: vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

#[test]
fn the_exit_below_the_table_adds_zero_rule_lead() {
    // Two single-line `auto 480` rows + a body paragraph. Row 0
    // anchors at the area top: content top 1010, baseline 1210,
    // content bottom 1210 + D 100 + the INTERIOR S lead
    // `trunc((480-240)/240*240)` = 240 -> 1550 (G3 L-TBLROW-STACK:
    // the interior row-height seat reads the same document-default
    // lead the last row reads - the pre-law seat carried the full
    // cell extra 300, 1610, the L4-121 +0.55 pt per row). Row 1
    // (the LAST row): top 1550, content top 1560, baseline 1760.
    // The exit step is the natural boundary only - D 100 + A 200 -
    // plus the departing row's band 10 and the last row's lead:
    // 1760 + 310 + 240 = 2310. The pre-law exit reserved the
    // departing paragraph's full extra too (the L2-047 double
    // count, +13.9 pt against LibreOffice's +0.7).
    let pages = run(&doc(vec![row(1, doubled()), row(1, doubled())]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    let last_baseline = placed.rows[1].lines[0].baseline_tw;
    assert_eq!(last_baseline, 1760);
    assert_eq!(
        pages[0].lines[0].baseline_tw, 2310,
        "the table exit anchors below the last row's trailing lead \
         (L-EXIT-bis): D + A + band + trunc((480-240)/240*240)"
    );
}

#[test]
fn the_last_row_carries_the_exit_lead_once_below_the_ink() {
    // The trailing lead is `trunc((N - 240)/240 * S)` - 240 tw at
    // `auto 480` with S 240 - on EVERY row (G3 L-TBLROW-STACK).
    // Row 0 (INTERIOR, control): height 10 + A 200 + D 100 + lead
    // 240 = 550 (the pre-law interior seat read the full cell
    // extra, 610 - the L4-121 +0.55 pt per row). Row 1 (the LAST
    // row) carries TWO lines: the INTRA-paragraph pitch keeps the
    // full rule (line_advance = D 100 + A 200 + extra 300 = 600 -
    // the cell-single extra, the v15/r1 probes), and the trailing
    // lead below the second line's descent is 240 ONCE: height
    // 10 + 200 + 600 + 100 + 240 = 1150 (unchanged - the last-row
    // seat already read the S lead).
    let pages = run(&doc(vec![row(1, doubled()), row(2, doubled())]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(
        placed.rows[0].height_tw, 550,
        "the interior row carries the S lead (L-TBLROW-STACK)"
    );
    let baselines: Vec<i32> = placed.rows[1].lines.iter().map(|l| l.baseline_tw).collect();
    assert_eq!(
        baselines,
        vec![1760, 2360],
        "the intra-cell pitch keeps the full rule"
    );
    assert_eq!(
        placed.rows[1].height_tw, 1150,
        "the LAST row's trailing lead is (N-240) tw, once below the ink"
    );
}

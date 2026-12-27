// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-EXIT-AUTOBOX, `TMP\g3\exitautobox\` - the vmerge section
//! 10 handoff, falsified on the dedicated sonda): the table exit
//! anchors the next paragraph at the LAST ROW's CONTENT-BOX BOTTOM -
//! the same box the vAlign centers into, `max(cell stack) plus the
//! row's bottom margin` - NOT at the departing line's placed ink plus
//! its own trailing lead.
//!
//! The sonda (`gen_sonda.py`, LO headless with a dedicated profile,
//! 12pt TNR cells over an 11pt Calibri default so the exit lead S=253
//! differs from the cell single 276): LibreOffice's marker deltas sit
//! at the ROW BOTTOM in every configuration -
//!   T1 single cell auto-480 top (control):     LO 26.90 / MC 26.95
//!   T2 auto-480 + auto-240 top (mixed lead):   LO 26.90 / MC 14.30
//!   T3 auto-480 top + auto-240 CENTER:         LO 20.60 / MC 14.30
//!   T4 auto-480 bottom + auto-480 top (L2-045 guardia shape, the
//!       vmerge section 10 portatore):          LO 26.90 / MC 26.95
//! T2 and T3 falsify the departing-line reading: LO stays at the row
//! bottom (+12.60 pt = the 253 lead in T2, +6.30 pt = the center
//! shift in T3) while the engine anchored at the departing cell's own
//! arithmetic. The vmerge section 10 -13.75 pt measure on L2-045
//! predates the L-EXIT-bis fusion: at HEAD that exact case is HEALED
//! (the S-lead, S~single there, lands the exit at the row bottom -
//! T4 control, fresh passo-0 measure: legend +28.10 pt vs LO +28.05);
//! the law generalizes what the fusion fixed by coincidence.
//!
//! The GREEN seat is the row-completion `row_slack` only: the exit
//! step's own arithmetic (the departing rhythm, the S-lead, the
//! border pile, the L-TBLEXIT after) is untouched. Natural rows gain
//! the slack the declared-box rows already read (T28p): the distance
//! from the departing line's placed bottom to the row's content
//! bottom. Certified park: census 0/0/0 (no vAlign != top, no mixed
//! auto lines, cells after=0 by style) - byte-immune by construction.

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The exit_bis.rs frame: text area 1000..5000, one column 6000 tw.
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

fn cell_para(rule: LineRule) -> CellParagraphFlow {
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
        lines: vec![cell_line()],
    }
}

/// `auto 480`: the lead carrier (S-formula lead 240 at the hermetic
/// `exit_single_tw: 240`).
fn doubled() -> LineRule {
    LineRule::Auto { line: 480 }
}

/// `auto 240`: no lead - the small-stack cell.
fn plain() -> LineRule {
    LineRule::Auto { line: 240 }
}

fn cell(rule: LineRule, v_align: VAlign) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para(rule)],
        blocks: Vec::new(),
        v_align,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

fn row(cells: Vec<TableCellFlow>) -> TableRowFlow {
    TableRowFlow {
        cells,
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

fn table(cells: Vec<TableCellFlow>) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![3000, 3000],
        // L-ENTRY-BT flip: the single row's bt 10 (the `rows` expr
        // moves `cells`, so the derived form cannot clone it).
        entry_bt_tw: 10,
        rows: vec![row(cells)],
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
        line_rule: plain(),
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

fn doc(cells: Vec<TableCellFlow>) -> Document {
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
        tables: vec![table(cells)],
        blocks: vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

/// The shared expectation: the row anchors at the area top (border
/// 10, content top 1010, ink bottom 1310); the max cell stack is the
/// `auto 480` cell's `1310 + lead 240 = 1550`; the exit baseline is
/// the row's content bottom 1550 plus the arriving ascent 200 plus
/// the departing row's band 10 - `1760` for EVERY configuration,
/// whatever cell departs and however it was shifted.
const EXIT_BASELINE: i32 = 1760;

#[test]
fn centered_departing_line_keeps_the_exit_at_the_row_box_bottom() {
    // The sonda T3 shape: the small `auto 240` cell is CENTERED (its
    // stack 300 sits mid-box, offset (540 - 300) / 2 = 120 -> placed
    // ink 1430) and WINS the departing argmax. The departing-line
    // reading anchored the paragraph at 1330 + 310 = 1640 (the sonda
    // measured MC 14.30 pt vs LO 20.60 pt from the deepest ink); the
    // row-box law keeps LO's 1760.
    let pages = run(&doc(vec![
        cell(doubled(), VAlign::Top),
        cell(plain(), VAlign::Center),
    ]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].lines[0].baseline_tw, 1210);
    // the centered cell shifted down by 120
    assert_eq!(placed.rows[0].lines[1].baseline_tw, 1330);
    assert_eq!(
        pages[0].lines[0].baseline_tw, EXIT_BASELINE,
        "the exit anchors at the row's content-box bottom, not at the \
          vAlign-shifted departing ink (sonda T3: LO +6.30 pt over MC)"
    );
}

#[test]
fn mixed_trailing_rows_exit_at_the_max_stack_bottom() {
    // The sonda T2 shape: both cells TOP, the small `auto 240` cell
    // ties the ink argmax (1310) and wins it as the last iterated
    // line - its own trailing is ZERO while the row's max stack is
    // the `auto 480` cell's 1550. The departing-line reading anchored
    // at 1210 + 310 = 1520 (the sonda measured MC 14.30 pt vs LO
    // 26.90 pt); the row-box law keeps LO's 1760. No vAlign involved:
    // the exposure is the mixed trailing alone.
    let pages = run(&doc(vec![
        cell(doubled(), VAlign::Top),
        cell(plain(), VAlign::Top),
    ]));
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].tables[0].rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(
        pages[0].lines[0].baseline_tw, EXIT_BASELINE,
        "the exit anchors at the row's max-stack bottom even when the \
          argmax-ink cell is not the lead carrier (sonda T2: LO +12.60 \
          pt over MC)"
    );
}

#[test]
fn single_cell_top_table_keeps_the_exitbis_exit() {
    // The control (sonda T1): the departing cell IS the guiding cell
    // - the L-EXIT-bis exit at 1210 + D 100 + A 200 + lead 240 + band
    // 10. The two laws coincide here; the pin guards that the GREEN
    // does not move the measured exitbis shapes.
    let pages = run(&doc(vec![cell(doubled(), VAlign::Top)]));
    assert_eq!(pages.len(), 1);
    assert_eq!(
        pages[0].lines[0].baseline_tw, EXIT_BASELINE,
        "the single-cell top exit keeps the L-EXIT-bis value"
    );
}

#[test]
fn bottom_valign_same_rule_rows_keep_the_healed_exit() {
    // The L2-045 guardia shape (sonda T4): every cell `auto 480`, the
    // label column BOTTOM - the stacks fill the box, the shift is 0
    // and the exit already sits at the row bottom (the S~single
    // coincidence that healed the vmerge section 10 portatore at the
    // L-EXIT-bis fusion). The pin guards the healing.
    let pages = run(&doc(vec![
        cell(doubled(), VAlign::Bottom),
        cell(doubled(), VAlign::Top),
    ]));
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].tables[0].rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(
        pages[0].lines[0].baseline_tw, EXIT_BASELINE,
        "the same-rule bottom-vAlign exit stays at the row bottom"
    );
}

#[test]
fn bottom_valign_small_stack_departs_at_the_row_box_bottom() {
    // The bottom algebra (already correct at HEAD, pinned): the small
    // cell's BOTTOM shift (540 - 300 = 240) lands its stack exactly
    // at the row-box bottom - the placed ink 1550 plus its zero
    // trailing already reads the row bottom. The law must not move
    // it (the falsification's consistency check).
    let pages = run(&doc(vec![
        cell(doubled(), VAlign::Top),
        cell(plain(), VAlign::Bottom),
    ]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    // the bottom cell shifted down by 240
    assert_eq!(placed.rows[0].lines[1].baseline_tw, 1450);
    assert_eq!(
        pages[0].lines[0].baseline_tw, EXIT_BASELINE,
        "the bottom-shifted stack already sits at the row-box bottom"
    );
}

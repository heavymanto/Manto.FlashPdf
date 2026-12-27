// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY. See the GNU Affero General Public License for
// more details: <https://www.gnu.org/licenses/>.

//! L1 suite of the table's opening anchor filetto (G3 law L-ENTRY-BT,
//! lotto 22 - the discovery of the `wt-vline-anchor` verbale refined
//! by the step0 probes of `TMP\g3\wt-entrybt\step0-run.txt`,
//! `step0-p5-run.txt` and `step0-p6-run.txt`; I-06 amendment, ratifica
//! differita alla revisione di serie).
//!
//! The law, black-box on the golden master (LO 26.8.3.1, dedicated
//! profile, deltas only): the row-0 content anchor of a table's
//! GENUINE opening consumes the row-0 CELLS' effective top max - a
//! declared cell top pushes its own thickness, a `nil` declaration
//! pushes nothing, an ABSENT cell top inherits the table's top side
//! and pushes that. The table-side top border alone never consumes
//! vertical room in LibreOffice - not in the anchor, not in the
//! declared box, not in the vAlign centering, not in the exit:
//!
//! - p1 (the verbale's sweep): cells nil, table top sz 0..32 - the
//!   LO row and the following paragraph NEVER move (67.06 / 104.77
//!   fixed), ours shifted by `sz/8` pt;
//! - p5a/p5c: cells sz32 - LO pushes the full 4 pt (ours too);
//! - p6c (the razor): cells sz8 + table top sz32 - LO pushes 1 pt
//!   (the cells' own), the aggregate read 4 pt;
//! - p6a/p6b: cells ABSENT - LO pushes the inherited table side
//!   (both engines agree);
//! - p2: the INTERIOR rows keep the boundary aggregate (the insideH
//!   sweep shifts row 1 identically in both engines - the T28j L2
//!   law stands);
//! - p3/p4: the atLeast box bottom and the vAlign centering exclude
//!   the table-side top the same way.
//!
//! The render is unchanged (the drawn filetto stays the aggregate);
//! the reopened fragments, the resumed row-0 splits and the repeated
//! header copies keep the boundary aggregate - declared lacunae,
//! unmeasured, zero instances in the census
//! (`TMP\g3\wt-entrybt\census-run-raw.txt`: cert 0/78, laundered
//! 0/50, DOCK-ADV 0/24, G3 14 docs / 27 tables).
//!
//! RED stage: compile-time - `TableFlow.entry_bt_tw` does not exist;
//! the law tests then fail at runtime on the vocabulary-only tree
//! (the anchor still reads the boundary aggregate -
//! `red-runtime.txt` in the scratch).
//!
//! The fixture arithmetic is the tables.rs one: A=200, D=100,
//! single=300, text top 1000, single-line row 310 tw.

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use mantoconvert_units::Twips;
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

fn plain_cell(v_align: VAlign) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para()],
        blocks: Vec::new(),
        v_align,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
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
        lines: vec![LineFlow {
            metrics: body(),
            box_left_tw: 108,
            box_width_tw: 5784,
            page_break_after: false,
            column_break_after: false,
            image_height_tw: None,
        }],
    }
}

/// One single-line row with an explicit boundary/OWN top filetto.
fn row(bt: i32, own: i32, tr_height: Option<TrHeight>, v_align: VAlign) -> TableRowFlow {
    TableRowFlow {
        cells: vec![plain_cell(v_align)],
        tr_height,
        tbl_header: false,
        cant_split: false,
        keep_with_next: false,
        border_top_tw: bt,
        cells_top_tw: bt,
        own_border_top_tw: own,
        cells_own_top_tw: own,
        border_bottom_tw: 10,
        cells_bottom_tw: 10,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
        anchor_footprint_tw: None,
    }
}

fn atleast(val: i32) -> Option<TrHeight> {
    Some(TrHeight {
        val: Twips::new(val),
        rule: HeightRule::AtLeast,
    })
}

fn table(rows: Vec<TableRowFlow>, entry: i32) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 0,
        left_offset_tw: -108,
        grid: vec![6000],
        rows,
        nested: None,
        entry_bt_tw: entry,
    }
}

fn doc(tables: Vec<TableFlow>, with_paragraph: bool) -> Document {
    let mut blocks = vec![FlowBlock::Table(0)];
    if with_paragraph {
        blocks.push(FlowBlock::Paragraph(0));
    }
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
        notes: Notes::none(if with_paragraph { 1 } else { 0 }),
        paragraphs: if with_paragraph {
            vec![para()]
        } else {
            Vec::new()
        },
        tables,
        blocks,
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

#[test]
fn a_table_side_top_never_shifts_the_opening_anchor() {
    // The p1 law: cells nil (entry 0), table-side top sz 8 (bt 20):
    // the anchor sits at the bare boundary - baseline 1000 + A 200,
    // not 1020 + 200. The LO row stayed at 67.06 for sz 0..32.
    let pages = run(&doc(
        vec![table(vec![row(20, 20, None, VAlign::Top)], 0)],
        false,
    ));
    assert_eq!(pages.len(), 1);
    assert_eq!(
        pages[0].tables[0].rows[0].lines[0].baseline_tw, 1200,
        "the table-side top never enters the opening anchor"
    );
}

#[test]
fn a_declared_cell_top_still_shifts_the_opening_anchor() {
    // The p5a/p6c law: the cells declare sz 2 (entry 5) under a
    // thicker table side - the anchor moves by the CELLS' own 5 tw
    // (LO pushed 1 pt of the sz-8 cells under a sz-32 table side).
    let pages = run(&doc(
        vec![table(vec![row(20, 20, None, VAlign::Top)], 5)],
        false,
    ));
    assert_eq!(pages[0].tables[0].rows[0].lines[0].baseline_tw, 1205);
}

#[test]
fn an_absent_cell_top_inherits_the_table_side() {
    // The p6a law: cells absent -> the entry inherits the table
    // side (entry == bt 20) and pushes it - the no-change case the
    // census certifies for the whole certified corpus.
    let pages = run(&doc(
        vec![table(vec![row(20, 20, None, VAlign::Top)], 20)],
        false,
    ));
    assert_eq!(pages[0].tables[0].rows[0].lines[0].baseline_tw, 1220);
}

#[test]
fn the_interior_row_anchor_keeps_the_boundary_bt() {
    // The p2 pin (T28j L2 stands): row 1's anchor keeps the
    // boundary aggregate - with row 0 at bt 10 / entry 10 (no law
    // effect) the interior +20 term lands row 1 at 1310 + 20 + 200;
    // flipping row 0's entry to 0 moves row 1 by the row-0 delta
    // ONLY (the interior term is untouched).
    let control = run(&doc(
        vec![table(
            vec![
                row(10, 10, None, VAlign::Top),
                row(20, 20, None, VAlign::Top),
            ],
            10,
        )],
        false,
    ));
    assert_eq!(control[0].tables[0].rows[1].lines[0].baseline_tw, 1530);

    let moved = run(&doc(
        vec![table(
            vec![
                row(10, 10, None, VAlign::Top),
                row(20, 20, None, VAlign::Top),
            ],
            0,
        )],
        false,
    ));
    assert_eq!(moved[0].tables[0].rows[1].lines[0].baseline_tw, 1520);
}

#[test]
fn the_declared_box_excludes_the_table_side_top() {
    // The p3 law: the atLeast box's top term is the entry - with
    // entry 0 the box is the bare max(stack, H): row 0's height
    // 2000, row 1 top at 3000 (the LO SECONDW stayed at 92.06 for
    // sz 0..32 under atLeast 500).
    let pages = run(&doc(
        vec![table(
            vec![
                row(20, 20, atleast(2000), VAlign::Top),
                row(10, 10, None, VAlign::Top),
            ],
            0,
        )],
        false,
    ));
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].height_tw, 2000);
    assert_eq!(placed.rows[1].top_tw, 3000);
    assert_eq!(placed.rows[1].lines[0].baseline_tw, 3210);
}

#[test]
fn the_exit_never_consumes_the_table_side_top() {
    // The p1 exit law: the paragraph after the table anchors on the
    // departing line + its band - exit 1200 + D 100 + band 10 +
    // A 200 = 1510 (the LO PROBEWORD stayed at 104.77 for sz 0..32;
    // the T28s-bis band itself is untouched).
    let pages = run(&doc(
        vec![table(vec![row(20, 20, None, VAlign::Top)], 0)],
        true,
    ));
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].lines[0].baseline_tw, 1510);
}

#[test]
fn the_valign_centering_box_excludes_the_table_side_top() {
    // The p4 law: the centering reads the entry-based box - with
    // entry 0 the box is the bare 1000, stack 300, offset 350,
    // baseline 1000 + 350 + 200 = 1550 (the LO centered row stayed
    // at 75.01 for top sz 8 vs nil); the entry-20 control keeps the
    // historical 1570.
    let pages = run(&doc(
        vec![table(vec![row(20, 20, atleast(1000), VAlign::Center)], 0)],
        false,
    ));
    assert_eq!(pages[0].tables[0].rows[0].lines[0].baseline_tw, 1550);

    let control = run(&doc(
        vec![table(vec![row(20, 20, atleast(1000), VAlign::Center)], 20)],
        false,
    ));
    assert_eq!(control[0].tables[0].rows[0].lines[0].baseline_tw, 1570);
}

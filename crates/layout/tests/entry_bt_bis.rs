// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-ENTRY-BT-BIS, `TMP\g3\wt-entrybtbis\` - the follow-up of
//! the FLOAT-Y-ENTRY lotto 23, the declared lacuna 1): the INTERIOR
//! row boundary of a table consumes the CELLS' effective conflict,
//! not the style-insideH aggregate.
//!
//! The L4-169 falsification (replicated at this lot's passo 0,
//! `interior-test-out.txt`): the float's rows 1+ sit a flat +5 tw
//! above the golden master - the float's cells declare sz2 tops and
//! bottoms under the PlainTable1 insideH sz4, our aggregate reads
//! the unconditional side seed (10) while LibreOffice reads the
//! shared-edge conflict (5). The decisive synthetic matrix
//! (`synprobe-out.txt`, LO 26.8.3.1 fresh, auto and atLeast+center
//! geometries agree):
//!
//! | interior cells (above bottom / below top) | LO's consumption |
//! |---|---|
//! | absent / absent | 10 (the inherited insideH) |
//! | sz2 / sz2 | 5 (the conflict) |
//! | sz8 / sz8 | 20 (a declared side wins verbatim) |
//!
//! and the L4-169 matrices close the loop: the style-insideH swap
//! (`style-swap-out.txt`) moves LibreOffice's rows 1+ by +0/+10/+20
//! (the per-column inheritance) while ours move +10/+20/+30 (the
//! flat aggregate seed). The law: the boundary consumption is the
//! MAX OVER COLUMNS of the shared-edge conflict, each side the
//! cell's EFFECTIVE border (a declared side verbatim with `nil`
//! suppressing to 0, an absent side inheriting the boundary side
//! the row faces) - the table side enters only through the
//! per-column inheritance, never as an unconditional seed.
//!
//! Declared lacuna (the nil-below corner): a declared `nil` below
//! against a declared bottom above consumes the above's thickness
//! in the auto geometry (`stronger`, the T28k law L2 reading -
//! LO's auto matrix agrees) but LibreOffice's atLeast+center twin
//! shows an 8/10-tw shape (`synprobe-out.txt`, nilbelow) - the
//! corner is unmeasured to the twip and keeps the `stronger`
//! reading. The reopened fragments, the resumed row-0 splits and
//! the repeated header copies keep the boundary aggregate (the
//! ENTRY-BT declared lacunae, pinned below).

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
        line_rule: LineRule::Auto { line: 240 },
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        lines: vec![cell_line()],
    }
}

/// One single-line row: `bt` the boundary aggregate, `ct` the CELLS'
/// top conflict (the law's quantity), an optional declared height,
/// an optional vAlign (the box-own seat's geometry).
fn row(bt: i32, ct: i32, tr_height: Option<i32>) -> TableRowFlow {
    row_va(bt, ct, tr_height, VAlign::Top)
}

fn row_va(bt: i32, ct: i32, tr_height: Option<i32>, v_align: VAlign) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para()],
            blocks: Vec::new(),
            v_align,
            vmerge_host: false,
            vmerge_rows: 0,
            blank: false,
            opens_blank: false,
        }],
        tr_height: tr_height.map(|val| TrHeight {
            val: Twips::new(val),
            rule: HeightRule::AtLeast,
        }),
        tbl_header: false,
        cant_split: false,
        keep_with_next: false,
        border_top_tw: bt,
        own_border_top_tw: bt,
        cells_top_tw: ct,
        cells_own_top_tw: ct,
        border_bottom_tw: 10,
        cells_bottom_tw: 10,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
        anchor_footprint_tw: None,
    }
}

fn table(rows: Vec<TableRowFlow>, entry: i32) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![6000],
        entry_bt_tw: entry,
        rows,
        nested: None,
    }
}

fn doc(rows: Vec<TableRowFlow>, entry: i32) -> Document {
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
        tables: vec![table(rows, entry)],
        blocks: vec![FlowBlock::Table(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

#[test]
fn interior_rows_consume_the_cells_conflict_not_the_side_seed() {
    // The L4-169 shape distilled: the boundary aggregate keeps the
    // unconditional insideH seed (10) while every cell declares sz2
    // (the shared-edge conflict 5). Row 0 opens at the entry (10):
    // baseline 1210, departing unit 1310. Row 1's anchor consumes
    // the CELLS' 5: content top 1315, baseline 1515 (the pre-law
    // walk read the aggregate: 1320/1520 - the float's flat +5 tw).
    // Row 2 departs at 1615 and lands at 1820 (pre-law 1830).
    let pages = run(&doc(
        vec![row(10, 10, None), row(10, 5, None), row(10, 5, None)],
        10,
    ));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(
        placed.rows[1].lines[0].baseline_tw, 1515,
        "the interior advance consumes the cells' conflict, not the insideH seed (L-ENTRY-BT-BIS)"
    );
    assert_eq!(
        placed.rows[2].lines[0].baseline_tw, 1820,
        "the second interior boundary consumes the cells' conflict too"
    );
}

#[test]
fn a_nil_nil_conflict_consumes_nothing() {
    // The band-test nil+nil twin: both sides of the shared edge
    // declare `nil` - the conflict suppresses to 0 and the interior
    // advance consumes nothing (the aggregate still reads the side
    // seed 10). Baselines 1510/1810 (pre-law 1520/1830).
    let pages = run(&doc(
        vec![row(10, 10, None), row(10, 0, None), row(10, 0, None)],
        10,
    ));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(
        placed.rows[1].lines[0].baseline_tw, 1510,
        "a nil+nil shared edge consumes nothing"
    );
    assert_eq!(placed.rows[2].lines[0].baseline_tw, 1810);
}

#[test]
fn absent_cells_pin_the_inherited_side() {
    // The corpus shape (zero `w:tcBorders`): the cells inherit the
    // boundary side, the conflict EQUALS the aggregate and every
    // anchor keeps its historical position - the byte-identity pin
    // the certified corpus freezes.
    let pages = run(&doc(
        vec![row(10, 10, None), row(10, 10, None), row(10, 10, None)],
        10,
    ));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[1].lines[0].baseline_tw, 1520);
    assert_eq!(placed.rows[2].lines[0].baseline_tw, 1830);
}

#[test]
fn a_thicker_declared_conflict_still_consumes() {
    // The sz8/sz8 point of the matrix: a declared side thicker than
    // the table side wins verbatim - the conflict IS the consumption
    // in both readings (the synprobe thick parity).
    let pages = run(&doc(
        vec![row(20, 20, None), row(20, 20, None), row(20, 20, None)],
        20,
    ));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[1].lines[0].baseline_tw, 1540);
    assert_eq!(placed.rows[2].lines[0].baseline_tw, 1860);
}

#[test]
fn the_opening_anchor_keeps_the_table_entry() {
    // The ENTRY-BT pin: the genuine opening reads the TABLE-LEVEL
    // `entry_bt_tw`, never the per-row cells' top - row 0 opens at
    // 1210 even when its cells' conflict (5) sits below the entry
    // (10), and the interior row behind it still consumes its own
    // cells' 5.
    let pages = run(&doc(vec![row(10, 5, None), row(10, 5, None)], 10));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(
        placed.rows[0].lines[0].baseline_tw, 1210,
        "the opening anchor keeps the table-level entry (ENTRY-BT)"
    );
    assert_eq!(placed.rows[1].lines[0].baseline_tw, 1515);
}

#[test]
fn the_atleast_box_own_term_reads_the_cells() {
    // The law's second seat: the atLeast declared box's OWN term of
    // an interior row reads the CELLS' own effective top max (the
    // seed-less twin of `own_border_top_tw`) - the L4-169 residual
    // after the anchor fix: rows 2+ kept the flat +5 tw because the
    // seeded own (10) inflated every box below the first row (the
    // synprobe atLeast matrix: the pitch is `own + H + delta-bt`,
    // LO 28.60 needs own 5). Row 0 opens at the entry (10): baseline
    // 1210, box 10 + 1000 = 1010, boundary 2010. Row 1 anchors at
    // the cells' conflict 5 (baseline 2215 - the first seat) and its
    // box reads the cells' own 5: boundary 3015, row 2's baseline
    // 3220 (the pre-own-law walk read the seeded 10: 3020/3225).
    let pages = run(&doc(
        vec![
            row(10, 10, Some(1000)),
            row(10, 5, Some(1000)),
            row(10, 5, Some(1000)),
        ],
        10,
    ));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(placed.rows[1].lines[0].baseline_tw, 2215);
    assert_eq!(
        placed.rows[2].lines[0].baseline_tw, 3220,
        "the interior atLeast box's own term reads the cells, not the side seed"
    );
}

#[test]
fn the_atleast_box_own_absent_cells_pin_the_inherited_side() {
    // The corpus pin: absent cells inherit the boundary side, the
    // seed-less own EQUALS the seeded aggregate - every box keeps
    // its historical position (byte-identity on the certified
    // corpus).
    let pages = run(&doc(
        vec![
            row(10, 10, Some(1000)),
            row(10, 10, Some(1000)),
            row(10, 10, Some(1000)),
        ],
        10,
    ));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[1].lines[0].baseline_tw, 2220);
    assert_eq!(placed.rows[2].lines[0].baseline_tw, 3230);
}

#[test]
fn a_reopened_fragment_keeps_the_boundary_aggregate() {
    // The ENTRY-BT lacuna carried to the interior law: a row that
    // reopens at a page top (a whole move after a tall row) keeps
    // the boundary AGGREGATE - unmeasured against LibreOffice, zero
    // census instances. Row 1 (atLeast 3500) fills the page, row 2
    // moves whole and reopens on page 2 at the area top: baseline
    // 1000 + aggregate 10 + A 200 = 1210, NOT the cells' 1205.
    let pages = run(&doc(
        vec![row(10, 10, None), row(10, 5, Some(3500)), row(10, 5, None)],
        10,
    ));
    assert_eq!(pages.len(), 2);
    let placed = &pages[1].tables[0];
    assert_eq!(
        placed.rows[0].lines[0].baseline_tw, 1210,
        "a reopened fragment keeps the boundary aggregate (declared lacuna)"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the leading `w:spacing w:before` of a cell's first
//! paragraph (task T28s-bis, campaign DOCK-ADV/T28 = G3 real/, I-06
//! amendment - ratifica differita alla revisione di serie). The
//! laws come from the T28s-bis passo 0 black-box probes on the
//! golden master (`TMP\t28\t28s-bis\before-law.txt`, hermetic
//! 18-variant matrix: before B in {0,50,100} x trHeight {none,
//! atLeast 500, exact 500} x vAlign {top, center}), in the
//! tables.rs fixture arithmetic (A=200, D=100, single=300, bt=10,
//! content top 1010, natural single-line baseline 1210):
//!
//! - **L-BEFORE 1**: the cell's FIRST paragraph carries its
//!   `w:spacing w:before` at the content top - the first line
//!   anchors at `content_top + before + A` - under vAlign top AND
//!   center, under every trHeight rule (the measured deltas are
//!   exactly -B in all 18 variants);
//! - **L-BEFORE 2**: the row's natural height includes the leading
//!   before (the paragraph after an auto-height table moves down
//!   by B);
//! - **L-BEFORE 3**: a declared atLeast box does not grow - its
//!   floor sits above the stack INCLUDING the before (the DDS1
//!   decomposition: stack 32+207=239 under an atLeast 261 row);
//! - **L-BEFORE 4**: the vAlign CENTER stack EXCLUDES the leading
//!   before - the offset reads the lines-only stack, the before
//!   then applies inside (center + atLeast 500: delta stays -B,
//!   not -B/2 - the inclusion reading is rejected); BOTTOM keeps
//!   the stack including it (the VF2 floor attestation is
//!   preserved, unmeasured corner declared as a gap);
//! - **L-BEFORE 5 (pin)**: a resumed split fragment re-anchors
//!   bare - the before is not re-applied (the conservative reading
//!   of the T17d per-cell re-anchor; never measured, zero real
//!   instances - declared lacuna).
//!
//! RED stage: runtime - the current anchor drops the before
//! entirely (the hermetic matrix measured delta 0 on all 18
//! variants for our engine; the real DDS1 p1 decomposition
//! attributes -32 tw of the -40 tw table-top deficit to it).

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, PageTableRow, SectionFrame,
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

fn cell_para_before(lines: usize, before: i32) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 240,
        contextual_spacing: false,
        style_id: None,
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: single(),
        spacing_before_tw: before,
        spacing_after_tw: 0,
        border_bottom: None,
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

/// One vAlign-top cell of `lines` lines whose first paragraph
/// carries `before`.
fn before_cell(lines: usize, before: i32) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para_before(lines, before)],
        blocks: Vec::new(),
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

fn valign_before_cell(lines: usize, before: i32, v_align: VAlign) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para_before(lines, before)],
        blocks: Vec::new(),
        v_align,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

fn row(cells: Vec<TableCellFlow>, tr_height: Option<TrHeight>) -> TableRowFlow {
    TableRowFlow {
        cells,
        tr_height,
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

fn atleast(val: i32) -> Option<TrHeight> {
    Some(TrHeight {
        val: Twips::new(val),
        rule: HeightRule::AtLeast,
    })
}

fn exact(val: i32) -> Option<TrHeight> {
    Some(TrHeight {
        val: Twips::new(val),
        rule: HeightRule::Exact,
    })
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

fn baselines(placed: &PageTableRow) -> Vec<i32> {
    placed.lines.iter().map(|line| line.baseline_tw).collect()
}

#[test]
fn before_applies_at_the_cell_content_top() {
    // L-BEFORE 1: the first line anchors at content_top (1010) +
    // before (50) + A (200) = 1260, not the bare 1210 (the hermetic
    // probe: LO delta -50 exact; our engine measured delta 0).
    let pages = run(&doc(vec![table(vec![row(vec![before_cell(1, 50)], None)])]));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(baselines(placed), vec![1260]);
}

#[test]
fn before_grows_the_row_natural_height() {
    // L-BEFORE 2: the natural row height is bt (10) + before (50) +
    // stack (300) = 360; the next row anchors at e = 1360 (the
    // probe: the paragraph after an auto-height table moves by B).
    let pages = run(&doc(vec![table(vec![
        row(vec![before_cell(1, 50)], None),
        row(vec![before_cell(1, 0)], None),
    ])]));
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].height_tw, 360);
    assert_eq!(placed.rows[1].top_tw, 1360);
    assert_eq!(baselines(&placed.rows[1]), vec![1570]);
}

#[test]
fn atleast_floor_sits_above_the_before_stack() {
    // L-BEFORE 3: atLeast 320 under a before-inclusive stack of 350
    // -> the box is bt + max(350, 320) = 360, the same geometry as
    // the natural row (the DDS1 row-0 shape: stack 239 under an
    // atLeast 261 floor).
    let pages = run(&doc(vec![table(vec![
        row(vec![before_cell(1, 50)], atleast(320)),
        row(vec![before_cell(1, 0)], None),
    ])]));
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].height_tw, 360);
    assert_eq!(baselines(&placed.rows[0]), vec![1260]);
    assert_eq!(placed.rows[1].top_tw, 1360);
}

#[test]
fn exact_box_keeps_the_before_anchor() {
    // L-BEFORE 1 under exact: the box stays H (1500, the T28c law
    // L3) while the line still anchors at 1260 - the before applies
    // inside the fixed box (probe ex_top: delta -B exact).
    let pages = run(&doc(vec![table(vec![
        row(vec![before_cell(1, 50)], exact(1500)),
        row(vec![before_cell(1, 0)], None),
    ])]));
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[0].height_tw, 1500);
    assert_eq!(baselines(&placed.rows[0]), vec![1260]);
    assert_eq!(placed.rows[1].top_tw, 2500);
}

#[test]
fn center_includes_the_leading_before() {
    // T28w law (real-face replica of the REN3 boundary, 20+ points
    // over H in 239..400 and 2000, before 0..100:
    // `TMP\t28\t28w\arrival*.txt`): the centering stack INCLUDES
    // the leading before - offset = floor((box - before - lines)/2),
    // clamped at zero by the stack-fills-box guard. The T28s-bis
    // "excluded" reading is REFUTED: its probe wrote
    // `w:vAlign w:val="cen"` - not a valid ST_VerticalJc value, LO
    // dropped it and every "center" variant rendered as top (the
    // raw `before-law.txt`: cen == top at every before). Here:
    // offset = floor((2000 - 350)/2) = 825, baseline = 1010 + 825 +
    // 50 + 200 = 2085.
    let pages = run(&doc(vec![table(vec![row(
        vec![valign_before_cell(1, 50, VAlign::Center)],
        atleast(2000),
    )])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(baselines(placed), vec![2085]);
}

#[test]
fn bottom_keeps_the_floor_attestation_with_before() {
    // L-BEFORE 4 (pin, VF2): bottom reads the before-inclusive
    // stack (350): offset = 2000 - 350 = 1650, baseline = 1010 +
    // 1650 + 50 + 200 = 2910, the line bottom attesting exactly at
    // the content-box floor 1010 + 2000 = 3010. The value coincides
    // with the pre-fix geometry - the pin guards the attestation
    // semantics through the change.
    let pages = run(&doc(vec![table(vec![row(
        vec![valign_before_cell(1, 50, VAlign::Bottom)],
        atleast(2000),
    )])]));
    let placed = &pages[0].tables[0].rows[0];
    assert_eq!(baselines(placed), vec![2910]);
    assert_eq!(
        placed.lines[0].box_tw.y0_tw + placed.lines[0].box_tw.height_tw,
        3010
    );
}

#[test]
fn resumed_fragment_anchor_carries_the_before() {
    // L-BEFORE 5 (RE-PINNED, errata of the conservative reading): a
    // 20-line cell (stack 50 + 20*300 = 6050) splits at line 13 (the
    // fit fails on baseline 5160); the resumed fragment re-anchors
    // at the fresh page's content top WITH the paragraph's before -
    // 1260, not the bare 1210 - the before re-applies (G3 law
    // L-ROWSPLIT-CUT 2: the LO probes p1_gap/p5_mpara put the
    // residual line at fragment top + exactly its `w:before`, a
    // mid-paragraph resume included; the old pin was the declared
    // unmeasured lacuna, closed by the measurement).
    let pages = run(&doc(vec![table(vec![row(
        vec![before_cell(20, 50)],
        None,
    )])]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0].rows[0];
    assert_eq!(first.lines.len(), 13);
    assert_eq!(first.lines[0].baseline_tw, 1260);
    let second = &pages[1].tables[0].rows[0];
    assert_eq!(second.lines[0].line, 13);
    assert_eq!(second.lines[0].baseline_tw, 1260);
}

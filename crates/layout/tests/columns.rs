// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the column paginator (task T22a, campaign "50
//! uguali", I-06 amendment - ratifica differita alla revisione di
//! campagna, pattern batch T12). The laws come from the T22 passo 0
//! black-box probes (`TMP\t22\passo0\colwidth.txt`, `coledges.txt`):
//!
//! - law L1: `col_k left = text_left + k*(col_width + gap)` with
//!   `col_width = (filo - (N-1)*gap)/N`, `gap = w:space` (the
//!   measurements: mkt-09/10 col width 4743 tw on a 10206 filo with
//!   gap 720, tec-10 6925 on 14570 - both exact);
//! - law L2: sequential fill, no balancing - column 1 fills to the
//!   bottom, then column 2, then a new page;
//! - law L4: a column top re-anchors like a page top (R-12 D4
//!   mirror): one ascent below the area top, no step, no `before`;
//! - widow/keep retreat at a column bottom moves the block into the
//!   next column, not onto a new page;
//! - a table in a multi-column section degrades to the column-one
//!   origin (the engine owns the honest reason).
//!
//! The frame of every test: text area from y=1000 to y=5000 twips
//! (13 body lines per column), two columns of 2800 tw with a 400 tw
//! gap on a 6000 tw filo from x=1000 - so column 2 starts at
//! x = 1000 + 2800 + 400 = 4200. The body line: A=200, D=100,
//! single=300 twips.

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, Page, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The standard two-column frame: text top 1000, bottom 5000, columns
/// from x=1000, 2800 tw wide, 400 tw gap.
fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 2800,
        column_count: 2,
        column_gap_tw: 400,
        column_widths_tw: Vec::new(),
        column_gaps_tw: Vec::new(),
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    }
}

/// The body line metrics: A=200, D=100, single=300 twips.
fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 300,
        blank_single_tw: 0,
    }
}

/// Single spacing (240 = 1.0 line).
fn single() -> LineRule {
    LineRule::Auto { line: 240 }
}

/// A line of the standard column (box at the column origin).
fn line(metrics: LineMetrics) -> LineFlow {
    LineFlow {
        metrics,
        box_left_tw: 0,
        box_width_tw: 2800,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn lines(metrics: LineMetrics, count: usize) -> Vec<LineFlow> {
    (0..count).map(|_| line(metrics)).collect()
}

/// A plain paragraph of section 0: no spacing, single rule, widow
/// control on (the R-12 D5 default).
fn para(lines: Vec<LineFlow>) -> ParagraphFlow {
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
        lines,
        page_break_before: false,
        begins_with_page_break: false,
    }
}

fn document(paragraphs: Vec<ParagraphFlow>) -> Document {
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
        tables: Vec::new(),
        // The pre-T17d convention: empty blocks walk the paragraphs
        // in vector order.
        blocks: Vec::new(),
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

fn placed(page: &Page) -> Vec<(i32, i32)> {
    // (x0, baseline) of every body line, in placement order.
    page.lines
        .iter()
        .map(|line| (line.box_tw.x0_tw, line.baseline_tw))
        .collect()
}

// --- law L2: sequential fill ------------------------------------------------

#[test]
fn columns_fill_sequentially_on_one_page() {
    // 20 lines: the first 13 fill column 1 (baselines 1200..4800),
    // the next 7 restart at the top of column 2 (baseline 1200) on
    // the same page - one page, never a new one.
    let pages = run(&document(vec![para(lines(body(), 20))]));
    assert_eq!(pages.len(), 1, "20 lines must fit one 2-column page");
    let placed = placed(&pages[0]);
    assert_eq!(placed.len(), 20);
    assert_eq!(placed[0], (1000, 1200));
    assert_eq!(placed[12], (1000, 4800));
    // Law L1: column 2 starts at text_left + col_width + gap.
    assert_eq!(placed[13], (4200, 1200));
    assert_eq!(placed[19], (4200, 3000));
}

#[test]
fn column_exhaustion_opens_a_new_page_at_column_one() {
    // 27 lines: 13 + 13 fill both columns of page 1, the 27th opens
    // page 2 back at column 1 (x=1000, baseline 1200). Widow control
    // off: the plain geometric break (the retreat has its own test).
    let mut para = para(lines(body(), 27));
    para.widow_control = false;
    let pages = run(&document(vec![para]));
    assert_eq!(pages.len(), 2);
    assert_eq!(placed(&pages[0]).len(), 26);
    assert_eq!(placed(&pages[1]), vec![(1000, 1200)]);
}

// --- law L4: the column top re-anchors --------------------------------------

#[test]
fn column_top_reanchors_without_before_and_step() {
    // Paragraph A fills column 1 exactly (13 lines). Paragraph B
    // carries `before` 240: at a page top R-12 D4 suppresses it, and
    // the column top is its mirror - B's line lands one ascent below
    // the area top of column 2 (1200), not 540 below A's last line.
    let mut b = para(lines(body(), 1));
    b.spacing_before_tw = 240;
    let pages = run(&document(vec![para(lines(body(), 13)), b]));
    assert_eq!(pages.len(), 1);
    assert_eq!(placed(&pages[0]).last().copied(), Some((4200, 1200)));
}

#[test]
fn column_origin_follows_the_width_plus_gap_law() {
    // Law L1 pinned on its own: the 14th line of a plain paragraph
    // opens column 2 at text_left + col_width + gap = 4200. Widow
    // control off: the plain geometric break (the retreat has its
    // own test).
    let mut para = para(lines(body(), 14));
    para.widow_control = false;
    let pages = run(&document(vec![para]));
    assert_eq!(pages.len(), 1);
    assert_eq!(placed(&pages[0])[13], (4200, 1200));
}

// --- widow retreat at a column bottom ---------------------------------------

#[test]
fn widow_retreat_moves_into_the_next_column() {
    // Paragraph A places 12 lines of column 1; paragraph B (2 lines,
    // widow control on) would place its first line in the last slot
    // of column 1 (baseline 4800) and its second beyond the bottom:
    // the orphan rule (R-12 D5) moves the whole of B into column 2,
    // leaving the last slot of column 1 empty.
    let pages = run(&document(vec![
        para(lines(body(), 12)),
        para(lines(body(), 2)),
    ]));
    assert_eq!(pages.len(), 1);
    let placed = placed(&pages[0]);
    assert_eq!(placed.len(), 14);
    // A stays in column 1, its last line at baseline 4500.
    assert_eq!(placed[11], (1000, 4500));
    // B moves whole into column 2, from its top.
    assert_eq!(placed[12], (4200, 1200));
    assert_eq!(placed[13], (4200, 1500));
    // The orphaned slot of column 1 stays empty: no line at 4800.
    assert!(
        !placed
            .iter()
            .any(|&(x, baseline)| x == 1000 && baseline == 4800),
        "the widow retreat must leave the last column-1 slot empty"
    );
}

// --- the table threading (ADV1 errata of the T22a degradation) ----------------

#[test]
fn table_in_multicolumn_section_threads_in_the_current_column() {
    // Paragraph A carries 14 lines (widow control off: the plain
    // geometric break): 13 in column 1, the 14th opens column 2 (the
    // paginator is in column 2). A table then arrives: the ADV1
    // threading (errata of the T22a degradation, measured on the
    // LibreOffice render of the papers - `TMP\adv1\passo0`) places
    // it in the CURRENT column (x = 4092, the table's -108 offset
    // from the column-2 origin 4200) and the flow after it
    // continues in column 2 - B's line sits at x=4200.
    let cell_para = CellParagraphFlow {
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
        lines: lines(body(), 1),
    };
    let table = TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![3000],
        // L-ENTRY-BT flip: the single row's bt 10 (the `rows` expr
        // moves `cell_para`, so the derived form cannot clone it).
        entry_bt_tw: 10,
        rows: vec![TableRowFlow {
            cells: vec![TableCellFlow {
                paragraphs: vec![cell_para],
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
        }],
        nested: None,
    };
    let mut a = para(lines(body(), 14));
    a.widow_control = false;
    let mut doc = document(vec![a, para(lines(body(), 1))]);
    doc.tables = vec![table];
    doc.blocks = vec![
        FlowBlock::Paragraph(0),
        FlowBlock::Table(0),
        FlowBlock::Paragraph(1),
    ];
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    // The table places in the current column (column 2).
    assert_eq!(pages[0].tables.len(), 1);
    assert_eq!(pages[0].tables[0].left_tw, 4092);
    // B continues in column 2: A's 14th line is in column 2 at 1200,
    // the table's departing cell line anchors at 1510, and B steps to
    // 1510 + round(100+200) + 10 = 1820 - all at x=4200.
    let placed = placed(&pages[0]);
    assert_eq!(placed[13], (4200, 1200), "A's 14th line opens column 2");
    assert_eq!(
        placed[14],
        (4200, 1820),
        "B must flow in column 2 after the table"
    );
}

// --- the box height and the fit stay per-column ------------------------------

#[test]
fn exact_rule_lines_keep_their_rhythm_across_columns() {
    // The T12a exact box is a fixed line height: a 700 tw exact rule
    // steps 700 regardless of the column - the column change only
    // moves the x origin and re-anchors the top. Widow control off:
    // lines 1-5 of the exact paragraph fill column 1 from
    // 1000+560=1560 stepping 700; the 6th opens column 2 at 1560
    // again.
    let exact = LineRule::Exact { twips: 700 };
    let mut para = para(lines(body(), 6));
    para.line_rule = exact;
    para.widow_control = false;
    let pages = run(&document(vec![para]));
    assert_eq!(pages.len(), 1);
    let placed = placed(&pages[0]);
    assert_eq!(placed[0], (1000, 1560));
    assert_eq!(placed[4], (1000, 1560 + 4 * 700));
    assert_eq!(placed[5], (4200, 1560));
}

// --- law L-COLW: unequal column widths (L5-227 round 3) -----------------------

#[test]
fn explicit_unequal_columns_place_each_column_at_its_own_origin() {
    // The section 5 shape of L5-227, reduced to three columns: widths
    // 3290 / 1264 / 2205 with a 40 tw gap (verbatim w:col values).
    // The break of the scale paragraph (w:br type="column") opens
    // column 2 at text_left + 3290 + 40 = 4330 - the origin the
    // LibreOffice golden measures (column starts 0 / 166.5 / 231.7 pt
    // in the real section), not the equal-grid 4200 of rame().
    let mut frame = frame();
    frame.column_count = 3;
    frame.column_widths_tw = vec![3290, 1264, 2205];
    frame.column_gap_tw = 40;
    let mut para = para(lines(body(), 14));
    para.widow_control = false;
    let mut doc = document(vec![para]);
    doc.sections = vec![frame];
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(placed(&pages[0])[13], (4330, 1200));
}

#[test]
fn per_column_gaps_place_column_two_at_width_plus_its_own_space() {
    // L-COLWIDTH (law, measured on LibreOffice and on the L5-187
    // section 5): column k opens at text_left + sum(w_j + space_j) for
    // j < k, each gap being the `w:space` of its own `w:col`. Here
    // col1 = 5233 with space 386 - column 2 opens at 1000 + 5233 + 386
    // = 6619, not at the uniform-gap 1000 + 5233 + 720.
    let mut frame = frame();
    frame.column_count = 2;
    frame.column_widths_tw = vec![5233, 5310];
    frame.column_gap_tw = 720;
    frame.column_gaps_tw = vec![386, 720];
    let mut para = para(lines(body(), 14));
    para.widow_control = false;
    let mut doc = document(vec![para]);
    doc.sections = vec![frame];
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(placed(&pages[0])[13], (6619, 1200));
}

#[test]
fn explicit_column_break_advances_to_the_next_column_top() {
    // L-COLW stage c (verbale §8): a `w:br type="column"` ends the
    // column - the line after the break opens the next column at its
    // own origin and at the column top, on the same page.
    let mut frame = frame();
    frame.column_count = 3;
    frame.column_widths_tw = vec![3290, 1264, 2205];
    frame.column_gap_tw = 40;
    let mut first = line(body());
    first.column_break_after = true;
    let mut para = para(vec![first, line(body()), line(body())]);
    para.widow_control = false;
    let mut doc = document(vec![para]);
    doc.sections = vec![frame];
    let pages = run(&doc);
    assert_eq!(pages.len(), 1);
    assert_eq!(
        placed(&pages[0]),
        vec![(1000, 1200), (4330, 1200), (4330, 1500)]
    );
}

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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the declared-row split law L-ATSPLIT (G3, verbale
//! `TMP\g3\diag-tbl\verbale.md` section (A) - ratifica differita).
//! The fixture arithmetic is the trheight.rs one (A=200, D=100,
//! single=300, bt=10, natural single-line row 310 tw, frame
//! 1000..5000):
//!
//! - a row at the page boundary moves WHOLE (atomic) only under:
//!   (1) `w:cantSplit`; (2) `w:hRule="exact"` (m3exact); (3) no line
//!   of the content fits the residual space (m6b, the progress
//!   rule); (4) ALL the content fits but the inflated atLeast box
//!   does not (atlfit - the T28c law L4 reading, errata: it was
//!   measured only on the floor case);
//! - otherwise (atLeast, content that overflows the residual space)
//!   the row SPLITS line-granularly: every cell places its own
//!   lines while `baseline + D <= bottom`, one line per cell is
//!   enough to split (m6a), the fragment closes at the deepest
//!   line, the continuation re-anchors at the next page top and the
//!   leading `tblHeader` run repeats above it (m5hdr);
//! - the atLeast floor applies to the row's TOTAL height,
//!   distributed over the fragments (m2bigH: fragments
//!   580 + 5260 ~= 6000 tw under H=6000).
//!
//! RED stage: runtime - the declared-box branch of the paginator
//! whole-moves every `w:trHeight` row whose box does not fit,
//! before the line-granular machinery can split it.

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, SectionFrame, TableCellFlow,
    TableFlow, TableRowFlow, TopFloat, paginate,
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

/// One single-column row of `lines` lines with an optional declared
/// height.
fn row(lines: usize, tr_height: Option<TrHeight>) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para(lines)],
            blocks: Vec::new(),
            v_align: VAlign::Top,
            vmerge_host: false,
            vmerge_rows: 0,
            blank: false,
            opens_blank: false,
        }],
        tr_height,
        tbl_header: false,
        cant_split: false,
        keep_with_next: false,
        border_top_tw: 10,
        cells_top_tw: 10,
        // L-EMPTYROW-H: the OWN top - the symmetric fixtures have
        // own == confine.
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

#[test]
fn atleast_overflowing_row_splits_line_granular() {
    // The law: 10 filler rows bring the boundary to 4100; the tall
    // row (6 lines, atLeast 1000 - stack 1800, box 1810) cannot fit
    // its box (4100 + 1810 = 5910 > 5000) but its content OVERFLOWS
    // the residual space - the row splits (probe m0ctrl: the
    // cell-label keeps the lines that fit, the rest continues on
    // the next page). Lines 0 and 1 fit (baselines 4310/4610, +
    // D <= 4990), line 2 (4910 + 100 = 5010) does not: the
    // fragment carries 2 lines (610) and, below its declared height,
    // runs down to the page bottom (L-SPLITFLOOR, R-32: height 890);
    // the continuation re-anchors at the page 2 top with the
    // remaining 4 lines (baselines 1210..2110, height 1210).
    let rows: Vec<TableRowFlow> = (0..10)
        .map(|_| row(1, None))
        .chain([row(6, atleast(1000)), row(1, None)])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2, "the split opens a second page");
    let first = &pages[0].tables[0];
    assert_eq!(first.rows.len(), 11, "the fragment stays on page 1");
    let fragment = &first.rows[10];
    assert_eq!(fragment.row, 10);
    assert_eq!(fragment.top_tw, 4100);
    assert_eq!(fragment.lines.len(), 2, "the lines that fit stay");
    assert!(fragment.split, "the placed piece is a split fragment");
    assert_eq!(
        fragment.height_tw, 890,
        "the fragment runs down to the page bottom"
    );
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 10, "the continuation re-opens the row");
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(
        second.rows[0].lines.len(),
        4,
        "the remaining lines continue"
    );
    assert!(!second.rows[0].split);
    assert!(second.rows[0].continuation);
    assert_eq!(second.rows[0].height_tw, 1210);
    assert_eq!(second.rows[1].row, 11);
    assert_eq!(second.rows[1].top_tw, 2210);
}

#[test]
fn exact_overflowing_row_moves_whole() {
    // Law condition 2 (m3exact): the SAME overflowing shape under
    // `exact` stays atomic - the box (4100 + 1500 = 5600) does not
    // fit, the row moves WHOLE even though its content overflows
    // the residual space (the split is an atLeast/auto behavior).
    let rows: Vec<TableRowFlow> = (0..10)
        .map(|_| row(1, None))
        .chain([row(6, exact(1500)), row(1, None)])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2);
    assert_eq!(
        pages[0].tables[0].rows.len(),
        10,
        "no fragment: the row is atomic"
    );
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 10);
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(second.rows[0].height_tw, 1500);
    assert_eq!(
        second.rows[0].lines.len(),
        6,
        "the row moved with all its lines"
    );
    assert!(!second.rows[0].split);
}

#[test]
fn cantsplit_row_moves_whole() {
    // Law condition 1 (probe m4cantsp): the SAME overflowing shape
    // with `w:cantSplit` stays atomic - the row moves WHOLE to page
    // 2 with all its 6 lines (page 2 closes at the header row
    // alone), exactly like an `exact` row.
    let rows: Vec<TableRowFlow> = (0..10)
        .map(|_| row(1, None))
        .chain([
            {
                let mut tall = row(6, atleast(1000));
                tall.cant_split = true;
                tall
            },
            row(1, None),
        ])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2);
    assert_eq!(
        pages[0].tables[0].rows.len(),
        10,
        "no fragment: the row is atomic"
    );
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 10);
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(second.rows[0].height_tw, 1810);
    assert_eq!(
        second.rows[0].lines.len(),
        6,
        "the row moved with all its lines"
    );
    assert!(!second.rows[0].split);
}

#[test]
fn atleast_floor_rides_the_fragments() {
    // Law m2bigH: the atLeast floor applies to the row's TOTAL
    // height, distributed over the fragments. The tall row (6
    // lines, atLeast 4500 - box 4510) splits at the same boundary:
    // fragment 1 carries the 2 fitting lines and runs down to the
    // page bottom (height 890, L-SPLITFLOOR, R-32), the
    // continuation inherits the box left (4510 - 890 = 3620) - its
    // completion extends to 1000 + 3620 = 4620 (the natural 4-line
    // stack would end at 2210), and the following row anchors
    // below the floor.
    let rows: Vec<TableRowFlow> = (0..10)
        .map(|_| row(1, None))
        .chain([row(6, atleast(4500)), row(1, None)])
        .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0];
    assert_eq!(first.rows.len(), 11);
    assert_eq!(first.rows[10].height_tw, 890);
    assert!(first.rows[10].split);
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 10);
    assert_eq!(second.rows[0].lines.len(), 4);
    assert_eq!(
        second.rows[0].height_tw, 3620,
        "the continuation fragment carries the floor left"
    );
    assert_eq!(second.rows[1].row, 11);
    assert_eq!(
        second.rows[1].top_tw, 4620,
        "the trailing row falls below the extended floor"
    );
}

#[test]
fn a_minimum_height_fits_with_its_bottom_border() {
    // L-ROWBORDER-FIT (R-32, `sonda273.py`, `sonda274.py`): from 4100 the
    // box of an 880 row ends at 4990 and its 10 tw border at 5000. The
    // border of an exact row may hang over.
    let on_page_one = |tr_height: Option<TrHeight>| {
        let filler = (0..10).map(|_| row(1, None));
        let rows = filler.chain([row(1, tr_height)]).collect();
        run(&doc(vec![table(rows)]))[0].tables[0].rows.len()
    };
    assert_eq!(on_page_one(atleast(880)), 11);
    assert_eq!(on_page_one(atleast(881)), 10, "no room for the border");
    assert_eq!(on_page_one(exact(900)), 11);
    assert_eq!(on_page_one(exact(901)), 10);
}

#[test]
fn a_split_fragment_stops_at_its_declared_height() {
    // L-SPLITFLOOR (R-32): the declared 700 (box 710) ends before the
    // page bottom, and the rest of the row keeps its own lines only. A
    // declared height the lines already pass changes nothing.
    for (declared, height) in [(700, 710), (400, 610)] {
        let rows: Vec<TableRowFlow> = (0..10)
            .map(|_| row(1, None))
            .chain([row(6, atleast(declared)), row(1, None)])
            .collect();
        let pages = run(&doc(vec![table(rows)]));
        assert_eq!(pages[0].tables[0].rows[10].height_tw, height);
        assert_eq!(pages[1].tables[0].rows[0].height_tw, 1210);
    }
}

#[test]
fn atleast_split_fragment_repeats_the_header_run() {
    // Law m5hdr: the leading `tblHeader` run repeats ABOVE the
    // continuation fragment of a split row. Header + 9 fillers
    // bring the boundary to 4100; the tall row (6 lines, atLeast
    // 1000) splits with 2 lines on page 1; page 2 re-opens with
    // the header copy at the table top and the continuation below
    // it (4 lines, baselines 1520..2420, height 1210).
    let rows: Vec<TableRowFlow> = std::iter::once({
        let mut header = row(1, None);
        header.tbl_header = true;
        header
    })
    .chain((0..9).map(|_| row(1, None)))
    .chain([row(6, atleast(1000)), row(1, None)])
    .collect();
    let pages = run(&doc(vec![table(rows)]));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0];
    assert_eq!(first.rows.len(), 11);
    assert!(first.rows[10].split, "the tall row splits");
    assert_eq!(first.rows[10].lines.len(), 2);
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 0, "the header repeats");
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(
        second.rows[1].row, 10,
        "the continuation follows the header"
    );
    assert_eq!(second.rows[1].top_tw, 1310);
    assert_eq!(second.rows[1].lines.len(), 4);
    assert!(!second.rows[1].split);
    // Fixture-expectation note: the `continuation` flag marks a
    // PAGE-TOP re-open only - a fragment anchoring below a repeated
    // header copy keeps it false (the pre-existing LARGE convention,
    // unchanged by L-ATSPLIT; the m5hdr law is about the header
    // repeating ABOVE the fragment, which the assertions above pin).
    assert!(!second.rows[1].continuation);
    assert_eq!(second.rows[1].height_tw, 1210);
}

/// Ten filler rows (the boundary at 4100), then a six-line row with a
/// bottom cell margin: the lines and the height of its first piece.
fn first_piece(margin: i32, tr_height: Option<TrHeight>) -> (usize, i32, usize) {
    let mut tall = row(6, tr_height);
    tall.margin_bottom_tw = margin;
    let rows = (0..10).map(|_| row(1, None)).chain([tall]).collect();
    let pages = run(&doc(vec![table(rows)]));
    let piece = &pages[0].tables[0].rows[10];
    let rest = &pages[1].tables[0].rows[0];
    (piece.lines.len(), piece.height_tw, rest.lines.len())
}

#[test]
fn a_split_row_keeps_its_bottom_margin_on_the_page() {
    // L-SPLITMARGIN (R-32, probe 129): the piece left on the page ends
    // with the bottom cell margin, and the lines leave room for it.
    // The page takes the text down to 4990; line 1 ends at 4710.
    assert_eq!(first_piece(0, None), (2, 610, 4));
    assert_eq!(first_piece(200, None), (2, 810, 4), "the margin is drawn");
    assert_eq!(first_piece(280, None), (2, 890, 4), "the last fit");
    assert_eq!(first_piece(300, None), (1, 610, 5), "line 1 has no room");
    // A declared height still runs the piece down to the page bottom.
    assert_eq!(first_piece(300, atleast(1300)), (1, 890, 5));
}

#[test]
fn a_margin_overflow_cuts_every_cell_even_beside_an_empty_one() {
    // L-SPLITMARGIN on a row with an empty cell (the real L4-101): line
    // 1 of the first cell, with its spacing after, fits the page but not
    // the margin. The row is cut across; the later cell keeps its line.
    let mut tall = row(2, None);
    tall.margin_bottom_tw = 200;
    tall.has_empty_cell = true;
    tall.cells[0].paragraphs[0].spacing_after_tw = 100;
    let mut later = tall.cells[0].clone();
    later.paragraphs = vec![cell_para(1)];
    tall.cells.push(later);
    let rows = (0..10).map(|_| row(1, None)).chain([tall]).collect();
    let mut table = table(rows);
    table.grid = vec![3000, 3000];
    let pages = run(&doc(vec![table]));
    let cells: Vec<usize> = pages[0].tables[0].rows[10]
        .lines
        .iter()
        .map(|line| line.cell)
        .collect();
    assert_eq!(cells, [0, 1], "one line of each cell stays");
}

/// The lines each cell of a last row keeps on the page: the row starts at
/// 4100, a line takes 300 and the text may run down to 4990.
fn kept(cells: Vec<TableCellFlow>, tr_height: Option<TrHeight>) -> Option<Vec<usize>> {
    kept_by(cells, tr_height, None)
}

fn kept_by(
    cells: Vec<TableCellFlow>,
    tr_height: Option<TrHeight>,
    top_float: Option<TopFloat>,
) -> Option<Vec<usize>> {
    let mut last = row(1, tr_height);
    let count = cells.len();
    last.has_empty_cell = cells.iter().any(|cell| cell.blank);
    last.cells = cells;
    let rows = (0..10).map(|_| row(1, None)).chain([last]).collect();
    let mut table = table(rows);
    table.grid = vec![3000; count];
    table.top_float = top_float;
    let pages = run(&doc(vec![table]));
    let piece = pages[0].tables[0].rows.get(10)?;
    let lines = |cell| piece.lines.iter().filter(|l| l.cell == cell).count();
    Some((0..count).map(lines).collect())
}

fn cell(lines: usize, after: i32) -> TableCellFlow {
    let mut cell = row(lines, None).cells.remove(0);
    cell.paragraphs[0].spacing_after_tw = after;
    cell
}

#[test]
fn a_finished_cell_reads_its_after_beside_one_that_goes_on() {
    // L-SPLITLAST (R-32, `sonda299.py`): the after that does not fit takes
    // the last line along, whether another cell is cut or not.
    assert_eq!(kept(vec![cell(2, 200), cell(6, 0)], None), Some(vec![2, 2]));
    assert_eq!(kept(vec![cell(2, 400), cell(6, 0)], None), Some(vec![1, 2]));
    assert_eq!(kept(vec![cell(1, 900), cell(6, 0)], None), Some(vec![1, 2]));
}

#[test]
fn a_cell_that_cannot_open_moves_the_whole_row() {
    // L-OPENWHOLE (R-32, `sonda459.py`, `sonda460.py`): the row stays whole
    // when a cell has no room for its first line, whatever the others placed.
    let opens_at = |before: i32| {
        let mut cell = cell(2, 0);
        cell.paragraphs[0].spacing_before_tw = before;
        cell
    };
    for height in [None, atleast(300)] {
        assert_eq!(
            kept(vec![cell(6, 0), opens_at(500)], height),
            Some(vec![2, 1])
        );
        assert_eq!(kept(vec![cell(6, 0), opens_at(700)], height), None);
        assert_eq!(
            kept(vec![cell(1, 0), opens_at(700), cell(6, 0)], height),
            None
        );
    }
}

#[test]
fn an_empty_cell_alone_does_not_split_a_minimum_height() {
    // L-EMPTYSPLIT (R-32, the last row of L2-031, page 1): the text all
    // fits and only the empty cell runs over, by the lead of its line
    // rule. There is nothing to split, so the minimum height moves whole.
    let mut blank = cell(1, 570);
    blank.blank = true;
    blank.paragraphs[0].line_rule = LineRule::Auto { line: 276 };
    assert_eq!(kept(vec![blank, cell(1, 0)], atleast(300)), None);
}

#[test]
fn every_paragraph_of_a_cell_reads_its_own_after() {
    // L-SPLITLAST (R-32, `sonda300.py`): the last line of a paragraph in
    // the middle of the cell goes with its after too, and no line is lost.
    let cut = |after: i32| {
        let mut two = cell(2, after);
        two.paragraphs.push(cell_para(3));
        let mut last = row(1, None);
        last.cells = vec![two, cell(6, 0)];
        let rows = (0..10).map(|_| row(1, None)).chain([last]).collect();
        let mut table = table(rows);
        table.grid = vec![3000; 2];
        let pages = run(&doc(vec![table]));
        let lines = |page: usize, row: usize| {
            let lines = &pages[page].tables[0].rows[row].lines;
            let first = lines.iter().filter(|l| l.cell == 0);
            first.map(|l| (l.paragraph, l.line)).collect::<Vec<_>>()
        };
        (lines(0, 10), lines(1, 0))
    };
    let second = vec![(1, 0), (1, 1), (1, 2)];
    assert_eq!(cut(200), (vec![(0, 0), (0, 1)], second.clone()));
    assert_eq!(cut(400), (vec![(0, 0)], [vec![(0, 1)], second].concat()));
}

#[test]
fn a_following_paragraph_opens_with_its_after() {
    // L-SPLITLAST (`sonda300.py`): the first line of the second paragraph
    // ends at 4710; it stays only with the after of its own paragraph.
    let opens = |after: i32| {
        let mut two = cell(1, 0);
        two.paragraphs.push(cell(3, after).paragraphs.remove(0));
        kept(vec![two, cell(6, 0)], None)
    };
    assert_eq!(opens(200), Some(vec![2, 2]));
    assert_eq!(opens(400), Some(vec![1, 2]));
    // Only the last one of the cell (`sonda305.py`, the real L5-229).
    let mut three = cell(1, 0);
    three.paragraphs.push(cell(3, 400).paragraphs.remove(0));
    three.paragraphs.push(cell_para(1));
    assert_eq!(kept(vec![three, cell(6, 0)], None), Some(vec![2, 2]));
}

#[test]
fn a_minimum_height_that_runs_over_the_page_ignores_the_after() {
    // L-SPLITLAST (`sonda301.py`, the real L4-149): the piece runs down to
    // the page bottom anyway, so a line needs only its own room.
    let cells = || vec![cell(2, 400), cell(6, 0)];
    assert_eq!(kept(cells(), atleast(300)), Some(vec![1, 2]));
    assert_eq!(kept(cells(), atleast(1500)), Some(vec![2, 2]));
}

#[test]
fn a_floating_table_leaves_no_line_alone() {
    // L-FLOATWIDOW (R-32, `sonda304.py`): in a floating table a paragraph
    // leaves two lines on each page, or moves; a cell that keeps nothing
    // takes its row along. Two lines have room.
    let float = Some(TopFloat {
        x_tw: 0,
        y_tw: 0,
        x_page: false,
        y_page: false,
        page_height_tw: 6000,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    });
    let after_one = |lines: usize| {
        let mut cell = cell(1, 0);
        cell.paragraphs.push(cell_para(lines));
        cell
    };
    let floating = |cells| kept_by(cells, None, float);
    assert_eq!(floating(vec![cell(5, 0), cell(1, 0)]), Some(vec![2, 1]));
    assert_eq!(floating(vec![cell(3, 0), cell(1, 0)]), None, "three lines");
    // The second paragraph would leave a line on this page.
    assert_eq!(floating(vec![after_one(4), cell(1, 0)]), Some(vec![1, 1]));
    assert_eq!(kept(vec![after_one(4), cell(1, 0)], None), Some(vec![2, 1]));
    // A page the row itself opens follows the rule too: thirteen lines
    // have room, and the fifth paragraph of three would leave one there.
    let mut long = cell(3, 0);
    long.paragraphs = (0..9).map(|_| cell_para(3)).collect();
    let mut table = table(vec![row(1, None)]);
    table.rows[0].cells = vec![long, cell(1, 0)];
    table.grid = vec![3000; 2];
    table.top_float = float;
    let pages = run(&doc(vec![table]));
    let first = |page: &layout::Page| {
        let lines = page.tables[0].rows[0].lines.iter();
        lines.filter(|l| l.cell == 0).count()
    };
    assert_eq!(pages.iter().map(first).collect::<Vec<_>>(), [12, 12, 3]);
    let mut off = cell(3, 0);
    off.paragraphs[0].widow_control = false;
    assert_eq!(floating(vec![off, cell(1, 0)]), Some(vec![2, 1]));
}

/// Page 1 keeps the first count of lines of a last row of one cell; the
/// rows of page 2 as (row, height, lines). A row of 300 follows.
fn one_cell(
    lines: usize,
    after: i32,
    height: Option<TrHeight>,
) -> (usize, Vec<(usize, i32, usize)>) {
    let mut last = row(1, height);
    last.cells = vec![cell(lines, after)];
    let rows = (0..10).map(|_| row(1, None)).chain([last, row(1, None)]);
    let pages = run(&doc(vec![table(rows.collect())]));
    let next = pages[1].tables[0].rows.iter();
    (
        pages[0].tables[0].rows[10].lines.len(),
        next.map(|r| (r.row, r.height_tw, r.lines.len())).collect(),
    )
}

#[test]
fn a_row_of_one_cell_reads_its_after_too() {
    // L-SPLITLAST (R-32, `sonda387.py`): line 1 ends at 4710, the page at
    // 4990; without a minimum height the last line goes with its after.
    let (kept, next) = one_cell(2, 400, None);
    assert_eq!((kept, next[0].0, next[0].2), (1, 10, 1));
    // A minimum the first line reaches alone changes nothing.
    assert_eq!(one_cell(2, 400, atleast(200)).0, 1);
}

#[test]
fn a_minimum_height_lets_the_after_of_one_cell_fall() {
    // L-ONECELL (R-32, `sonda387.py`, the real L4-163): the minimum runs
    // past the first line, so the text stays and the after is lost.
    let (kept, next) = one_cell(2, 400, atleast(500));
    assert_eq!((kept, next[0].0), (2, 11), "no empty piece");
    // What the page does not hold of the minimum goes on, and only that.
    let (kept, next) = one_cell(2, 400, atleast(1000));
    assert_eq!((kept, next[0].0, next[0].2, next[1].0), (2, 10, 0, 11));
    assert!(next[0].1 < 300, "{next:?}");
    // A line alone stays on the page either way.
    assert_eq!(one_cell(1, 900, atleast(700)).1[0].0, 11);
    assert_eq!(one_cell(1, 900, atleast(100)).1[0].0, 10);
}

#[test]
fn a_later_cell_that_stops_between_two_paragraphs_keeps_the_line() {
    // L-CLEANCUT (R-32, `sonda388.py`, the real L4-101): the page holds two
    // lines and no after of 400. The cell behind stops between two of its
    // paragraphs and goes on: the last line of the first one stays.
    let mut two = cell(2, 400);
    two.paragraphs.push(cell_para(3));
    let singles = |count: usize| {
        let mut singles = cell(1, 0);
        singles.paragraphs = vec![cell_para(1); count];
        singles
    };
    let cut = |cells: [&TableCellFlow; 2]| kept(cells.map(Clone::clone).to_vec(), None);
    assert_eq!(cut([&two, &singles(4)]), Some(vec![2, 2]));
    // Before it, finished, or in the middle of a paragraph it does nothing.
    assert_eq!(cut([&singles(4), &two]), Some(vec![2, 1]));
    assert_eq!(cut([&two, &singles(2)]), Some(vec![1, 2]));
    assert_eq!(cut([&two, &cell(6, 0)]), Some(vec![1, 2]));
}

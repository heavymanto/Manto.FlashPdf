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

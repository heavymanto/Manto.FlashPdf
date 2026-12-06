// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! N2-7b (campaign DOCX-NEW2 residuals, the large-document p16 split,
//! `TMP\docx-new2\verbale-n2-7.md` - black-box evidence: the trHeight
//! sweep `n27_sonda18/19`, no LibreOffice source read): the split
//! reserve law. A line of a table row is admitted on the page only
//! when ONE ASCENT of room remains below its box - the fragment of a
//! split row never ends flush against the page floor.
//!
//! Measured on the real namespace table (11 pt): LibreOffice keeps
//! the row's second line while its bottom + A <= floor and moves it
//! at bottom + A > floor; our engine admitted it at bottom <= floor
//! alone - one ascent too deep. The reconciliation is exact at 11 pt
//! (our switch at line top 705.95 minus A 164 tw = 697.75 = the
//! LibreOffice switch 697.85, 2 tw) and consistent at 8 pt within
//! the ink-top observable.
//!
//! Fixture arithmetic (the trheight.rs convention): A=200, D=100,
//! single=300, bt=10, frame [1000, 5000]. A tall atLeast row above
//! sets the split row's top; the second line's bottom is
//! top + 610, so the reserve boundary sits at top = 4190
//! (bottom 4800 + A 200 = 5000 = the floor, admitted) and the
//! refusal at top = 4200 (bottom 4810 + 200 = 5010 > 5000, the line
//! moves to the next page).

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
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 6000,
        column_count: 1,
        column_gap_tw: 0,
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    }
}

fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        descent_pt: 5.0,
        single_tw: 300,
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
    }
}

fn cell_para(lines: usize) -> CellParagraphFlow {
    CellParagraphFlow {
        line_rule: single(),
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

fn row(lines: usize, tr_height: Option<TrHeight>) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para(lines)],
            blocks: Vec::new(),
            v_align: VAlign::Top,
        }],
        tr_height,
        tbl_header: false,
        border_top_tw: 10,
        border_bottom_tw: 10,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
    }
}

fn atleast(val: i32) -> Option<TrHeight> {
    Some(TrHeight {
        val: Twips::new(val),
        rule: HeightRule::AtLeast,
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
        rows,
        nested: None,
    }
}

fn doc(tables: Vec<TableFlow>) -> Document {
    Document {
        textboxes: Vec::new(),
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

/// The split row's top = 1010 + H of the tall row above.
fn doc_with_split_row_at(tall_h: i32) -> Document {
    doc(vec![table(vec![row(1, atleast(tall_h)), row(2, None)])])
}

#[test]
fn the_split_fragment_reserves_one_ascent_below_its_last_line() {
    // Top 4200: the second line's bottom is 4810 - it FITS the floor
    // (5000) under the bare box rule, but one ascent of room does not
    // remain below it (4810 + 200 = 5010 > 5000). LibreOffice moves
    // the line to the next page: the row splits, page 1 keeps the
    // first line only.
    let pages = run(&doc_with_split_row_at(3190));
    assert_eq!(pages.len(), 2, "the row splits: the second line moves");
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[1].lines.len(), 1, "page 1 keeps line 1 only");
    assert!(placed.rows[1].split);
    let next = &pages[1].tables[0];
    assert_eq!(
        next.rows[0].lines.len(),
        1,
        "page 2 carries the continuation"
    );
    assert!(next.rows[0].continuation);
}

#[test]
fn the_reserve_admits_the_line_at_the_exact_boundary() {
    // Top 4180: the second line's bottom is 4790 and one ascent
    // below it lands exactly on the band-adjusted floor (4790 + 200
    // = 4990 = 5000 - the row's own 10 tw bottom filetto, the
    // L-SPLIT-BAND law): the line stays, the row completes on one
    // page.
    let pages = run(&doc_with_split_row_at(3170));
    assert_eq!(pages.len(), 1, "the row completes: the reserve is met");
    let placed = &pages[0].tables[0];
    assert_eq!(placed.rows[1].lines.len(), 2);
    assert!(!placed.rows[1].split);
    // The second line's baseline: top 4180 + bt 10 + A 200 + step 300.
    assert_eq!(placed.rows[1].lines[1].baseline_tw, 4690);
}

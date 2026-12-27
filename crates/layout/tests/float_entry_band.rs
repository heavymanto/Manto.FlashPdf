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

//! G3 (law L-FLOAT-Y-ENTRY, `TMP\g3\wt-floaty\` - the ENTRY-BT lotto
//! 22 unmasking on L4-169): the OPENING boundary of a top-level
//! floating table consumes the departing row's CELLS-bottom band.
//!
//! The L4-169 falsification (`TMP\g3\wt-entrybt\falsifica-l4169b.txt`
//! and this lot's `band-test.txt`): the float (`tblpPr
//! vertAnchor="text" tblpY="422"`) follows a TABLE, and its first
//! row's words sit exactly `B` twips above the golden master, where
//! `B` is the max of the preceding table's LAST ROW cells' effective
//! bottom borders - the mutation matrix is linear on four points
//! plus the inheritance control:
//!
//! | last-row cells' bottoms | LO's band |
//! |---|---|
//! | sz2 + sz4 (the document) | 10 |
//! | nil + sz4 | 10 |
//! | sz2 + nil | 5 |
//! | nil + nil | 0 |
//! | absent + absent | 10 (the inherited table side) |
//! | sz8 + sz8 | 20 |
//!
//! The band reads the CELLS' effective sides - a declared side
//! carries verbatim (`nil` suppresses), an absent side inherits the
//! boundary the row faces - NOT the aggregate `border_bottom_tw`
//! (whose table-side seed would read 10 on the nil+nil shape where
//! LibreOffice reads 0). The `tblpY` application itself is exact
//! (the sweep y0..y1600 keeps the dy constant), the entry
//! consumption is exact (ENTRY-BT), and the exit mutations of the
//! preceding table (dropped tail paragraphs, doubled mark size,
//! explicit after) move both engines identically - the band is the
//! only missing term. The `y_page` anchor keeps its page-absolute
//! reading (no flow, no band) and a split float's continuation
//! keeps the plain area top (L-TBLROW-CONT).

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, SectionFrame, TableCellFlow,
    TableFlow, TableRowFlow, TopFloat, paginate,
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

/// One row: `bt` the top filetto, `bb` the aggregate bottom band,
/// `cb` the CELLS-bottom band (the law's quantity).
fn row(bt: i32, bb: i32, cb: i32) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para()],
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
        border_top_tw: bt,
        cells_top_tw: bt,
        own_border_top_tw: bt,
        cells_own_top_tw: bt,
        border_bottom_tw: bb,
        cells_bottom_tw: cb,
        margin_top_tw: 0,
        margin_bottom_tw: 0,
        has_empty_cell: false,
        anchor_footprint_tw: None,
    }
}

fn table(rows: Vec<TableRowFlow>, top_float: Option<TopFloat>) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![6000],
        entry_bt_tw: rows.first().map(|r| r.border_top_tw).unwrap_or(0),
        rows,
        nested: None,
    }
}

/// An in-flow table (the departing host) followed by a text-anchored
/// float (`tblpY` 76): the L4-169 shape distilled.
fn doc(host_rows: Vec<TableRowFlow>, float_rows: Vec<TableRowFlow>, float: TopFloat) -> Document {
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
        tables: vec![table(host_rows, None), table(float_rows, Some(float))],
        blocks: vec![FlowBlock::Table(0), FlowBlock::Table(1)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

#[test]
fn the_float_open_consumes_the_departing_cells_bottom_band() {
    // The host row places at the area top: content top 1010, baseline
    // 1210, its departing unit's exit 1310 (baseline + D 100). The
    // float's fresh text-anchored open shifts by `tblpY` 76 AND the
    // departing row's cells-bottom band 30: boundary 1416, content
    // top 1426 (the entry 10), baseline 1626. The pre-law walk read
    // the boundary without the band (1386, baseline 1596) - the
    // L4-169 -0.50 pt on the float's first row.
    let float = TopFloat {
        x_tw: 0,
        y_tw: 76,
        x_page: false,
        y_page: false,
        page_height_tw: 6000,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    };
    let pages = run(&doc(vec![row(10, 10, 30)], vec![row(10, 10, 0)], float));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[1];
    assert_eq!(
        placed.rows[0].lines[0].baseline_tw, 1626,
        "the float's open consumes the departing row's cells-bottom band (L-FLOAT-Y-ENTRY)"
    );
}

#[test]
fn a_nil_cells_bottom_band_consumes_nothing() {
    // The pbnil shape: the host's last-row cells declare `nil`
    // bottoms under a table-side bottom (the aggregate
    // `border_bottom_tw` still reads 10) - LibreOffice's band is 0
    // and so is the walk's. The float opens at the plain exit plus
    // `tblpY`: boundary 1386, baseline 1596 - the aggregate must NOT
    // leak into the band.
    let float = TopFloat {
        x_tw: 0,
        y_tw: 76,
        x_page: false,
        y_page: false,
        page_height_tw: 6000,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    };
    let pages = run(&doc(vec![row(10, 10, 0)], vec![row(10, 10, 0)], float));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[1];
    assert_eq!(
        placed.rows[0].lines[0].baseline_tw, 1596,
        "a nil cells-bottom band (the pbnil shape) never moves the float"
    );
}

#[test]
fn a_page_anchored_float_never_reads_the_flow_band() {
    // The `y_page` twin: the opening boundary IS `tblpY` (page
    // absolute, L-PGFLOAT) - the departing row's band never enters a
    // page-absolute anchor. Baseline 500 + entry 10 + A 200 = 710
    // with the same host that carries the 30-tw band.
    let float = TopFloat {
        x_tw: 0,
        y_tw: 500,
        x_page: false,
        y_page: true,
        page_height_tw: 6000,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    };
    let pages = run(&doc(vec![row(10, 10, 30)], vec![row(10, 10, 0)], float));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[1];
    assert_eq!(
        placed.rows[0].lines[0].baseline_tw, 710,
        "the page-anchored float keeps its page-absolute boundary (no band)"
    );
}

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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-TBLROW-CONT, the y_page extension, `TMP\g3\wt-ypage\` -
//! the rowfit-bottom follow-up 1): the `tblpY` shift of a top-level
//! floating table belongs to the GENUINE opening only - EVERY resumed
//! stint of the table anchors at the plain in-flow boundary, the
//! `vertAnchor` frame never re-applies.
//!
//! The founding evidence (the passo 0 probes, LO 26.8 headless with a
//! dedicated profile): a page-anchored float (`tblpY` 36 pt, 120
//! single-line rows) opens at 38.45 and its continuation pages anchor
//! at 74.45 - the TEXT AREA TOP, not `tblpY` and not the physical page
//! top (with `w:pgMar w:top=2000` the continuation moves to 102.45:
//! it follows the margin). The same area top holds for `vertAnchor
//! ="margin"` (74.45 both) and for the REPEATED HEADER COPY of a
//! split floating table (74.45 for page and text anchors alike) - the
//! copy leads the resumed stint, so it inherits its anchor. Our
//! pre-law walk anchored the page-float continuation and header copy
//! at the page-absolute `tblpY` (36.35/120.35 on the probes, 171.2 on
//! the L2-042 golden against its 72.2) and the text-float header copy
//! at area-top + `tblpY` (108.35 against LO's 74.45) - the code
//! comment citing "the L2-042 golden's continuations" as proof of the
//! page-absolute re-anchor was contradicted by the golden itself (and
//! by `wt-tblrow\l2042_pitch.py`).
//!
//! The L-ROWFIT-BOTTOM scope is unchanged: the translated body-area
//! limit marks the GENUINE page-anchored opening only (`!reopened`,
//! `!header_copy` - `y_page_anchor`), a resumed stint keeps the
//! ordinary text bottom.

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

/// A=200, D=100, single=300 (the tables.rs body).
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

fn row(header: bool) -> TableRowFlow {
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
        tbl_header: header,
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

fn doc(rows: Vec<TableRowFlow>, top_float: Option<TopFloat>) -> Document {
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
        tables: vec![table(rows, top_float)],
        blocks: vec![FlowBlock::Table(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

/// The law: a PAGE-anchored float (`tblpY` 1500, page height 6000) of
/// sixteen 310-tw rows. The GENUINE opening keeps the page-absolute
/// anchor (row 0 top 1500, baseline 1710) and the L-ROWFIT-BOTTOM
/// translated limit (min(1500+4000, 6000) = 5500) keeps rows 0..11 -
/// row 11's content bottom 5730 sits below the 5000 text bottom. The
/// continuation stint anchors at the PLAIN AREA TOP: row 12 top 1000,
/// baseline 1210 - the `tblpY` frame never re-applies. The pre-law
/// walk re-anchored the stint at `tblpY` (baseline 1710) - the
/// L2-042 golden's 171.2-vs-72.2 signature.
#[test]
fn page_float_continuation_anchors_at_the_area_top() {
    let float = TopFloat {
        x_tw: 0,
        y_tw: 1500,
        x_page: false,
        y_page: true,
        page_height_tw: 6000,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    };
    let pages = run(&doc(vec![row(false); 16], Some(float)));
    assert_eq!(pages.len(), 2, "twelve translated rows + four resumed");
    let first = &pages[0].tables[0];
    assert_eq!(first.rows.len(), 12, "the translated limit keeps row 11");
    assert_eq!(
        first.rows[0].lines[0].baseline_tw, 1710,
        "the GENUINE opening keeps the page-absolute tblpY (L-PGFLOAT)"
    );
    assert!(
        first.rows[11].top_tw + first.rows[11].height_tw > 5000,
        "the kept rows live below the ordinary text bottom (L-ROWFIT-BOTTOM)"
    );
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 12);
    assert_eq!(
        second.rows[0].lines[0].baseline_tw, 1210,
        "the continuation anchors at the plain area top - no tblpY (L-TBLROW-CONT y_page)"
    );
}

/// The header-copy arm of the same law: a PAGE-anchored float whose
/// row 0 is `tblHeader` (24 rows: header + 23 body). Page 1 keeps the
/// translated cut (rows 0..11); page 2 re-opens with the REPEATED
/// HEADER COPY leading the resumed stint - the copy anchors at the
/// plain area top (top 1000, like the in-flow T28c law L5), never at
/// the page-absolute `tblpY` (the pre-law arm read 1500). The body
/// continues below the copy (row 12 at 1310).
#[test]
fn page_float_header_copy_anchors_at_the_area_top() {
    let float = TopFloat {
        x_tw: 0,
        y_tw: 1500,
        x_page: false,
        y_page: true,
        page_height_tw: 6000,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    };
    let rows: Vec<TableRowFlow> = std::iter::once(row(true))
        .chain((0..23).map(|_| row(false)))
        .collect();
    let pages = run(&doc(rows, Some(float)));
    assert!(pages.len() >= 2, "the 24 rows split");
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 0, "the header repeats");
    assert_eq!(
        second.rows[0].top_tw, 1000,
        "the header copy leads the resumed stint at the plain area top"
    );
    assert_eq!(second.rows[1].row, 12, "the body continues after the copy");
    assert_eq!(second.rows[1].top_tw, 1310);
}

/// The text-anchored twin of the header-copy arm (the arm-3 leak): a
/// `vertAnchor="text"` float (`tblpY` 1500) with a `tblHeader` row 0.
/// The genuine opening shifts (row 0 top 2500, the T28x-f law TF2)
/// and page 1 keeps rows 0..7 against the ordinary bottom; the
/// resumed page's header copy anchors at the PLAIN area top (top
/// 1000) - the pre-law walk gave the copy the opening's shift (2500,
/// the LO probe read 108.45 against 74.45 on the same shape).
#[test]
fn text_float_header_copy_anchors_at_the_area_top() {
    let float = TopFloat {
        x_tw: 0,
        y_tw: 1500,
        x_page: false,
        y_page: false,
        page_height_tw: 6000,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    };
    let rows: Vec<TableRowFlow> = std::iter::once(row(true))
        .chain((0..23).map(|_| row(false)))
        .collect();
    let pages = run(&doc(rows, Some(float)));
    assert!(pages.len() >= 2, "the 24 rows split");
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 0, "the header repeats");
    assert_eq!(
        second.rows[0].top_tw, 1000,
        "the text-float header copy anchors at the plain area top - no tblpY"
    );
    assert_eq!(second.rows[1].row, 8, "the body continues after the copy");
    assert_eq!(second.rows[1].top_tw, 1310);
}

/// The margin/text twin (pin, already the law): a plain continuation
/// fragment of a `vertAnchor="margin"` float (`y_page` false) anchors
/// at the plain area top - the LO margin probes read 74.45 on every
/// continuation page, and the guard's text arm already implements it.
/// This pins the semantics the y_page extension generalizes.
#[test]
fn margin_float_continuation_anchors_at_the_area_top() {
    let float = TopFloat {
        x_tw: 0,
        y_tw: 1500,
        x_page: false,
        y_page: false,
        page_height_tw: 6000,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    };
    let pages = run(&doc(vec![row(false); 16], Some(float)));
    assert_eq!(pages.len(), 2, "eight shifted rows + eight resumed");
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 8);
    assert_eq!(
        second.rows[0].lines[0].baseline_tw, 1210,
        "the non-page continuation anchors at the plain area top"
    );
}

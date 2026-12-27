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

//! G3 (laws L-TBLROW-STACK + L-TBLROW-CONT, `TMP\g3\wt-tblrow\` - the
//! diag-c10 law 5, L4-121): the two residual signatures of the
//! TBL-HEADER-PITCH lead.
//!
//! L-TBLROW-STACK: the trailing lead an `auto N > 240` cell paragraph
//! contributes to the ROW's content bottom reads the DOCUMENT-DEFAULT
//! single (`trunc((N - 240)/240 * S)`, `TableFlow::exit_single_tw`) on
//! EVERY row - interior and last alike - not the full font-proportional
//! extra of the cell's own single. The L4-121 matrix (passo0e..0s):
//! TNR@10 cells at `auto 360` pitch 357 tw in LibreOffice against our
//! 346 - the +11 tw is exactly `trunc(120/240 * 253) - trunc(120/240 *
//! 231)`; the sweep (N = 240..480, two fixture families) fits
//! `single(cell) + trunc((N-240)/240 * S)` within LO's own +-2 tw
//! quantization at every point, and the lead is font-free (Arial 10,
//! TNR 9.5/12 all carry the same E at one default size) and moves only
//! with the paragraph STYLE chain's size (pStyle sz 44 doubles it;
//! docDefaults, the mark, the cs font, the theme and every border,
//! grid, snapToGrid and cellMar mutation are inert - the passo0g/i/j/k
//! falsification battery). The intra-paragraph and the paragraph-to-
//! paragraph steps inside the cell KEEP the cell-single extra (the
//! v15/r1 two-line and two-paragraph probes: LO intra 346 both), and a
//! mark-only cell keeps the EMPTYCELL-BOX law (the r2b probe: LO =
//! `trunc(N * single(mark)/240)`, no S lead). The interior-full-extra
//! reading of L-LINEXIT-CELL was an S~single artifact of its founding
//! documents (the vmergefix adjudication already measured `single + S`
//! on every text row and declared the row-height seat out of its
//! scope - this law is that finding implemented).
//!
//! L-TBLROW-CONT: the CONTINUATION pages of a split floating table
//! anchor their first row at the plain text-area top - the `tblpY`
//! shift belongs to the OPENING boundary only (T28x-f law TF2), never
//! to a resumed fragment. The L4-121 bisect (passo0l/q): tbl1 carries
//! `w:tblpPr ... w:tblpY="76"` and every continuation page sits
//! exactly 76 tw (3.80 pt) lower in our render; the same table with
//! the tblpPr removed matches to 0.00, and the vMerge / vAlign /
//! trHeight mutations are inert. The y_page twin keeps its documented
//! continuation reading (the area top) - the guard now implements it.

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

fn cell_para(lines: usize, rule: LineRule, lead: i32) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: lead,
        contextual_spacing: false,
        style_id: None,
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: rule,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        lines: (0..lines).map(|_| cell_line()).collect(),
    }
}

fn row(rule: LineRule, lead: i32) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![cell_para(1, rule, lead)],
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
        entry_bt_tw: (rows).first().map(|r| r.border_top_tw).unwrap_or(0),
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

#[test]
fn interior_rows_carry_the_default_single_lead() {
    // Three `auto 480` rows over a document default of 480 tw (the
    // discriminating value: the cell's own single is 300, so the
    // full-extra reading and the S reading differ by 180 tw). Row 0
    // anchors at the area top: content top 1010, baseline 1210, and
    // its content bottom carries the S lead
    // `trunc((480-240)/240 * 480)` = 480: 1210 + D 100 + 480 = 1790,
    // height 10 + A 200 + D 100 + 480 = 790. Row 1 re-anchors at
    // 1790 (content top 1800, baseline 2000), row 2 at 2580
    // (baseline 2790) - every interior step identical to the last
    // row's law. The pre-law interior seat read the full cell extra
    // (trunc(240/240*300) = 300): row 1 landed at 1820 - the L4-121
    // +0.55 pt per row.
    let pages = run(&doc(vec![row(LineRule::Auto { line: 480 }, 480); 3], None));
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(
        placed.rows[0].height_tw, 790,
        "the interior row's trailing lead is the S formula, once below the ink"
    );
    assert_eq!(
        placed.rows[1].lines[0].baseline_tw, 2000,
        "row 1 re-anchors below row 0's S lead (L-TBLROW-STACK)"
    );
    assert_eq!(
        placed.rows[2].lines[0].baseline_tw, 2790,
        "every row carries the same law - interior and last alike"
    );
}

#[test]
fn the_lead_reads_each_paragraphs_own_style_chain_single() {
    // G3 (law L-TBLROW-STACK-bis, the L4-082 regression): the S the
    // trailing lead reads is a PER-PARAGRAPH property - the
    // standard-metrics single at the paragraph's STYLE-CHAIN size,
    // not the document-level default. The L4-082 shape: TableHeader
    // sz24 cells (S 276) over an 11 pt document default (253) - the
    // document-level seat read 253 and lost 5 tw per row. ONE table,
    // TWO rows, identical `auto 480` cells of single 300, different
    // chains: row 0's ¶ chain carries 480 (its height 10 + A 200 +
    // D 100 + 480 = 790, content bottom 1790), row 1's carries 240
    // (it anchors at 1790 - content top 1800, baseline 2000 - and
    // reads height 10 + 300 + 240 = 550). A table-level seat reads
    // ONE S for both rows and cannot produce the pair.
    let para = |lead: i32| CellParagraphFlow {
        note_flows: Vec::new(),
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: LineRule::Auto { line: 480 },
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        lead_single_tw: lead,
        contextual_spacing: false,
        style_id: None,
        lines: vec![cell_line()],
    };
    let row_of = |lead: i32| TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs: vec![para(lead)],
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
    };
    let document = Document {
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
        notes: layout::Notes::none(0),
        paragraphs: Vec::new(),
        tables: vec![table(vec![row_of(480), row_of(240)], None)],
        blocks: vec![FlowBlock::Table(0)],
    };
    let pages = run(&document);
    assert_eq!(pages.len(), 1);
    let placed = &pages[0].tables[0];
    assert_eq!(
        placed.rows[0].height_tw, 790,
        "the sz24-chain paragraph carries its own S lead (L-TBLROW-STACK-bis)"
    );
    assert_eq!(placed.rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(
        placed.rows[1].lines[0].baseline_tw, 2000,
        "row 1 anchors below row 0's OWN lead"
    );
    assert_eq!(
        placed.rows[1].height_tw, 550,
        "row 1's paragraph reads ITS OWN chain, not row 0's"
    );
}

#[test]
fn the_split_float_continuation_anchors_at_the_area_top() {
    // A floating table (`tblpY` 76, text-anchored) of sixteen 310-tw
    // rows over a 4000-tw area. The OPEN keeps the T28x-f law TF2:
    // row 0 opens at the area top plus tblpY - content top 1086,
    // baseline 1286 - and the rows chain at 310 tw (D 100 + band 10
    // + A 200) until row 12 fails the fit (baseline 5006 + D > 4990)
    // and moves whole to page 2. The CONTINUATION anchors at the
    // plain area top - b 1000, content top 1010, baseline 1210 - the
    // tblpY shift never re-applies to a resumed fragment. The
    // pre-law walk re-applied tblpY on every fresh page (baseline
    // 1286) - the L4-121 -3.80 pt on every continuation page.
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
    let pages = run(&doc(vec![row(single(), 240); 16], Some(float)));
    assert_eq!(
        pages.len(),
        2,
        "sixteen 310-tw rows split over the 4000-tw area"
    );
    let first = &pages[0].tables[0];
    assert_eq!(
        first.rows[0].lines[0].baseline_tw, 1286,
        "the OPEN keeps the tblpY shift (T28x-f law TF2)"
    );
    assert_eq!(
        pages[1].tables[0].rows[0].lines[0].baseline_tw, 1210,
        "the continuation anchors at the plain area top - no tblpY (L-TBLROW-CONT)"
    );
}

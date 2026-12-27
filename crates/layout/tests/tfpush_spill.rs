// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3.
//
// There is NO WARRANTY, to the extent permitted by law; see the GNU
// Affero General Public License for more details.
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! G3 (law L-TFPUSH, the SPILL arm - the m64 diagnosis,
//! `TMP\g3\m64-diag\verbale.md`): the flow after a top-level
//! floating table that SPILLED onto the next page resumes BELOW the
//! resumed stint's footprint - the whole flow, the EMPTY paragraphs
//! included.
//!
//! The founding evidence (the L2-042 regression, measure 64: class
//! B -> D, "p2:r303 [MANCA] V"): the L-TBLROW-CONT y_page law moved
//! the resumed stint to the plain area top (72.18 = the golden) but
//! the post-walk TF3 block dropped the departing barrier in the
//! spill arm (`pages.len() > pages_before` cleared BOTH `float_dep`
//! and `last`), so the in-flow caption kept its page-top anchor and
//! OVERLAPPED the rows - the missing "V" was a pure text-channel
//! artifact of the overlap, nothing was lost.
//!
//! The measured law (the 13 LO probes, `TMP\g3\m64-diag\loprobes\`):
//! a page-anchored float (`tblpY` 3421) spills two rows onto page 2
//! (72.2 / 90.0, the golden) and the trailing flow lands BELOW the
//! resumed stint - `caption_top = last_row_box_bottom + 44.4 pt`
//! (linear on the del1row / addrow / trh400 mutations, the caption
//! follows the atLeast box of the last row). The markempty probe
//! (the empty paragraph made visible) reads the EMPTY paragraph
//! below the float too (its line at 115.2, the caption chained at
//! 136.3 = 115.2 + its own advance) - the TF3 reading "the empty
//! paragraphs flow under the overlay" (the 013749590 letter) holds
//! for the NON-spill arm only. With the `tblpPr` removed the
//! caption sits at 93.1 - exactly the pre-law page-top anchor.
//!
//! The non-spill guard pins the untouched arm: a float that never
//! spills keeps the letter's law (the empties under the overlay, the
//! first CONTENT paragraph below the float's exit - the 013749590
//! degenerate pin, the engine mirror `c3c_float_continuation.rs`).

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, TopFloat, paginate,
};
use shaping::{LineMetrics, LineRule};

fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 1000,
        text_bottom_tw: 5040,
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

fn row() -> TableRowFlow {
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

fn table(rows: usize, float: TopFloat) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: Some(float),
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![6000],
        entry_bt_tw: 10,
        rows: (0..rows).map(|_| row()).collect(),
        nested: None,
    }
}

/// A body line of the trailing flow (the box at the thread origin).
fn flow_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 0,
        box_width_tw: 5784,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

/// A plain paragraph of section 0: no spacing, single rule, widow
/// control on (the R-12 D5 default).
fn flow_para() -> ParagraphFlow {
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
        lines: vec![flow_line()],
        page_break_before: false,
        begins_with_page_break: false,
    }
}

/// The trailing flow of the L2-042 shape: an EMPTY paragraph then
/// the CONTENT one (the caption) - only the content paragraph
/// carries the L-TFPUSH mark, exactly like the engine's
/// `float_push` population (compose.rs: the first paragraph WITH
/// content after the float).
fn doc(t: TableFlow) -> Document {
    Document {
        float_push: vec![1],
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
        notes: Notes::none(2),
        paragraphs: vec![flow_para(), flow_para()],
        tables: vec![t],
        blocks: vec![
            FlowBlock::Table(0),
            FlowBlock::Paragraph(0),
            FlowBlock::Paragraph(1),
        ],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

/// The first placed line of `paragraph` on `page` (the box top, one
/// ascent above the baseline).
fn line_top(page: &layout::Page, paragraph: usize) -> i32 {
    page.lines
        .iter()
        .find(|l| l.paragraph == paragraph)
        .unwrap_or_else(|| panic!("paragraph {paragraph} places a line on the page"))
        .box_tw
        .y0_tw
}

/// THE LAW: the rowfit_bottom geometry (`float(3000, 7000)`, area
/// 1000..5040) spills twelve translated rows on page 1 and resumes
/// rows 12..19 at the plain area top (row 12 top 1000, the
/// L-TBLROW-CONT y_page pin) - the stint's last row (19) opens at
/// 3170, its box bottom 3480. The trailing flow must resume BELOW
/// that footprint:
///
/// - the EMPTY paragraph anchors at the stint's exit: baseline 3690
///   (3380 + the outgoing step 310 = boundary 300 + border pile 10),
///   box top 3490 - the markempty probe's 115.2 in the real
///   document, ten twips of border pile below the stint bottom;
/// - the CONTENT paragraph (the caption, `float_push`) chains after
///   the empty one (the ordinary R-04 rhythm, +300): baseline 3990,
///   box top 3790 - the 136.3 of the golden, the empty mark's
///   advance included.
///
/// The pre-law walk cleared the barrier in the spill arm: both
/// lines anchored at the page top (1000 / 1300) INSIDE the resumed
/// rows - the L2-042 overlap.
#[test]
fn the_flow_after_a_spilled_float_resumes_below_the_resumed_stint() {
    let pages = run(&doc(table(20, float(3000, 7000))));
    assert_eq!(pages.len(), 2, "the flow must not open a third page");
    let second = &pages[1].tables[0];
    assert_eq!(
        second.rows.len(),
        8,
        "the resumed stint carries the eight spilled rows"
    );
    assert_eq!(second.rows[0].row, 12);
    assert_eq!(
        second.rows[0].top_tw, 1000,
        "the stint anchors at the area top (y_page)"
    );
    let last = second.rows.last().expect("the stint is not empty");
    assert_eq!(last.row, 19);
    let stint_bottom = last.top_tw + last.height_tw;
    assert_eq!(
        stint_bottom, 3480,
        "fixture arithmetic: row 19 top 3170 + height 310"
    );
    // THE LAW: neither the empty paragraph nor the caption climbs
    // over the resumed stint (the L2-042 overlap, measure 64).
    let empty_top = line_top(&pages[1], 0);
    assert!(
        empty_top > stint_bottom,
        "the EMPTY paragraph resumes below the stint (markempty): \
         {empty_top} must exceed {stint_bottom}"
    );
    let caption_top = line_top(&pages[1], 1);
    assert!(
        caption_top > stint_bottom,
        "the caption resumes below the stint: \
         {caption_top} must exceed {stint_bottom}"
    );
    // The exact pins (the outgoing arithmetic): the empty line's
    // box top 3490 (the exit boundary + one ascent), the caption
    // chained at 3790.
    assert_eq!(
        empty_top, 3490,
        "the empty line anchors at the stint exit + pile"
    );
    assert_eq!(
        caption_top, 3790,
        "the caption chains one R-04 boundary below the empty"
    );
}

/// The non-spill guard (pin, already the law): a float that NEVER
/// spills keeps the letter's reading - the EMPTY paragraph flows at
/// its natural page-top position UNDER the overlay (box top 1000,
/// the rows live at 2000+) while the first CONTENT paragraph takes
/// the L-TFPUSH barrier and lands below the float's exit (row 3 box
/// bottom 3240, the caption's box top 3250). The fix must not
/// reach into this arm.
#[test]
fn the_non_spilled_float_keeps_the_overlay_flow() {
    let pages = run(&doc(table(4, float_margin_x(2000, 7000))));
    assert_eq!(pages.len(), 1, "four rows never spill");
    let empty_top = line_top(&pages[0], 0);
    assert_eq!(
        empty_top, 1000,
        "the empty paragraph keeps its natural page-top position (013749590)"
    );
    let t = &pages[0].tables[0];
    let float_bottom = t.rows[3].top_tw + t.rows[3].height_tw;
    assert_eq!(
        float_bottom, 3240,
        "fixture arithmetic: row 3 top 2930 + height 310"
    );
    let caption_top = line_top(&pages[0], 1);
    assert_eq!(
        caption_top, 1300,
        "L-PAGINE-DRIFT errata: a PAGE-anchored float that does not spill \
         the first content paragraph keeps the natural flow (golden L6-242); \
         the L-TFPUSH barrier applies to text-anchored floats only"
    );
}

/// The `float` of the rowfit_bottom suite: `tblpY` 3000 on a 7000
/// page, page-anchored - the translated limit 7040 keeps twelve
/// rows on page 1.
fn float(y_tw: i32, page_h: i32) -> TopFloat {
    TopFloat {
        x_tw: 0,
        y_tw,
        x_page: true,
        y_page: true,
        page_height_tw: page_h,
        width_tw: None,
        table_gap_tw: Some(180),
        bottom_gap_tw: 0,
    }
}

/// L-PAGINE-DRIFT: the L6-242 shape (`horzAnchor=margin`, page Y).
fn float_margin_x(y_tw: i32, page_h: i32) -> TopFloat {
    TopFloat {
        x_page: false,
        ..float(y_tw, page_h)
    }
}

#[test]
fn the_page_x_non_spilled_float_keeps_the_push() {
    let pages = run(&doc(table(4, float(2000, 7000))));
    assert_eq!(pages.len(), 1, "four rows never spill");
    let caption_top = line_top(&pages[0], 1);
    assert_eq!(
        caption_top, 3250,
        "L-PAGINE-DRIFT: a PAGE-X page-anchored float keeps the L-TFPUSH \
         barrier (golden L4-142 p10: the flow resumes below the table)"
    );
}

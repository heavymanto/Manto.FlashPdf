// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY. See the GNU Affero General Public License for
// more details: <https://www.gnu.org/licenses/>.

//! L1 suite of the paragraph-to-table incoming boundary's `after`
//! term (G3 law L-ENTRY-AFTER, lotto 23; verbale
//! `TMP\g3\wt-entryafter\verbale-passo0.md`, ratifica differita
//! alla revisione di serie).
//!
//! The law, black-box on the golden master (LO 26.2.7.3, dedicated
//! profile, deltas only - the matrix `passo0-matrix.txt`): the
//! `after` term of the departing paragraph at a table's incoming
//! boundary is the AUTOSPACING-RESOLVED effective value - exactly
//! the paragraph-to-paragraph boundary's own law (L-AUTOSPACE): an
//! ACTIVE `w:afterAutospacing` REPLACES the declared value with the
//! HTML constant 280 tw (100 tw under
//! `w:doNotUseHTMLParagraphAutoSpacing`), the declared value
//! otherwise. The term enters in full (a table owns no `before`),
//! composes additively with the row-0 cells' entry filetto
//! (L-ENTRY-BT) and does not interact with the row-0 `trHeight`
//! (the matrix sections A/B/C/D).
//!
//! The defect the RED pins: the walk's `LastUnit::Para` arm of the
//! table entry reads the RAW declared `spacing_after_tw` - under an
//! active autospacing the engine pushed the declared 100 tw where
//! the golden pushes 280 tw flat (the probe section B: LO 100.31
//! fixed for X = 0/100/400, MC 86.31/91.31/106.31 - the L2-049
//! carrier's +10 pt constant dy).
//!
//! The fixture arithmetic is the entry_bt.rs one: A=200, D=100,
//! single=300, text top 1000, first-line baseline 1200, boundary
//! 1300 + after, row content baseline 1500 + after + entry_bt.

use docx_model::{HeightRule, TrHeight, VAlign};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, ParagraphFlow, SectionFrame,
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

/// The line metrics: A=200, D=100, single=300 twips.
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

/// The departing paragraph: one line at baseline 1200, carrying the
/// boundary's `after` vocabulary under test.
fn departing(after: i32, after_auto: Option<bool>) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: after_auto,
        before_autospacing: None,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: after,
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
        page_break_before: false,
        begins_with_page_break: false,
        lines: vec![LineFlow {
            metrics: body(),
            box_left_tw: 108,
            box_width_tw: 5784,
            page_break_after: false,
            column_break_after: false,
            image_height_tw: None,
        }],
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
        lines: vec![LineFlow {
            metrics: body(),
            box_left_tw: 108,
            box_width_tw: 5784,
            page_break_after: false,
            column_break_after: false,
            image_height_tw: None,
        }],
    }
}

fn plain_cell() -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para()],
        blocks: Vec::new(),
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

fn row(tr_height: Option<TrHeight>) -> TableRowFlow {
    TableRowFlow {
        cells: vec![plain_cell()],
        tr_height,
        tbl_header: false,
        cant_split: false,
        keep_with_next: false,
        border_top_tw: 0,
        cells_top_tw: 0,
        own_border_top_tw: 0,
        cells_own_top_tw: 0,
        border_bottom_tw: 10,
        cells_bottom_tw: 0,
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

fn table(rows: Vec<TableRowFlow>, entry: i32) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 0,
        left_offset_tw: -108,
        grid: vec![6000],
        rows,
        nested: None,
        entry_bt_tw: entry,
    }
}

/// The paragraph precedes the table: blocks [Paragraph(0), Table(0)].
fn doc(after: i32, after_auto: Option<bool>, rows: Vec<TableRowFlow>, entry: i32) -> Document {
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
        notes: Notes::none(1),
        paragraphs: vec![departing(after, after_auto)],
        tables: vec![table(rows, entry)],
        blocks: vec![FlowBlock::Paragraph(0), FlowBlock::Table(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

/// The row-0 content baseline: 1500 + the effective after term + the
/// entry filetto (see the suite arithmetic).
fn entry_baseline(document: &Document) -> i32 {
    let pages = run(document);
    assert_eq!(pages.len(), 1);
    pages[0].tables[0].rows[0].lines[0].baseline_tw
}

#[test]
fn an_active_after_autospacing_replaces_the_declared_after_at_the_entry() {
    // The matrix section B: afterAutospacing="1" with a declared
    // after=100 - the golden pushes the HTML constant 280 tw flat
    // (X-independent: LO 100.31 for X = 0/100/400), so the row-0
    // baseline sits at 1500 + 280 = 1780, not at the declared
    // 1500 + 100 = 1600 (the L2-049 +10 pt carrier).
    assert_eq!(
        entry_baseline(&doc(100, Some(true), vec![row(None)], 0)),
        1780,
        "an active afterAutospacing replaces the declared term with the 280 tw constant"
    );
}

#[test]
fn the_replacement_is_flat_for_a_larger_declared_value() {
    // The matrix section B, X=400: the constant REPLACES, it never
    // maxes with the declaration - 1780 again, not 1900.
    assert_eq!(
        entry_baseline(&doc(400, Some(true), vec![row(None)], 0)),
        1780,
        "the autospacing constant replaces even a larger declared after"
    );
}

#[test]
fn the_declared_after_stays_the_term_without_autospacing() {
    // The matrix section A: no attribute - the declared value enters
    // in full (the pre-law behavior the section A slope pins).
    assert_eq!(
        entry_baseline(&doc(100, None, vec![row(None)], 0)),
        1600,
        "without autospacing the declared after enters in full"
    );
}

#[test]
fn an_inactive_autospacing_value_keeps_the_declared_after() {
    // The L-AUTOSPACE errata's exit pin, carried to the table entry:
    // w:afterAutospacing w:val="0" is INACTIVE - the declared term
    // survives (1600, not 1780).
    assert_eq!(
        entry_baseline(&doc(100, Some(false), vec![row(None)], 0)),
        1600,
        "an inactive autospacing value keeps the declared after"
    );
}

#[test]
fn the_autospacing_constant_scales_under_the_compat_flag() {
    // The L-SPACINGSUM twin: under
    // w:doNotUseHTMLParagraphAutoSpacing the constant is 100 tw -
    // the declared 400 still replaces, to 100 (1600, not 1900).
    let mut document = doc(400, Some(true), vec![row(None)], 0);
    document.spacing_sum = true;
    assert_eq!(
        entry_baseline(&document),
        1600,
        "the autospacing constant scales to 100 tw under the compat flag"
    );
}

#[test]
fn the_replaced_term_composes_additively_with_the_row0_entry_bt() {
    // The matrix section D: the after term and the row-0 cells'
    // entry filetto (L-ENTRY-BT) stack - 1500 + 280 + 20 = 1800.
    assert_eq!(
        entry_baseline(&doc(100, Some(true), vec![row(None)], 20)),
        1800,
        "the autospacing term and the entry filetto compose additively"
    );
}

#[test]
fn the_replaced_term_does_not_interact_with_the_row0_trheight() {
    // The matrix section C: a declared atLeast 600 box on row 0
    // grows the row's box, never the incoming boundary - the
    // content anchor stays at 1780 (the plain-row value).
    assert_eq!(
        entry_baseline(&doc(100, Some(true), vec![row(atleast(600))], 0)),
        1780,
        "the after term does not interact with the row-0 trHeight"
    );
}

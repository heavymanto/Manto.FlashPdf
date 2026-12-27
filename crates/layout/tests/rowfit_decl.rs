// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// There is NO WARRANTY, to the extent permitted by law; see the GNU
// Affero General Public License for more details.
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! L1 pin of the declared-row page-bottom fit knife edge (G3 law
//! L-ROWFIT-DECL, passo 0 `TMP\g3\rowfit\`): the question the verbale
//! `TMP\g3\diag-c5\verbale.md` section 4.3 asked - which part of the
//! declared atLeast quota participates in the page-bottom fit - is
//! answered by the black-box evidence:
//!
//! - the real L4-145 carrier row ('contesting dominance', p3: stack
//!   440 tw, own filetto 10 tw, residual R ~= 460 tw) is KEPT by
//!   LibreOffice at trHeight 450 and PUSHED at 451 (fine bisect,
//!   `step2_finestra.txt` / `step4_fine_l7243.txt`): the full
//!   inflated box `own_bt + m_top + max(stack, H) + m_bot`
//!   participates, with the INCLUSIVE comparison `b + box <= bottom`
//!   (box == residual stays) - exactly the law the paginator
//!   implements (T28c L4 / L-ATSPLIT condition 4). The verbale's
//!   hypothesis of a partial-quota or lower-floor term is refuted:
//!   the parametric flip curve (`step7_curva.txt`) has slope -1 in
//!   both engines and the residual intercept delta (~32 tw) exists
//!   for UNDECLARED rows too (`step8_decomp.txt`) - a table-entry
//!   boundary constant, not a declared-quota term. The carriers'
//!   actual defects live elsewhere (header-cell wrapping drift on
//!   L4-145; multi-cell split granularity on L7-243/244 - see the
//!   passo-0 verbale).
//!
//! Since L-ROWBORDER-FIT (R-32) the row's own bottom border joins the
//! box: the bisect above read the residual off our own paginator, and
//! `sonda273.py` measures the border directly (10, 20, 60 and 120 tw).
//!
//! This suite pins the measured knife edge so no future relaxation
//! of the fit reintroduces the refuted hypothesis.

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
        widow_control: true,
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

/// Six natural rows bring the walk boundary to 2860 (the
/// `atleast_row_that_fits_places_on_the_page` arithmetic); a
/// declared row with `H` has box `10 + max(300, H)`, so the box
/// and its 10 tw border reach the area bottom 5000 exactly at H = 2120.
fn knife_edge_pages(h: i32) -> Vec<layout::Page> {
    let rows: Vec<TableRowFlow> = (0..6)
        .map(|_| row(1, None))
        .chain([row(1, atleast(h)), row(1, None)])
        .collect();
    run(&doc(vec![table(rows)]))
}

#[test]
fn atleast_box_filling_the_residual_exactly_stays() {
    // The measured LO knife edge: the row whose inflated box equals
    // the residual space EXACTLY (2860 + 10 + 2120 + 10 = 5000) stays on
    // the page - the comparison is inclusive (`b + box > bottom`
    // moves), as the L4-145 fine bisect measured (trHeight 450 kept
    // at residual ~460.5: box == floor(R) stays).
    let pages = knife_edge_pages(2120);
    assert_eq!(pages.len(), 2, "only the trailing natural row moves on");
    let first = &pages[0].tables[0];
    assert_eq!(first.rows.len(), 7, "the declared row stays on page 1");
    assert_eq!(first.rows[6].row, 6);
    assert_eq!(first.rows[6].top_tw, 2860);
    assert_eq!(first.rows[6].height_tw, 2130);
    assert!(!first.rows[6].split, "the row placed whole, not a fragment");
    // The trailing natural row cannot fit below the box that fills
    // the page to the bottom: it opens page 2.
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 7);
    assert_eq!(second.rows[0].top_tw, 1000);
}

#[test]
fn atleast_box_one_twip_over_the_residual_moves_whole() {
    // The complement of the knife edge: one twip of declared quota
    // over the residual (2860 + 10 + 2121 + 10 = 5001 > 5000) moves the
    // row WHOLE - the L4-145 fine bisect (trHeight 451 pushed) and
    // the verbale's own trHeight 800 falsification, both reproduced
    // by the same inclusive full-box law.
    let pages = knife_edge_pages(2121);
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0];
    assert_eq!(first.rows.len(), 6, "no fragment: the row moved whole");
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 6);
    assert_eq!(second.rows[0].top_tw, 1000);
    assert_eq!(second.rows[0].height_tw, 2131);
    assert_eq!(second.rows[0].lines.len(), 1, "the line moved with the row");
    assert!(!second.rows[0].split);
    assert_eq!(second.rows[1].row, 7);
    assert_eq!(second.rows[1].top_tw, 1000 + 2131);
}

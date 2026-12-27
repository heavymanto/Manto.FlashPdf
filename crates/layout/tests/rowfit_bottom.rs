// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// There is NO WARRANTY, to the extent permitted by law; see the GNU
// Affero General Public License for more details.
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! L1 of the page-anchored float's bottom fit (G3 law L-ROWFIT-BOTTOM,
//! passo 0 `TMP\g3\rowfit-bottom\`): a top-level floating table with
//! `vertAnchor="page"` opens at the page-absolute `tblpY` and the rows
//! that would move WHOLE fit against the BODY AREA TRANSLATED to that
//! anchor, not the ordinary text-area bottom. Measured on the
//! black-box probe matrix (`step1_matrix.txt` .. `step8b_shape.txt`,
//! LO 26.8.3.1 headless, no LibreOffice source read):
//!
//! - the L2-042 golden keeps four species rows past the 770 pt text
//!   bottom (last stroke 832.5, next row 850.35) while the paginator
//!   closed page 1 at 756 - the driver the verbale `TMP\g3\diag-c11`
//!   section 7 measured;
//! - the tblpY sweep keeps a CONSTANT row count (the limit translates
//!   with the anchor: `tblpY + body`, the body being the raw
//!   margin-to-margin height) - both whole-move shapes measured (the
//!   empty-placement rows of sw2000 AND the declared-box rows of
//!   sw1900/sw2100);
//! - the capA/capB asymmetric-margin probes: the limit never passes
//!   the PHYSICAL page bottom (a `text_top + text_bottom` reading is
//!   falsified by capA's 42 rows, a footer-margin reading by L2-042's
//!   832.5 stroke over the 806.6 footer line);
//! - the knife (the pitch sweep + `step7_strokes.txt`): the row's
//!   declared box PLUS its own bottom band stays STRICTLY below the
//!   translated limit (the only reachable knife grid: 320 + 310 x 44
//!   = body + 10), where the ordinary bottom compares the box alone,
//!   inclusive (the rowfit_decl pin - two measured knives, two
//!   compares);
//! - the L4-141 falsification (the first delivery's regression, hunt
//!   `l4141_strokes.txt`): a MULTI-LINE row SPLITS at the ordinary
//!   area bottom (the golden's Greek row, 522.0) even though it
//!   would fit whole below it - the translated limit is a WHOLE-ROW
//!   accommodation, the split machinery always reads the ordinary
//!   bottom;
//! - a `tblpY` above the text top keeps the ordinary text bottom (the
//!   P5 probe: 47 rows, cut at 770 - the clamp's lower arm);
//! - `vertAnchor="margin"`/`"text"` floats keep the ordinary bottom
//!   (the P4 probe, declared box included) - the extension belongs to
//!   the page anchor ONLY;
//! - a CONTINUATION fragment cuts at the ordinary text bottom (the
//!   step4 probe A: page 2 anchors at the area top, last stroke
//!   754.25) - the extension scopes to the genuine `tblpY` opening.
//!
//! The two law tests are RED before the fix (the ordinary bottom cuts
//! every float at the text area); the floor and continuation tests pin
//! the clamp's lower arm and the continuation scope against a future
//! translated-only misreading.

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, Notes, SectionFrame, TableCellFlow,
    TableFlow, TableRowFlow, TopFloat, paginate,
};
use shaping::{LineMetrics, LineRule};

fn frame(top: i32, bottom: i32) -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: top,
        text_bottom_tw: bottom,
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
        own_border_top_tw: 10,
        border_bottom_tw: 10,
        cells_bottom_tw: 10,
        cells_top_tw: 10,
        cells_own_top_tw: 0,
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

fn doc(t: TableFlow, top: i32, bottom: i32) -> Document {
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
        sections: vec![frame(top, bottom)],
        notes: Notes::none(0),
        paragraphs: Vec::new(),
        tables: vec![t],
        blocks: vec![FlowBlock::Table(0)],
    }
}

fn run(document: &Document) -> Vec<layout::Page> {
    paginate(document).expect("a valid document must paginate")
}

/// Row geometry of the fixture: the float opens at `y_tw`, the first
/// row's content bottom is `y_tw + 310`, every further row adds 310
/// (single 300 + shared band 10); a row fits while its content bottom
/// stays within `fit - 10` (the band inside the limit).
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

/// The main arm: text area 1000..5040 (body 4040), page height 7000,
/// `tblpY` 3000 - the translated limit is 7040 and the knife reads
/// the declared box PLUS its own bottom band STRICTLY below it
/// (`box + band < tblpY + body`): the twelfth row (box bottom
/// 3000 + 320 + 310*11 = 6720) stays on page 1 FAR below the 5040
/// text bottom, and the thirteenth (box 7030 + band 10 >= 7040 - 1)
/// moves - a twip-level knife edge. The pre-law paginator cuts at
/// 5030: six rows.
#[test]
fn page_float_rows_fit_the_translated_body_area() {
    let pages = run(&doc(table(20, float(3000, 7000)), 1000, 5040));
    // Page 1 keeps the translated cut (12 rows); the continuation
    // stint anchors at the PLAIN AREA TOP (the L-TBLROW-CONT y_page
    // extension, re-pinned: the pre-extension walk re-anchored it at
    // `tblpY` 3000 and cut 6 + 2 over three pages) and cuts at the
    // ordinary text bottom - the eight remaining rows all fit one
    // resumed page - 2 pages.
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0];
    assert_eq!(
        first.rows.len(),
        12,
        "the translated body area keeps 12 rows, not the 6 of the text-area cut"
    );
    assert_eq!(first.rows[11].row, 11);
    assert_eq!(
        first.rows[11].top_tw,
        3000 + 310 * 11,
        "row 11 opens at 6410"
    );
    assert_eq!(first.rows[11].height_tw, 310);
    // The observable signature of the law: the last kept row's content
    // bottom (6410 + 10 + 300 = 6720) sits BELOW the 5040 text bottom.
    assert!(
        first.rows[11].top_tw + first.rows[11].height_tw > 5040,
        "the kept rows live inside the bottom margin"
    );
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 12, "the thirteenth row opens page 2");
}

/// The cap: the same geometry with `tblpY` 3070 - the translated limit
/// 7110 exceeds the 7000 page height, so the limit CAPS at the page
/// bottom. The thirteenth row (box bottom 3070 + 320 + 310*12 = 7100,
/// band 10) fits the UNCAPPED translated area but not the capped one,
/// so it must move. A no-cap reading keeps 13 rows; the pre-law
/// paginator keeps 6.
#[test]
fn page_float_limit_caps_at_the_page_bottom() {
    let pages = run(&doc(table(20, float(3070, 7000)), 1000, 5040));
    // Re-pinned with the L-TBLROW-CONT y_page extension: the
    // continuation anchors at the plain area top, so the eight
    // remaining rows fit one resumed page (the pre-extension stint
    // re-anchored at `tblpY` 3070 and needed a third page).
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0];
    assert_eq!(
        first.rows.len(),
        12,
        "the page bottom caps the translated limit: row 12 (content bottom 7100) moves"
    );
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 12);
}

/// The clamp's lower arm (pin): a `tblpY` ABOVE the text top keeps the
/// ordinary text bottom - the translated area (500 + 4040 = 4540) is
/// SHORTER than the body area, and the float flows in the plain body
/// area instead (the P5 probe: tblpY 36 pt, cut at the 770 text
/// bottom). Fourteen rows fit 500..5040; a translated-only reading
/// would cut at 4530 and keep thirteen.
#[test]
fn page_float_above_the_text_top_keeps_the_text_bottom() {
    let pages = run(&doc(table(20, float(500, 7000)), 1000, 5040));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0];
    assert_eq!(first.rows.len(), 14, "the ordinary text bottom governs");
    // The fourteenth row's content bottom: 500 + 310 + 310*13 = 4840,
    // inside the text area; the fifteenth (5150) exceeds 5030.
    assert_eq!(first.rows[13].row, 13);
    let second = &pages[1].tables[0];
    assert_eq!(second.rows[0].row, 14);
}

/// The continuation scope (pin): the rows that spill past the page
/// re-open on page 2 and cut at the ORDINARY text bottom - the
/// translated area belongs to the genuine `tblpY` opening only (the
/// step4 probe A: the continuation anchors at the area top and its
/// last stroke sits at the 754.25 text-bottom cut). Page 2 of the
/// main-arm fixture carries rows 12.. and its cut must leave every
/// content bottom at or above 5030 while page 1 kept 6720.
#[test]
fn page_float_continuation_cuts_at_the_ordinary_text_bottom() {
    let pages = run(&doc(table(60, float(3000, 7000)), 1000, 5040));
    assert!(pages.len() >= 3);
    let first = &pages[0].tables[0];
    assert_eq!(first.rows.len(), 12, "page 1 keeps the translated cut");
    for page in &pages[1..] {
        let t = &page.tables[0];
        for r in &t.rows {
            let content_bottom = r.top_tw + r.height_tw;
            assert!(
                content_bottom <= 5040,
                "continuation rows stay inside the text area (row {} bottom {})",
                r.row,
                content_bottom
            );
        }
    }
    // The continuation actually fills the ordinary area (not a
    // degenerate one-row spill): rows 12.. place on page 2.
    let second = &pages[1].tables[0];
    assert!(second.rows.len() > 1, "page 2 carries the spilled rows");
    assert_eq!(second.rows[0].row, 12);
}

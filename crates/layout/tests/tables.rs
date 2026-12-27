// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the table block in the paginator (task T17d, campaign
//! "50 uguali", I-06 amendment - ratifica differita alla revisione di
//! campagna, pattern batch T12). The laws come from the T17 passo 0
//! black-box probes re-read on the exact content-stream numbers
//! (`TMP\t17\passo0\fixtures-laws.txt` t1-t8 plus com-01): the "+10 tw"
//! of the verbale is the table border thickness (single sz=4 -> 0.5 pt
//! -> 10 tw), and the reconciled model below reproduces every exact
//! number. The border rendering itself is T17e; this suite pins the
//! flow geometry only.
//!
//! The frame of every test (unless stated): text area from y=1000 to
//! y=5000 twips, column starting at x=1000, 6000 twips wide. The cell
//! line: A=200, D=100, single=300 twips. The table: border 10 tw,
//! left offset -108 (the production law L1: tblInd 0 minus the 108 tw
//! cell margin), grid of two 3000 tw columns, cell boxes 2784 tw wide
//! at 108/3108 from the table's left border.
//!
//! Law summary (see the I-06 amendment for the full wording):
//!
//! - the table enters the flow as a block with before=0/after=0; its
//!   top boundary b0 (outer edge of the top border) sits at text_top
//!   (page top, hard break, section) or at the departing paragraph's
//!   content bottom plus the R-04 errata terms;
//! - row 1 content starts at b0 + bt; a cell's first line anchors one
//!   ascent below the content top, further lines step `line_advance`;
//! - row k: content bottom e_k = max over cells of (last placed
//!   baseline + D_eff); height H_k = bt + content; the next row's
//!   boundary is e_k (one shared stroke, `b_{k+1} = e_k`);
//! - outgoing table->paragraph: round(D_dep + A_next) + extra (the
//!   departing cell paragraph's rule, a declared generalization) +
//!   max(0, before_next) + bt;
//! - adjacent tables share one stroke: the arriving content top is
//!   the departing content bottom + bt;
//! - the exact rule in cells reads the T12a box parts (gap 3 of T17c);
//! - split at line granularity, whole-row move when no line placed,
//!   no widow/keep inside cells, tables are keepNext barriers.

use docx_model::{BorderBottom, BorderStyle, VAlign};
use layout::{
    CellParagraphFlow, Document, FlowBlock, LayoutError, LineFlow, Notes, Page, ParagraphFlow,
    SectionFrame, TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The standard frame: text top 1000, bottom 5000, column from
/// x=1000, 6000 twips wide.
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

/// The cell/body line metrics: A=200, D=100, single=300 twips.
fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 300,
        blank_single_tw: 0,
    }
}

/// Single spacing (240 = 1.0 line).
fn single() -> LineRule {
    LineRule::Auto { line: 240 }
}

/// One line of cell column `col` (0-based): the box is table-relative
/// (law L1: 108 tw inside the column start, 216 narrower than the
/// column).
fn cell_line(col: usize) -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 108 + col as i32 * 3000,
        box_width_tw: 2784,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn cell_lines(col: usize, count: usize) -> Vec<LineFlow> {
    (0..count).map(|_| cell_line(col)).collect()
}

/// A plain body paragraph of section 0 (the paginate.rs fixture).
fn para(lines: Vec<LineFlow>) -> ParagraphFlow {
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
        lines,
        page_break_before: false,
        begins_with_page_break: false,
    }
}

/// A body line at the column origin (the paginate.rs fixture).
fn body_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 0,
        box_width_tw: 6000,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

/// One cell paragraph: single rule, no spacing, no border.
fn cell_para(lines: Vec<LineFlow>) -> CellParagraphFlow {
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
        lines,
    }
}

/// One cell with a single paragraph of `lines` lines.
fn cell(lines: Vec<LineFlow>) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para(lines)],
        blocks: Vec::new(),
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

/// A `vMerge` continue cell: no paragraphs (law L5, the T17c shape).
fn continue_cell() -> TableCellFlow {
    TableCellFlow {
        paragraphs: Vec::new(),
        blocks: Vec::new(),
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

/// One row of cells.
fn row(cells: Vec<TableCellFlow>) -> TableRowFlow {
    TableRowFlow {
        cells,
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

/// One single-column row of `count` lines.
fn text_row(count: usize) -> TableRowFlow {
    row(vec![cell(cell_lines(0, count))])
}

/// The standard table: border 10 tw, left offset -108, two 3000 tw
/// columns, in section 0.
fn table(rows: Vec<TableRowFlow>) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![3000, 3000],
        entry_bt_tw: (rows).first().map(|r| r.border_top_tw).unwrap_or(0),
        rows,
        nested: None,
    }
}

/// A document of one section with the given paragraphs, tables and
/// blocks.
fn doc(paragraphs: Vec<ParagraphFlow>, tables: Vec<TableFlow>, blocks: Vec<FlowBlock>) -> Document {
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
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables,
        blocks,
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

fn err(doc: &Document) -> LayoutError {
    paginate(doc).expect_err("the document must not paginate")
}

// --- the anchor ------------------------------------------------------------

#[test]
fn table_at_document_start_anchors_below_the_border() {
    // b0 = text_top = 1000; the content starts one border lower and
    // the first line one ascent below that: 1000 + 10 + 200 = 1210.
    // The row is 10 + (200 + 100) = 310 tall, its content bottom
    // 1310. The table's left edge sits at text_left - 108 = 892 and
    // the cell box at 892 + 108 = 1000 (law L1: the cell margin
    // compensates the negative offset).
    let pages = run(&doc(
        Vec::new(),
        vec![table(vec![text_row(1)])],
        vec![FlowBlock::Table(0)],
    ));
    assert_eq!(pages.len(), 1);
    assert!(pages[0].lines.is_empty(), "no paragraph lines exist");
    let placed = &pages[0].tables;
    assert_eq!(placed.len(), 1);
    assert_eq!(placed[0].table, 0);
    assert_eq!(placed[0].left_tw, 892);
    assert_eq!(placed[0].rows.len(), 1);
    let row = &placed[0].rows[0];
    assert_eq!(row.row, 0);
    assert_eq!(row.top_tw, 1000);
    assert_eq!(row.height_tw, 310);
    assert!(!row.split);
    assert!(!row.continuation);
    assert_eq!(row.lines.len(), 1);
    let line = &row.lines[0];
    assert_eq!(line.cell, 0);
    assert_eq!(line.paragraph, 0);
    assert_eq!(line.line, 0);
    assert_eq!(line.baseline_tw, 1210);
    assert_eq!(line.box_tw.x0_tw, 1000);
    assert_eq!(line.box_tw.y0_tw, 1010);
    assert_eq!(line.box_tw.width_tw, 2784);
    assert_eq!(line.box_tw.height_tw, 300);
}

#[test]
fn paragraph_to_table_boundary_is_the_full_errata_law_plus_border() {
    // The block boundary is the R-04 section 4.1 errata step (natural
    // 300 + extra 45 of the auto-276 departing rule + max(200, 0) +
    // the 100 tw bottom border) landing the table top boundary at
    // 1200 + 100 + 45 + 200 + 100 = 1645; the first cell line follows
    // one border and one ascent lower: 1645 + 10 + 200 = 1855.
    let pages = run(&doc(
        vec![ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 200,
            line_rule: LineRule::Auto { line: 276 },
            border_bottom: Some(BorderBottom {
                style: BorderStyle::Single,
                width_eighths: 8,
                space_pt: 4,
                color: None,
            }),
            ..para(vec![body_line()])
        }],
        vec![table(vec![text_row(1)])],
        vec![FlowBlock::Paragraph(0), FlowBlock::Table(0)],
    ));
    let row = &pages[0].tables[0].rows[0];
    assert_eq!(row.top_tw, 1645);
    assert_eq!(row.lines[0].baseline_tw, 1855);
}

#[test]
fn table_to_paragraph_steps_the_row_pitch_plus_border() {
    // Outgoing: round(D_dep + A_next) + extra (the departing cell
    // paragraph's rule) + max(0, before) + bt. A single-rule cell
    // departing at 1210 with a 100 tw `before` on the paragraph:
    // 1210 + 300 + 0 + 100 + 10 = 1620. With an auto-276 cell rule
    // (extra 45): 1210 + 300 + 45 + 10 = 1565.
    let mut table = table(vec![text_row(1)]);
    let mut next = ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        spacing_before_tw: 100,
        ..para(vec![body_line()])
    };
    let pages = run(&doc(
        vec![next.clone()],
        vec![table.clone()],
        vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    ));
    assert_eq!(pages[0].lines[0].baseline_tw, 1620);

    table.rows[0].cells[0].paragraphs[0].line_rule = LineRule::Auto { line: 276 };
    next.spacing_before_tw = 0;
    let pages = run(&doc(
        vec![next],
        vec![table],
        vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    ));
    // ERRATA (G3, law L-EXIT-bis, `TMP\g3\exitbis\verbale-passo0.md`
    // - second re-pin of this T17d outgoing-law pin's auto-276
    // half): the exit keeps the departing row's TRAILING LEAD -
    // trunc((276-240)/240*240) = 36 at this suite's degenerate
    // default single - instead of zero (the L2-060 regression: the
    // faithful replica measured LO 31.05 pt vs our 29.15 pt, the
    // real document's -1.95 pt / 226 moved words). The single-rule
    // half above (extra 0) is unchanged: 1210 + 300 + 36 + 10 =
    // 1556.
    assert_eq!(pages[0].lines[0].baseline_tw, 1556);
}

#[test]
fn adjacent_tables_share_one_border_stroke() {
    // Two one-row tables: A's content bottom is 1210 + 100 = 1310 and
    // the shared stroke counts once - B's content starts at
    // 1310 + 10 = 1320, its first line at 1520 (t8: D + 10 + A). A
    // paragraph after B follows the outgoing law: 1520 + 300 + 10 =
    // 1830.
    let pages = run(&doc(
        vec![para(vec![body_line()])],
        vec![table(vec![text_row(1)]), table(vec![text_row(1)])],
        vec![
            FlowBlock::Table(0),
            FlowBlock::Table(1),
            FlowBlock::Paragraph(0),
        ],
    ));
    assert_eq!(pages[0].tables.len(), 2);
    assert_eq!(pages[0].tables[1].rows[0].top_tw, 1310);
    assert_eq!(pages[0].tables[1].rows[0].lines[0].baseline_tw, 1520);
    assert_eq!(pages[0].lines[0].baseline_tw, 1830);
}

// --- the row rhythm ---------------------------------------------------------

#[test]
fn row_pitch_is_the_previous_row_height() {
    // Uniform rows: every row is 10 + 300 = 310 tall, so the first
    // baselines step 310: 1210, 1520, 1830; the boundaries sit at
    // 1000, 1310, 1620 (each row's content bottom).
    let pages = run(&doc(
        Vec::new(),
        vec![table(vec![text_row(1), text_row(1), text_row(1)])],
        vec![FlowBlock::Table(0)],
    ));
    let rows = &pages[0].tables[0].rows;
    let baselines: Vec<i32> = rows.iter().map(|r| r.lines[0].baseline_tw).collect();
    assert_eq!(baselines, vec![1210, 1520, 1830]);
    let tops: Vec<i32> = rows.iter().map(|r| r.top_tw).collect();
    assert_eq!(tops, vec![1000, 1310, 1620]);
    assert!(rows.iter().all(|r| r.height_tw == 310));
}

#[test]
fn row_height_is_the_max_across_cells() {
    // Row 0: a one-line cell in column 0 and a three-line cell in
    // column 1 (1210, 1510, 1810) - the row is
    // 10 + (200 + 300 + 300 + 100) = 910 tall, its content bottom
    // 1910. Row 1 anchors its content at 1910 + 10 and its first line
    // at 1910 + 10 + 200 = 2120. The column-1 box is absolute:
    // 892 + 3108 = 4000.
    let big = row(vec![cell(cell_lines(0, 1)), cell(cell_lines(1, 3))]);
    let pages = run(&doc(
        Vec::new(),
        vec![table(vec![big, text_row(1)])],
        vec![FlowBlock::Table(0)],
    ));
    let rows = &pages[0].tables[0].rows;
    assert_eq!(rows[0].height_tw, 910);
    let baselines: Vec<i32> = rows[0].lines.iter().map(|l| l.baseline_tw).collect();
    assert_eq!(baselines, vec![1210, 1210, 1510, 1810]);
    assert_eq!(rows[0].lines[3].box_tw.x0_tw, 4000);
    assert_eq!(rows[1].top_tw, 1910);
    assert_eq!(rows[1].lines[0].baseline_tw, 2120);
}

#[test]
fn exact_rule_in_a_cell_uses_the_t12a_box() {
    // Gap 3 of T17c closed: under `exact { twips: 400 }` the cell line
    // is a box with a = round(0.8 * 400) = 320 and d = 80 - the first
    // baseline is 1010 + 320 = 1330, the second one exact step lower
    // at 1730, the content bottom 1810 and the row
    // 10 + (320 + 400 + 80) = 810 tall. The next row's normal cell
    // anchors at the boundary law, not the pitch shortcut:
    // 1810 + 10 + 200 = 2020.
    let mut exact_cell = cell_para(cell_lines(0, 2));
    exact_cell.line_rule = LineRule::Exact { twips: 400 };
    let rows = vec![
        row(vec![TableCellFlow {
            paragraphs: vec![exact_cell],
            blocks: Vec::new(),
            v_align: VAlign::Top,
            vmerge_host: false,
            vmerge_rows: 0,
            blank: false,
            opens_blank: false,
        }]),
        text_row(1),
    ];
    let pages = run(&doc(
        Vec::new(),
        vec![table(rows)],
        vec![FlowBlock::Table(0)],
    ));
    let rows = &pages[0].tables[0].rows;
    let baselines: Vec<i32> = rows[0].lines.iter().map(|l| l.baseline_tw).collect();
    assert_eq!(baselines, vec![1330, 1730]);
    assert_eq!(rows[0].height_tw, 810);
    assert_eq!(rows[1].top_tw, 1810);
    assert_eq!(rows[1].lines[0].baseline_tw, 2020);
}

#[test]
fn continue_cells_contribute_no_height() {
    // Law L5: a continue cell carries no paragraphs. A row of only
    // continue cells is 0 tall and places no line - the following row
    // anchors at the same boundary (a declared gap: never measured in
    // the corpus, the merged region belongs to its restart row).
    let rows = vec![
        text_row(1),
        row(vec![continue_cell(), continue_cell()]),
        text_row(1),
    ];
    let pages = run(&doc(
        Vec::new(),
        vec![table(rows)],
        vec![FlowBlock::Table(0)],
    ));
    let rows = &pages[0].tables[0].rows;
    assert_eq!(rows[0].height_tw, 310);
    assert_eq!(rows[1].height_tw, 0);
    assert!(rows[1].lines.is_empty());
    assert_eq!(rows[1].top_tw, 1310);
    assert_eq!(rows[2].top_tw, 1310);
    assert_eq!(rows[2].lines[0].baseline_tw, 1520);
}

#[test]
fn a_table_of_only_continue_rows_places_nothing() {
    // The degenerate table (no restart row anywhere) occupies no
    // space and places no line. Re-pin (L-FINALSECT-EMPTY, the F2
    // probe): a document whose content places nothing still renders
    // ONE blank page - LibreOffice's universal minimum (the pre-law
    // zero-page output was an unreadable PDF, not parity).
    let pages = run(&doc(
        Vec::new(),
        vec![table(vec![row(vec![continue_cell()])])],
        vec![FlowBlock::Table(0)],
    ));
    assert_eq!(pages.len(), 1, "one blank page, the document minimum");
    assert!(pages[0].lines.is_empty());
    assert!(
        pages[0].tables.is_empty(),
        "the degenerate table places nothing"
    );
}

// --- the page split ---------------------------------------------------------

#[test]
fn table_splits_at_row_granularity() {
    // 14 one-line rows: row k anchors its first line at 1210 + 310k,
    // which fits while 1210 + 310k + 100 <= 5000 - rows 0..11 stay on
    // page 0 (the last at 4620 + 100 = 4720). Row 12 does not fit and
    // moves whole: it re-opens the table on page 1 at the page-top
    // anchor (1000 + 10 + 200 = 1210), flagged as a continuation.
    let rows: Vec<TableRowFlow> = (0..14).map(|_| text_row(1)).collect();
    let doc = doc(Vec::new(), vec![table(rows)], vec![FlowBlock::Table(0)]);
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].tables[0].rows.len(), 12);
    assert!(!pages[0].tables[0].rows[11].split);
    let reopened = &pages[1].tables[0];
    assert_eq!(pages[1].lines.len(), 0);
    assert_eq!(reopened.rows.len(), 2);
    assert_eq!(reopened.rows[0].row, 12);
    assert!(reopened.rows[0].continuation);
    assert!(!reopened.rows[0].split);
    assert_eq!(reopened.rows[0].top_tw, 1000);
    assert_eq!(reopened.rows[0].lines[0].baseline_tw, 1210);
    assert_eq!(reopened.rows[1].lines[0].baseline_tw, 1520);
    // Determinism: the pure function returns the same pages twice.
    assert_eq!(run(&doc), pages);
}

#[test]
fn row_splits_at_line_granularity() {
    // One row of 16 lines: line j sits at 1210 + 300j, fitting while
    // 1210 + 300j + 100 <= 5000 - lines 0..12 stay on page 0 (13
    // lines, the last at 4810 + 100 = 4910), line 13 does not fit.
    // The row splits: page 0 carries a split fragment 10 + 3900 tall,
    // page 1 re-anchors the remaining three lines at 1210/1510/1810
    // as a continuation (no widow rules inside cells - L4).
    let rows = vec![row(vec![cell(cell_lines(0, 16))])];
    let pages = run(&doc(
        Vec::new(),
        vec![table(rows)],
        vec![FlowBlock::Table(0)],
    ));
    assert_eq!(pages.len(), 2);
    let first = &pages[0].tables[0].rows[0];
    assert_eq!(first.lines.len(), 13);
    assert!(first.split);
    assert!(!first.continuation);
    assert_eq!(first.height_tw, 3910);
    assert_eq!(first.lines[12].baseline_tw, 4810);
    let second = &pages[1].tables[0].rows[0];
    assert_eq!(second.row, 0);
    assert!(second.continuation);
    assert!(!second.split);
    assert_eq!(second.top_tw, 1000);
    assert_eq!(second.height_tw, 910);
    let baselines: Vec<i32> = second.lines.iter().map(|l| l.baseline_tw).collect();
    assert_eq!(baselines, vec![1210, 1510, 1810]);
}

#[test]
fn table_after_a_hard_break_anchors_at_the_page_top() {
    // R-12 D8: the hard break closes the page after the paragraph and
    // the table restarts at the text top (t6 page 2: 850 + 10 + A).
    let pages = run(&doc(
        vec![para(vec![LineFlow {
            page_break_after: true,
            column_break_after: false,
            image_height_tw: None,
            ..body_line()
        }])],
        vec![table(vec![text_row(1)])],
        vec![FlowBlock::Paragraph(0), FlowBlock::Table(0)],
    ));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 1);
    assert!(pages[1].lines.is_empty());
    let row = &pages[1].tables[0].rows[0];
    assert_eq!(row.top_tw, 1000);
    assert_eq!(row.lines[0].baseline_tw, 1210);
}

#[test]
fn the_progress_rule_places_a_line_that_fits_no_page() {
    // A single cell line with D=4800 (content 5000 against a 4000
    // area) lands on the empty page anyway - the paginator never
    // stalls, exactly like the paragraph progress rule.
    let huge = LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 240.0,
        single_tw: 300,
        blank_single_tw: 0,
    };
    let line = LineFlow {
        metrics: huge,
        ..cell_line(0)
    };
    let pages = run(&doc(
        Vec::new(),
        vec![table(vec![row(vec![cell(vec![line])])])],
        vec![FlowBlock::Table(0)],
    ));
    assert_eq!(pages.len(), 1);
    let row = &pages[0].tables[0].rows[0];
    assert_eq!(row.lines[0].baseline_tw, 1210);
    assert_eq!(row.lines[0].box_tw.height_tw, 5000);
    assert_eq!(row.height_tw, 5010);
}

#[test]
fn keepnext_does_not_pull_across_a_table() {
    // Tables are keepNext barriers: paragraph A (keepNext) stays on
    // page 0 with the 11 rows that fit, and only paragraph B moves to
    // page 1. The geometry: A at 1200, content bottom 1300; the table
    // rows anchor at 1510 + 310k, rows 0..10 fit (row 10 at 4610,
    // bottom 4710); B would sit at 4610 + 300 + 10 = 4920, and
    // 4920 + 100 > 5000 moves it.
    let rows: Vec<TableRowFlow> = (0..11).map(|_| text_row(1)).collect();
    let pages = run(&doc(
        vec![
            ParagraphFlow {
                after_autospacing: None,
                before_autospacing: None,
                keep_with_next: true,
                ..para(vec![body_line()])
            },
            para(vec![body_line()]),
        ],
        vec![table(rows)],
        vec![
            FlowBlock::Paragraph(0),
            FlowBlock::Table(0),
            FlowBlock::Paragraph(1),
        ],
    ));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 1, "paragraph A stays behind");
    assert_eq!(pages[0].lines[0].baseline_tw, 1200);
    assert_eq!(pages[0].tables[0].rows.len(), 11);
    assert_eq!(pages[1].lines.len(), 1);
    assert_eq!(pages[1].lines[0].baseline_tw, 1200);
}

// --- compatibility and validation -------------------------------------------

#[test]
fn empty_blocks_read_the_paragraphs_in_order() {
    // The pre-T17d convention: with no blocks the paragraphs paginate
    // in vector order - the frozen T11 behavior byte for byte.
    let pages = run(&doc(
        vec![para(vec![body_line()]); 3],
        Vec::new(),
        Vec::new(),
    ));
    assert_eq!(pages.len(), 1);
    let baselines: Vec<i32> = pages[0].lines.iter().map(|l| l.baseline_tw).collect();
    assert_eq!(baselines, vec![1200, 1500, 1800]);
}

#[test]
fn validation_rejects_incoherent_tables() {
    // A block pointing at a missing table.
    let error = err(&doc(
        vec![para(vec![body_line()])],
        Vec::new(),
        vec![FlowBlock::Table(0)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));

    // A table citing a missing section.
    let mut bad = table(vec![text_row(1)]);
    bad.section = 1;
    let error = err(&doc(Vec::new(), vec![bad], vec![FlowBlock::Table(0)]));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));

    // A cell paragraph without lines.
    let empty = row(vec![TableCellFlow {
        paragraphs: vec![CellParagraphFlow {
            lead_single_tw: 240,
            contextual_spacing: false,
            style_id: None,
            note_flows: Vec::new(),
            ink_exceed_tw: 0,
            widow_control: true,
            lines: Vec::new(),
            ..cell_para(Vec::new())
        }],
        blocks: Vec::new(),
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }]);
    let error = err(&doc(
        Vec::new(),
        vec![table(vec![empty])],
        vec![FlowBlock::Table(0)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));

    // A paragraph referenced twice (with blocks present, every
    // paragraph is referenced exactly once).
    let error = err(&doc(
        vec![para(vec![body_line()])],
        Vec::new(),
        vec![FlowBlock::Paragraph(0), FlowBlock::Paragraph(0)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));

    // A block pointing at a missing paragraph.
    let error = err(&doc(
        vec![para(vec![body_line()])],
        Vec::new(),
        vec![FlowBlock::Paragraph(1)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));
}

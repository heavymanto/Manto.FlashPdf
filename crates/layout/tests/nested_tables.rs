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

//! L1 suite of the nested table placement (task T22b, campaign "50
//! uguali", I-06 amendment - ratifica differita alla revisione di
//! campagna, pattern batch T12). The laws LN1-LN5 come from the
//! T22b passo 0 black-box probes on the golden master
//! (`TMP\t22\t22b\verbale-passo0.md`, leg-10 page 6 content stream,
//! exact to the twip):
//!
//! - **LN1**: the nested table keeps its declared grid verbatim;
//!   its left border edge sits at the host cell's content-box left
//!   (`host_left + X_start + 108`), carried by
//!   `NestedGeometry::left_rel_tw`;
//! - **LN2**: the render clip is the host cell's right border edge
//!   (`host_left + X_end + bt`), carried by
//!   `NestedGeometry::clip_rel_tw` and emitted as
//!   `PageTable::clip_right_tw` on every nested fragment;
//! - **LN3**: the nested top boundary is the previous line's
//!   content bottom plus its paragraph's `after` (the cell content
//!   top when the table opens the cell - declared, zero measured
//!   instances); the nested rows follow the T17 law verbatim; the
//!   cell content bottom is the nested footprint end,
//!   `(rows+1)·bt + Σ content`;
//! - **LN4** (engine side, law verified there): an empty paragraph
//!   following a nested table collapses to zero height - this
//!   suite receives the cell already without it;
//! - **LN5**: the departing unit of a host row that ends with a
//!   nested table is the deepest placed line, nested lines
//!   included - the outgoing boundary reads it through the
//!   ordinary table->paragraph law.
//!
//! The frame of every test (unless stated): text area y=1000..5000,
//! column at x=1000 6000 tw wide; the cell/body line A=200, D=100,
//! single=300 tw; the host table: border 10 tw, left offset -108
//! (law L1), grid [3000, 3000]; the nested table: border 10 tw,
//! grid [1500, 1500], host-relative geometry left 108 (the host
//! cell's content-box left) and clip 3010 (the host cell's right
//! border edge).

use docx_model::VAlign;
use layout::{
    CellBlock, CellParagraphFlow, Document, FlowBlock, LayoutError, LineFlow, NestedGeometry,
    Notes, Page, ParagraphFlow, SectionFrame, TableCellFlow, TableFlow, TableRowFlow, paginate,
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

/// A frame with a custom text bottom (the split tests).
fn frame_bottom(bottom: i32) -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_bottom_tw: bottom,
        ..frame()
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

/// One host cell line of column 0 (the tables.rs fixture): the box
/// is host-table-relative, 108 tw inside the column, 216 narrower.
fn host_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 108,
        box_width_tw: 2784,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

/// One nested-table line of column 0: the box is
/// nested-table-relative, 108 tw inside the 1500 tw column.
fn nested_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 108,
        box_width_tw: 1284,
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

/// One nested cell: a single paragraph of `count` lines.
fn nested_cell(count: usize) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para((0..count).map(|_| nested_line()).collect())],
        blocks: Vec::new(),
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

/// One nested row of `count` lines in its single column.
fn nested_row(count: usize) -> TableRowFlow {
    TableRowFlow {
        cells: vec![nested_cell(count)],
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

/// The nested table: border 10 tw, grid [1500, 1500], host-relative
/// geometry per laws LN1/LN2 (content-box left 108, right border
/// edge 3010).
fn nested_table(rows: Vec<TableRowFlow>) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![1500, 1500],
        entry_bt_tw: (rows).first().map(|r| r.border_top_tw).unwrap_or(0),
        rows,
        nested: Some(NestedGeometry {
            left_rel_tw: 108,
            clip_rel_tw: 3010,
        }),
    }
}

/// One host cell: a leading paragraph of `count` lines followed by
/// the nested table (index 1).
fn host_cell(count: usize) -> TableCellFlow {
    TableCellFlow {
        paragraphs: vec![cell_para((0..count).map(|_| host_line()).collect())],
        blocks: vec![CellBlock::Paragraph(0), CellBlock::Table(1)],
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

/// One host cell whose content is only the nested table (LN3's
/// declared zero-instance opening, the progress-rule fixture).
fn host_cell_table_only() -> TableCellFlow {
    TableCellFlow {
        paragraphs: Vec::new(),
        blocks: vec![CellBlock::Table(1)],
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    }
}

/// One host row of the given cells.
fn host_row(cells: Vec<TableCellFlow>) -> TableRowFlow {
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

/// The host table: border 10 tw, left offset -108, grid
/// [3000, 3000].
fn host_table(rows: Vec<TableRowFlow>) -> TableFlow {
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

/// A plain body paragraph of section 0 at the column origin.
fn para() -> ParagraphFlow {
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
        lines: vec![LineFlow {
            metrics: body(),
            box_left_tw: 0,
            box_width_tw: 6000,
            page_break_after: false,
            column_break_after: false,
            image_height_tw: None,
        }],
        page_break_before: false,
        begins_with_page_break: false,
    }
}

/// A document of one section with the given paragraphs, tables,
/// blocks and frame.
fn doc_with(
    frame: SectionFrame,
    paragraphs: Vec<ParagraphFlow>,
    tables: Vec<TableFlow>,
    blocks: Vec<FlowBlock>,
) -> Document {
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
        sections: vec![frame],
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables,
        blocks,
    }
}

fn doc(paragraphs: Vec<ParagraphFlow>, tables: Vec<TableFlow>, blocks: Vec<FlowBlock>) -> Document {
    doc_with(frame(), paragraphs, tables, blocks)
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

fn err(doc: &Document) -> LayoutError {
    paginate(doc).expect_err("the document must not paginate")
}

/// The standard one-row host fixture: a leading paragraph and the
/// nested table in cell 0.
fn standard() -> Document {
    doc(
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![host_cell(1)])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0)],
    )
}

// --- LN1/LN2: the placement and the clip ------------------------------------

#[test]
fn nested_table_places_inside_the_host_cell() {
    // The host opens at the page top (b0 = 1000, content 1010) and
    // the leading paragraph anchors at 1210 (the tables.rs law).
    // LN3: the nested top boundary is the paragraph's content
    // bottom plus its `after` (0) = 1310; its content starts one
    // border lower (1320) and its first line one ascent below that
    // (1520). The nested footprint ends at 1620 + 10 = 1630 (law
    // LN3: (rows+1)·bt + content), so the host row is 630 tall.
    // LN1: the nested left border sits at the host cell's
    // content-box left, 892 + 108 = 1000, its first line box at
    // 1108. LN2: the clip is the host cell's right border edge,
    // 892 + 3000 + 10 = 3902.
    let pages = run(&standard());
    assert_eq!(pages.len(), 1);
    let tables = &pages[0].tables;
    assert_eq!(tables.len(), 2, "one entry per table");
    assert_eq!(tables[0].table, 0, "the host entry comes first");
    assert_eq!(tables[1].table, 1, "the nested entry follows");
    let host = &tables[0];
    assert_eq!(host.left_tw, 892);
    assert_eq!(host.clip_right_tw, None, "a top-level table has no clip");
    assert_eq!(host.rows.len(), 1);
    let row = &host.rows[0];
    assert_eq!(row.top_tw, 1000);
    assert_eq!(row.height_tw, 630);
    assert!(!row.split);
    assert!(!row.continuation);
    assert_eq!(row.lines.len(), 1, "the leading paragraph line");
    let line = &row.lines[0];
    assert_eq!((line.cell, line.paragraph, line.line), (0, 0, 0));
    assert_eq!(line.baseline_tw, 1210);
    assert_eq!(line.box_tw.x0_tw, 1000);
    assert_eq!(line.box_tw.y0_tw, 1010);
    assert_eq!(line.box_tw.width_tw, 2784);
    assert_eq!(line.box_tw.height_tw, 300);
    let nested = &tables[1];
    assert_eq!(nested.left_tw, 1000, "LN1: the host cell content-box left");
    assert_eq!(
        nested.clip_right_tw,
        Some(3902),
        "LN2: the host cell right border edge"
    );
    assert_eq!(nested.rows.len(), 1);
    let row = &nested.rows[0];
    assert_eq!(row.top_tw, 1310);
    assert_eq!(row.height_tw, 310);
    assert!(!row.split);
    assert!(!row.continuation);
    assert_eq!(row.lines.len(), 1);
    let line = &row.lines[0];
    assert_eq!((line.cell, line.paragraph, line.line), (0, 0, 0));
    assert_eq!(line.baseline_tw, 1520);
    assert_eq!(line.box_tw.x0_tw, 1108);
    assert_eq!(line.box_tw.y0_tw, 1320);
    assert_eq!(line.box_tw.width_tw, 1284);
    assert_eq!(line.box_tw.height_tw, 300);
    // Determinism: the pure function returns the same pages twice.
    assert_eq!(run(&standard()), pages);
}

#[test]
fn nested_boundary_reads_the_previous_paragraph_after() {
    // LN3: the boundary term is the departing paragraph's `after`
    // only - with after=200 the nested top moves to
    // 1310 + 200 = 1510, its content to 1520, its first line to
    // 1720 and the host row to 830 tall (content bottom 1830).
    let mut cell = host_cell(1);
    cell.paragraphs[0].spacing_after_tw = 200;
    let document = doc(
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![cell])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0)],
    );
    let pages = run(&document);
    let host = &pages[0].tables[0];
    assert_eq!(host.rows[0].height_tw, 830);
    let nested = &pages[0].tables[1];
    assert_eq!(nested.rows[0].top_tw, 1510);
    assert_eq!(nested.rows[0].lines[0].baseline_tw, 1720);
}

#[test]
fn a_paragraph_after_the_nested_table_anchors_at_the_footprint() {
    // The declared law (zero measured instances): a paragraph
    // following the nested table anchors like a normal cell
    // paragraph at the footprint end - its first line one ascent
    // below 1630, at 1830; the host row grows to 930.
    let mut cell = host_cell(1);
    cell.paragraphs.push(cell_para(vec![host_line()]));
    cell.blocks.push(CellBlock::Paragraph(1));
    let document = doc(
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![cell])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0)],
    );
    let pages = run(&document);
    let host = &pages[0].tables[0];
    assert_eq!(host.rows[0].height_tw, 930);
    let baselines: Vec<i32> = host.rows[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw)
        .collect();
    assert_eq!(baselines, vec![1210, 1830]);
    assert_eq!(host.rows[0].lines[1].paragraph, 1);
}

// --- the atomic split --------------------------------------------------------

#[test]
fn a_nested_table_without_room_for_a_row_moves_whole() {
    // A frame ending at 1600: the leading paragraph fits (content
    // bottom 1310) but the nested first line does not (1520 + 100
    // > 1600). No nested row fits, so the table
    // defers whole, the row splits after the paragraph line and
    // the continuation re-anchors the nested table at the fresh
    // fragment's content top (LN3's opening law: b_n = 1010,
    // content 1020, first line 1220). The host fragment on page 1
    // carries no line of its own but materializes around the
    // nested entry.
    let document = doc_with(
        frame_bottom(1600),
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![host_cell(1)])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0)],
    );
    let pages = run(&document);
    assert_eq!(pages.len(), 2);
    // Page 0: the split fragment with the paragraph line only.
    let host = &pages[0].tables[0];
    assert_eq!(pages[0].tables.len(), 1, "the nested table defers whole");
    assert_eq!(host.rows.len(), 1);
    assert!(host.rows[0].split);
    assert!(!host.rows[0].continuation);
    assert_eq!(host.rows[0].height_tw, 310);
    assert_eq!(host.rows[0].lines.len(), 1);
    assert_eq!(host.rows[0].lines[0].baseline_tw, 1210);
    // Page 1: the host continuation (lineless, around the nested)
    // and the re-anchored nested table.
    assert_eq!(pages[1].tables.len(), 2);
    let host = &pages[1].tables[0];
    assert_eq!(host.table, 0);
    assert!(!host.rows[0].split);
    assert!(host.rows[0].continuation);
    assert_eq!(host.rows[0].top_tw, 1000);
    assert_eq!(host.rows[0].height_tw, 330);
    assert!(host.rows[0].lines.is_empty());
    let nested = &pages[1].tables[1];
    assert_eq!(nested.table, 1);
    assert_eq!(nested.rows[0].top_tw, 1010);
    assert_eq!(nested.rows[0].height_tw, 310);
    assert_eq!(nested.rows[0].lines[0].baseline_tw, 1220);
    assert_eq!(nested.rows[0].lines[0].box_tw.y0_tw, 1020);
    assert_eq!(nested.clip_right_tw, Some(3902));
}

#[test]
fn a_nested_table_taller_than_the_page_splits() {
    // L-NESTSPLIT re-pin (`sonda235.py`, case `lunga`): a nested table
    // taller than the text area used to overflow one page (a declared,
    // never measured lacuna); LibreOffice splits it. The first row opens at
    // 1010 and the frame ends at 5000: 12 rows of 310 tw, then the rest.
    let document = doc(
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![host_cell_table_only()])]),
            nested_table((0..20).map(|_| nested_row(1)).collect()),
        ],
        vec![FlowBlock::Table(0)],
    );
    let pages = run(&document);
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].tables[1].rows.len(), 12);
    assert_eq!(pages[1].tables[1].rows.len(), 8);
    assert_eq!(pages[1].tables[1].rows[0].top_tw, 1010);
}

// --- LN5: the outgoing anchor ------------------------------------------------

#[test]
fn a_row_ending_with_a_nested_table_anchors_the_next_paragraph() {
    // LN5: the departing unit of the row is the deepest placed
    // line, nested lines included - the nested first line at 1520,
    // not the leading paragraph at 1210 (which would sit ~40 pt
    // too high on leg-10). LN6 (T22i, leg-10 p6): the outgoing
    // table->paragraph step stacks the FULL border pile below the
    // departing line - round(D + A) + extra + before + the
    // departing table's border plus every ancestor's:
    // 1520 + 300 + 0 + 0 + 10 (nested) + 10 (host) = 1840. The
    // pre-T22i law stopped at the first border (1830), 11 tw short
    // of LibreOffice on the leg-10 measurement.
    let document = doc(
        vec![para()],
        vec![
            host_table(vec![host_row(vec![host_cell(1)])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    );
    let pages = run(&document);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].lines.len(), 1);
    assert_eq!(pages[0].lines[0].baseline_tw, 1840);
}

#[test]
fn a_doubly_nested_exit_stacks_the_whole_pile() {
    // LN6 by construction (no LibreOffice specimen - declared
    // lacuna): a chain host -> middle -> inner walks the whole
    // pile. The host opens at the page top (b0 = 1000) with a
    // table-only cell (LN3's opening law), the middle's cell is
    // table-only too, so the inner table carries the only line.
    // The exit step from the inner line is the natural term plus
    // THREE borders (inner + middle + host): the anchors are the
    // green T22b walk, only the outgoing step changes.
    let middle_cell = TableCellFlow {
        paragraphs: Vec::new(),
        blocks: vec![CellBlock::Table(2)],
        v_align: VAlign::Top,
        vmerge_host: false,
        vmerge_rows: 0,
        blank: false,
        opens_blank: false,
    };
    let middle = TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![1500, 1500],
        // L-ENTRY-BT flip: the single row's bt 10 (the `rows` expr
        // moves `middle_cell`, so the derived form cannot clone it).
        entry_bt_tw: 10,
        rows: vec![TableRowFlow {
            cells: vec![middle_cell],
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
        }],
        nested: Some(NestedGeometry {
            left_rel_tw: 108,
            clip_rel_tw: 3010,
        }),
    };
    let document = doc(
        vec![para()],
        vec![
            host_table(vec![host_row(vec![host_cell_table_only()])]),
            middle,
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0), FlowBlock::Paragraph(0)],
    );
    let pages = run(&document);
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].tables.len(), 3, "one entry per table");
    // The inner line: the deepest placed unit of the walk. The
    // table-only opening law chains twice - host b0 = 1000,
    // content 1010; middle boundary 1010, content 1020; inner
    // boundary 1020, content 1030, first line 1230.
    let inner = pages[0].tables[2]
        .rows
        .iter()
        .flat_map(|row| row.lines.iter())
        .map(|line| line.baseline_tw)
        .max()
        .expect("the inner table places its line");
    assert_eq!(inner, 1230);
    // The pile: natural 300 + inner 10 + middle 10 + host 10.
    assert_eq!(pages[0].lines[0].baseline_tw, inner + 330);
    assert_eq!(pages[0].lines[0].baseline_tw, 1560);
}

// --- validation ---------------------------------------------------------------

#[test]
fn validation_rejects_incoherent_nested_blocks() {
    // A cell block pointing at a missing paragraph.
    let mut cell = host_cell(1);
    cell.blocks[0] = CellBlock::Paragraph(3);
    let error = err(&doc(
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![cell])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));

    // A cell block pointing at a missing table.
    let mut cell = host_cell(1);
    cell.blocks[1] = CellBlock::Table(5);
    let error = err(&doc(
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![cell])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));

    // A nested table also referenced as a top-level block: a table
    // belongs to either the body flow or one host cell, never both.
    let error = err(&doc(
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![host_cell(1)])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0), FlowBlock::Table(1)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));

    // The same nested table referenced by two cells.
    let error = err(&doc(
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![
                host_cell(1),
                TableCellFlow {
                    paragraphs: Vec::new(),
                    blocks: vec![CellBlock::Table(1)],
                    v_align: VAlign::Top,
                    vmerge_host: false,
                    vmerge_rows: 0,
                    blank: false,
                    opens_blank: false,
                },
            ])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));

    // A cell paragraph never referenced by its blocks (with blocks
    // present, every paragraph is referenced exactly once).
    let mut cell = host_cell(1);
    cell.paragraphs.push(cell_para(vec![host_line()]));
    let error = err(&doc(
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![cell])]),
            nested_table(vec![nested_row(1)]),
        ],
        vec![FlowBlock::Table(0)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));

    // A table referenced by a cell block must carry its nested
    // geometry - the placement laws read it.
    let mut nested = nested_table(vec![nested_row(1)]);
    nested.nested = None;
    let error = err(&doc(
        Vec::new(),
        vec![host_table(vec![host_row(vec![host_cell(1)])]), nested],
        vec![FlowBlock::Table(0)],
    ));
    assert!(matches!(error, LayoutError::InvalidDocument(_)));
}

// --- L-NESTSPLIT: the nested table splits by rows ------------------------------

/// The nested rows of every page: `(row, split, continuation, lines)`.
fn nested_rows(pages: &[layout::Page]) -> Vec<Vec<(usize, bool, bool, usize)>> {
    pages
        .iter()
        .map(|page| {
            page.tables
                .iter()
                .filter(|table| table.table == 1)
                .flat_map(|table| &table.rows)
                .map(|row| (row.row, row.split, row.continuation, row.lines.len()))
                .collect()
        })
        .collect()
}

/// A host cell with one paragraph and a nested table of `rows`, in a frame
/// ending at 2500: three one-line rows fit under the paragraph.
fn split_document(rows: Vec<TableRowFlow>) -> Document {
    doc_with(
        frame_bottom(2500),
        Vec::new(),
        vec![
            host_table(vec![host_row(vec![host_cell(1)])]),
            nested_table(rows),
        ],
        vec![FlowBlock::Table(0)],
    )
}

#[test]
fn a_nested_table_splits_between_its_rows() {
    let pages = run(&split_document((0..5).map(|_| nested_row(1)).collect()));
    let whole = |row| (row, false, false, 1);
    assert_eq!(
        nested_rows(&pages),
        vec![vec![whole(0), whole(1), whole(2)], vec![whole(3), whole(4)]]
    );
    assert!(pages[0].tables[0].rows[0].split);
    assert!(pages[1].tables[0].rows[0].continuation);
    assert_eq!(pages[1].tables[1].rows[0].top_tw, 1010);
}

#[test]
fn a_nested_row_splits_between_its_lines() {
    let pages = run(&split_document(vec![nested_row(1), nested_row(5)]));
    let rows = nested_rows(&pages);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0][0], (0, false, false, 1));
    assert_eq!((rows[0][1].0, rows[0][1].1, rows[0][1].2), (1, true, false));
    assert_eq!((rows[1][0].0, rows[1][0].1, rows[1][0].2), (1, false, true));
    assert_eq!(rows[0][1].3 + rows[1][0].3, 5);
}

#[test]
fn a_nested_cant_split_row_moves_whole() {
    let mut tall = nested_row(4);
    tall.cant_split = true;
    let pages = run(&split_document(vec![nested_row(1), tall]));
    assert_eq!(
        nested_rows(&pages),
        vec![vec![(0, false, false, 1)], vec![(1, false, false, 4)]]
    );
}

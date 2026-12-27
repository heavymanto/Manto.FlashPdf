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

//! L-NOTECARRY: a table cell's committed footnotes must not be counted
//! again in a later candidate row's floor (L4-162 "Brief Purpose").
//! Fixture shape mirrors `notecarry.rs` (body paragraphs first, notes
//! after `Notes.start`) and the real L4-162 table 1: row 0 cell holds
//! four consecutive references (flows 0..2 here), table 2 is the
//! candidate row re-reading the same flows.

use docx_model::VAlign;
use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, NoteFlow, Notes, ParagraphFlow, SectionFrame,
    TableCellFlow, TableFlow, TableRowFlow, paginate,
};
use shaping::{LineMetrics, LineRule};

/// Body paragraphs placed before the note paragraphs (indices 0..BODY).
const BODY: usize = 10;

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

fn line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 0,
        box_width_tw: 6000,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn paragraph(lines: Vec<LineFlow>) -> ParagraphFlow {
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

fn cell_paragraph(lines: Vec<LineFlow>, note_flows: Vec<Vec<usize>>) -> CellParagraphFlow {
    CellParagraphFlow {
        lead_single_tw: 240,
        contextual_spacing: false,
        style_id: None,
        note_flows,
        ink_exceed_tw: 0,
        widow_control: true,
        line_rule: single(),
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        border_bottom: None,
        lines,
    }
}

fn row(paragraphs: Vec<CellParagraphFlow>) -> TableRowFlow {
    TableRowFlow {
        cells: vec![TableCellFlow {
            paragraphs,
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

fn table(rows: Vec<TableRowFlow>) -> TableFlow {
    TableFlow {
        floating_y_tw: None,
        top_float: None,
        section: 0,
        border_bottom_tw: 10,
        left_offset_tw: -108,
        grid: vec![6000],
        entry_bt_tw: 10,
        rows,
        nested: None,
    }
}

/// Table 1: row 0, one cell, one paragraph of three lines carrying the
/// consecutive references 4..6 (flows 0..2).
fn table_one() -> TableFlow {
    let lines = vec![line(), line(), line()];
    let notes = vec![vec![0], vec![1], vec![2]];
    table(vec![row(vec![cell_paragraph(lines, notes)])])
}

/// Table 2: the candidate row, its cell re-reading flows 0..2.
fn table_two() -> TableFlow {
    let notes = vec![vec![0, 1, 2]];
    table(vec![row(vec![cell_paragraph(vec![line()], notes)])])
}

fn document() -> Document {
    let start = BODY;
    let mut paragraphs: Vec<ParagraphFlow> = (0..BODY).map(|_| paragraph(vec![line()])).collect();
    paragraphs.extend((0..3).map(|_| paragraph(vec![line()])));
    let footnotes: Vec<NoteFlow> = (0..3)
        .map(|i| NoteFlow {
            paragraphs: vec![start + i],
        })
        .collect();
    let mut blocks = vec![FlowBlock::Table(0)];
    blocks.extend((0..BODY).map(FlowBlock::Paragraph));
    blocks.push(FlowBlock::Table(1));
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
        notes: Notes {
            start,
            footnotes,
            endnotes: Vec::new(),
            refs: Vec::new(),
            separator_tw: 255,
        },
        paragraphs,
        tables: vec![table_one(), table_two()],
        blocks,
    }
}

#[test]
fn committed_cell_notes_are_not_recounted_by_the_next_candidate() {
    let pages = paginate(&document()).expect("a valid document must paginate");
    let mut seen: Vec<usize> = Vec::new();
    for page in &pages {
        for note in &page.footnotes {
            assert!(
                !seen.contains(&note.paragraph),
                "note {} rendered twice",
                note.paragraph
            );
            seen.push(note.paragraph);
        }
    }
}

/// L-NOTEFOLLOW: a cell note whose reference rides the candidate row
/// does not block that row's fit. The body fills page 1 to the foot;
/// the row fits on page 1, its note does not, so the note follows to
/// page 2 while the row stays on page 1 (the L4-162 golden: "Brief
/// Purpose" on p12, its note 7 in the note area of p13).
fn wall_document(body: usize) -> Document {
    let paragraphs: Vec<ParagraphFlow> = (0..body + 6).map(|_| paragraph(vec![line()])).collect();
    let footnotes = vec![NoteFlow {
        paragraphs: (body..body + 6).collect(),
    }];
    let mut blocks: Vec<FlowBlock> = (0..body).map(FlowBlock::Paragraph).collect();
    blocks.push(FlowBlock::Table(0));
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
        notes: Notes {
            start: body,
            footnotes,
            endnotes: Vec::new(),
            refs: Vec::new(),
            separator_tw: 255,
        },
        paragraphs,
        tables: vec![table(vec![row(vec![cell_paragraph(
            vec![line()],
            vec![vec![0]],
        )])])],
        blocks,
    }
}

#[test]
fn a_pending_cell_note_does_not_block_its_candidate_row() {
    let pages = paginate(&wall_document(12)).expect("a valid document must paginate");
    let row_page = pages
        .iter()
        .position(|page| {
            page.tables
                .iter()
                .any(|t| t.rows.iter().any(|r| r.row == 0))
        })
        .expect("the candidate row must be placed");
    let note_page = pages
        .iter()
        .position(|page| page.footnotes.iter().any(|l| l.paragraph == 12))
        .expect("the cell note must be printed");
    assert_eq!(row_page, 0, "the row stays on the page its body fills");
    assert_eq!(note_page, 1, "the note follows to the next page");
}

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

//! L1 suite of the keep-chain retreat at a column top (T31i, law
//! L-KEEPCOL of the passo-0 verbale `TMP\t31\t31i\`, ratifica
//! differita). The black-box evidence: the real 2608.30231v1 title
//! page - LibreOffice keeps the author/abstract keepNext chain at
//! the top of column 2 and sends the failing Introduction line to
//! the next page, while the paginator retracted the WHOLE chain
//! onto a new page, emptying column 2 (the DEBUG-RETRACT trace of
//! the passo 0: `para 6 line 0 ... split 7 colstart 7`).
//!
//! The law: **a keep retreat never empties the current column**.
//! When the chain's head sits at the top of a non-first column,
//! the retreat is abandoned entirely (the keep is broken, the
//! geometric break applies: the failing line moves on, the chain
//! stays). The ADV1 page-level guard (`prev_first == 0`, one step
//! earlier) is untouched: a first column behaves like a page.
//!
//! The fixture mirrors the paper: a tall title alone in column 1,
//! the chain (author, date, abstract) taller than the column-1
//! remainder but fitting a fresh column, a footnote on the
//! abstract's last line pulling the col-2 fit floor up (the
//! asymmetry: `block_fits_fresh_page` does not see the note floor),
//! and a keepLines Introduction whose first line fails against the
//! raised floor.

use layout::{
    Document, LineFlow, LineNoteRef, NoteFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The standard two-column frame of the columns suite: text top
/// 1000, bottom 5000, columns from x=1000, 2800 tw wide, 400 gap -
/// 13 body lines per column.
fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 2800,
        column_count: 2,
        column_gap_tw: 400,
        column_widths_tw: Vec::new(),
        column_gaps_tw: Vec::new(),
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    }
}

/// The body line metrics: A=200, D=100, single=300 twips.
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
        box_width_tw: 2800,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn lines(count: usize) -> Vec<LineFlow> {
    (0..count).map(|_| line()).collect()
}

/// A paragraph of section 0 with the given keep flags.
fn para(lines: Vec<LineFlow>, keep_next: bool, keep_lines: bool) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: single(),
        keep_with_next: keep_next,
        keep_lines,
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

/// The paper title-page fixture: title (6 lines, no keeps), the
/// chain author/date/abstract (keepNext + keepLines each), the
/// Introduction (keepLines, `before` 300), one footnote referenced
/// on the abstract's last line.
fn document() -> Document {
    let body = vec![
        para(lines(6), false, false),
        para(lines(1), true, true),
        para(lines(1), true, true),
        para(lines(8), true, true),
        {
            let mut intro = para(lines(3), false, true);
            intro.spacing_before_tw = 300;
            intro
        },
    ];
    let tail = vec![para(lines(1), false, false)];
    let start = body.len();
    let mut paragraphs = body;
    paragraphs.extend(tail);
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
            footnotes: vec![NoteFlow {
                paragraphs: vec![start],
            }],
            endnotes: Vec::new(),
            refs: vec![LineNoteRef {
                paragraph: 3,
                line: 7,
                footnote: 0,
            }],
            separator_tw: 255,
        },
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

/// The (x0, baseline) of every body line of a page.
fn placed(page: &Page) -> Vec<(i32, i32)> {
    page.lines
        .iter()
        .map(|line| (line.box_tw.x0_tw, line.baseline_tw))
        .collect()
}

#[test]
fn the_keep_retreat_never_empties_the_current_column() {
    // The chain (author, date, abstract) is taller than the col-1
    // remainder (7 lines) but fits a fresh column (10 of 13): the
    // first retreat moves it to the top of column 2 - the LO law
    // of the real paper. Then the Introduction's first line fails
    // against the note-raised floor of column 2: the retreat must
    // NOT pull the chain off the column top - the chain stays, the
    // Introduction moves to the next page.
    let pages = run(&document());
    assert_eq!(pages.len(), 2, "two pages: title page + introduction");
    let first = placed(&pages[0]);
    // Column 1 of page 1: the title alone (the chain moved on).
    let col1: Vec<(i32, i32)> = first.iter().copied().filter(|(x, _)| *x == 1000).collect();
    assert_eq!(
        col1,
        vec![
            (1000, 1200),
            (1000, 1500),
            (1000, 1800),
            (1000, 2100),
            (1000, 2400),
            (1000, 2700),
        ],
        "the title alone in column 1"
    );
    // Column 2 of page 1: the whole chain STAYS at the column top
    // (author, date, abstract = 10 lines) - never emptied.
    let col2: Vec<(i32, i32)> = first.iter().copied().filter(|(x, _)| *x == 4200).collect();
    assert_eq!(
        col2,
        vec![
            (4200, 1200),
            (4200, 1500),
            (4200, 1800),
            (4200, 2100),
            (4200, 2400),
            (4200, 2700),
            (4200, 3000),
            (4200, 3300),
            (4200, 3600),
            (4200, 3900),
        ],
        "the chain stays at the top of column 2 (the retreat never \
         empties the column)"
    );
    // The footnote of the abstract's last line lands on page 1.
    assert_eq!(pages[0].footnotes.len(), 1, "the footnote on page 1");
    // Page 2: the Introduction alone, in column 1 (the `before`
    // suppressed at the page top).
    assert_eq!(
        placed(&pages[1]),
        vec![(1000, 1200), (1000, 1500), (1000, 1800)],
        "the Introduction moves on, alone"
    );
}

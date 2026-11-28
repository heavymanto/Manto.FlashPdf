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

//! L1 tests of the per-column note placement (T31j, law
//! L-NOTECOL; ratifica differita): in a multi-column section each
//! footnote renders at the bottom of the COLUMN that carries its reference,
//! and the body fit floor rises only on that column. The default
//! LibreOffice behavior, confirmed by the synthetic probe
//! (`TMP\t31\t31j\probe_notecol.py`: a 2-column document with
//! references in both columns puts col1's note at col1's bottom
//! and col2's notes at col2's bottom) and by the real 2512.07725v1
//! (p3: the notes land in col1, the column of both references,
//! col2 fills to its full depth; the driver of its +96/+106 pt
//! drift jumps - we place the stack at the page bottom and raise
//! the floor on BOTH columns).
//!
//! Census: only tec-10 (corpus and campaign) is multi-column with
//! notes - the frozen raster class moves toward the golden, the
//! re-freeze protocol T12a applies.
//!
//! RED stage: runtime - the note lines all place at the first
//! column's left edge with one page-wide floor.

use layout::{
    CellParagraphFlow, Document, FlowBlock, LineFlow, LineNoteRef, NoteFlow, Notes,
    ParagraphFlow, SectionFrame, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The columns.rs frame: text 1000..5000, two columns of 2800 tw
/// from x=1000 and x=4200.
fn frame() -> SectionFrame {
    SectionFrame {
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 2800,
        column_count: 2,
        column_gap_tw: 400,
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    }
}

fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        descent_pt: 5.0,
        single_tw: 300,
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
    }
}

fn lines(count: usize) -> Vec<LineFlow> {
    (0..count).map(|_| line()).collect()
}

fn para(lines: Vec<LineFlow>) -> ParagraphFlow {
    ParagraphFlow {
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: single(),
        keep_with_next: false,
        keep_lines: false,
        contextual_spacing: false,
        style_key: None,
        widow_control: true,
        border_bottom: None,
        lines,
    }
}

/// A 24-line body paragraph (widow control off): line 3 carries
/// the col1 reference, line 16 the col2 one. One one-line note
/// each, numbered by reference order.
fn document() -> Document {
    let body = vec![para(lines(24))];
    let tail = vec![para(lines(1)), para(lines(1))];
    let start = body.len();
    let mut paragraphs = body;
    paragraphs.extend(tail);
    Document {
        textboxes: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: Notes {
            start,
            footnotes: vec![NoteFlow { paragraphs: vec![start] }, NoteFlow {
                paragraphs: vec![start + 1],
            }],
            endnotes: Vec::new(),
            refs: vec![
                LineNoteRef { paragraph: 0, line: 3, footnote: 0 },
                LineNoteRef { paragraph: 0, line: 16, footnote: 1 },
            ],
        },
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    }
}

fn run(doc: &Document) -> Vec<layout::Page> {
    paginate(doc).expect("a valid document must paginate")
}

#[test]
fn each_note_lands_in_the_column_of_its_reference() {
    // Col1 carries the reference on line 3, col2 the one on line
    // 16 (col1 holds 11 lines above the note floor, so line 16 is
    // col2's 6th line). The law: note 0 (1 line) bottom-anchors
    // in COL1 - x0 1000, baseline 4900 - and note 1 in COL2 - x0
    // 4200, baseline 4900.
    let mut doc = document();
    doc.paragraphs[0].widow_control = false;
    let pages = run(&doc);
    assert_eq!(pages.len(), 1, "24 lines fit one 2-column page");
    let page = &pages[0];
    let notes: Vec<(i32, i32)> = page
        .footnotes
        .iter()
        .map(|n| (n.box_tw.x0_tw, n.baseline_tw))
        .collect();
    assert_eq!(
        notes,
        vec![(1000, 4900), (4200, 4900)],
        "each note bottom-anchors in its reference's column"
    );
}

#[test]
fn the_body_floor_rises_only_on_the_noting_column() {
    // Col1's note stack (1 line + separator, the separator top at
    // 4596) leaves room for 11 body lines (the 12th baseline 4500
    // + D 100 = 4600 exceeds it); col2 carries NO note and fills
    // to its full 13 lines (baselines 1200..4800).
    let mut doc = document();
    doc.paragraphs[0].widow_control = false;
    let pages = run(&doc);
    let page = &pages[0];
    let col1: Vec<i32> = page
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw == 1000)
        .map(|l| l.baseline_tw)
        .collect();
    let col2: Vec<i32> = page
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw == 4200)
        .map(|l| l.baseline_tw)
        .collect();
    assert_eq!(col1.len(), 11, "col1 stops above its note area");
    assert_eq!(*col1.last().unwrap(), 4200, "the 11th line at 4200");
    assert_eq!(col2.len(), 13, "col2 fills to the full bottom");
    assert_eq!(*col2.last().unwrap(), 4800, "the 13th line at 4800");
    assert_eq!(
        page.lines.len(),
        24,
        "all 24 lines place on the page"
    );
}

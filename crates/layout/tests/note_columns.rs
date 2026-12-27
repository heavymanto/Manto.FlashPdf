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
    Document, LineFlow, LineNoteRef, NoteFlow, Notes, ParagraphFlow, SectionFrame, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The columns.rs frame: text 1000..5000, two columns of 2800 tw
/// from x=1000 and x=4200.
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

/// The note-carrying document: a `body_lines`-line paragraph
/// (widow control off) whose refs ride `col1_line` (column 1) and,
/// when `col2_line` is Some, a later line (column 2). One one-line
/// note per reference, numbered by reference order.
fn document(body_lines: usize, col1_line: usize, col2_line: Option<usize>) -> Document {
    let body = vec![para(lines(body_lines))];
    let start = body.len();
    let mut paragraphs = body;
    let mut footnotes = Vec::new();
    let mut refs = Vec::new();
    let mut tail = 0;
    refs.push(LineNoteRef {
        paragraph: 0,
        line: col1_line,
        footnote: 0,
    });
    footnotes.push(NoteFlow {
        paragraphs: vec![start],
    });
    paragraphs.push(para(lines(1)));
    tail += 1;
    if let Some(line) = col2_line {
        refs.push(LineNoteRef {
            paragraph: 0,
            line,
            footnote: tail,
        });
        footnotes.push(NoteFlow {
            paragraphs: vec![start + tail],
        });
        paragraphs.push(para(lines(1)));
    }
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
            refs,
            separator_tw: 255,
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
    // Both columns carry a reference (line 3 in col1, line 16 in
    // col2 - col1 holds 11 lines above its note floor, so line 16
    // is col2's 6th line). The law: note 0 (1 line) bottom-anchors
    // in COL1 - x0 1000, baseline 4900 - and note 1 in COL2 - x0
    // 4200, baseline 4900. Col1 fills 11 lines (the 12th bottom
    // 4600 crosses the floor 4396) and col2, whose own reference
    // raises its floor from line 16 on, fills its own 11 lines:
    // 22 body lines, one page.
    let mut doc = document(22, 3, Some(16));
    doc.paragraphs[0].widow_control = false;
    let pages = run(&doc);
    assert_eq!(pages.len(), 1, "22 lines fit one 2-column page");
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
    assert_eq!(
        page.footnote_separators.len(),
        2,
        "one separator per noting column"
    );
}

#[test]
fn the_body_floor_rises_only_on_the_noting_column() {
    // Only col1 carries a reference (line 3): col1's note stack (1
    // line + separator, the floor at 4396) leaves room for 11 body
    // lines (the 12th baseline 4500 + D 100 = 4600 crosses it);
    // col2 carries NO note and keeps its full depth - 13 lines
    // (baselines 1200..4800). All 24 lines place on one page.
    let mut doc = document(24, 3, None);
    doc.paragraphs[0].widow_control = false;
    let pages = run(&doc);
    assert_eq!(pages.len(), 1, "the freed column 2 holds the rest");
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
    assert_eq!(page.lines.len(), 24, "all 24 lines place on the page");
    assert_eq!(
        page.footnote_separators.len(),
        1,
        "only the noting column carries a separator"
    );
}

/// T31v (the 07725 p4c2 law, ratifica differita): when a note
/// whose reference rides the CANDIDATE line cannot fit under the
/// body already placed in the column, LibreOffice defers the LINE
/// together with its note - the golden master stops p4 column 2 at
/// "(including directly privacy-impacting ones" and moves "like
/// the Storage Access API [3] ..." (plus its widow twin, R-12 D5)
/// to the NEXT PAGE's first column, where note 3 bottom-anchors
/// (`TMP\t31\t7725`, the p5c1 probe). The T31l wording "the line
/// whose reference is deferred can still place" is corrected: it
/// cannot - the line and the note travel together.
#[test]
fn a_line_whose_note_cannot_fit_defers_with_it() {
    // 25 body lines, widow control off, the reference on line
    // index 12 (the 13th, baseline 4800 - it fits the RAW bottom
    // 5000). Lines 0..11 fill the column to baseline 4500 (bottom
    // 4600); the note floor with one note is 4396, so the join
    // test fails (4600 > 4396): the note defers AND THE LINE MUST
    // DEFER TOO - not place at 4800 leaving the note behind.
    let mut doc = document(25, 12, None);
    doc.paragraphs[0].widow_control = false;
    let pages = run(&doc);
    assert_eq!(pages.len(), 2, "the noting line opens a second page");
    let p1 = &pages[0];
    let col1: Vec<i32> = p1
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw == 1000)
        .map(|l| l.baseline_tw)
        .collect();
    assert_eq!(col1.len(), 12, "col1 stops before the noting line");
    assert_eq!(*col1.last().unwrap(), 4500, "the 12th line at 4500");
    // Fixture correction (documented): the deferral is
    // COLUMN-scoped, not page-scoped - in the next column the note
    // re-joins (an empty column admits everything, T31j's column
    // law) and the line places THERE with its note bottom-anchored
    // in that column. The real 07725 p4c2 case deferred to the next
    // PAGE only because column 2 was the page's LAST column. The
    // first expectation (col1 stops before the noting line, which
    // never stays behind its note) is the measured law; the
    // cross-column retry shape is the column law's consequence.
    let col2: Vec<i32> = p1
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw == 4200)
        .map(|l| l.baseline_tw)
        .collect();
    assert_eq!(col2.len(), 11, "col2 holds the noting line and 10 more");
    assert_eq!(col2[0], 1200, "the noting line leads col2 at the top");
    let noting = p1
        .lines
        .iter()
        .find(|l| l.box_tw.x0_tw == 4200)
        .expect("the noting line places in col2");
    assert_eq!(noting.line, 12, "it is the 13th line");
    assert_eq!(p1.footnotes.len(), 1, "the note renders on page 1");
    assert_eq!(
        p1.footnotes[0].box_tw.x0_tw, 4200,
        "bottom-anchored in the column of its reference"
    );
    assert_eq!(pages[1].lines.len(), 2, "the last two lines on page 2");
}

/// T31w law 1 (the 07725 p5c2 surgery, ratifica differita): a
/// MID-PARAGRAPH noting line tests only against the COMMITTED
/// note floor - its own notes never raise its own fit. The
/// surgery: the "Proton Lumo" line stays at y665 in
/// ctrl/nodia/nolumo (its placement never depends on its own
/// notes) while its note lumo ADMITS the join (the lumofirst
/// variant pins floor_12 in [665.6, 675.5) >= the body bottom
/// 664.3) - LibreOffice places the line against the committed
/// [brave] floor and lumo defers at commit time (it no longer
/// fits under the grown body). The paragraph-lead reservation
/// (all-own) belongs to the FIRST line of the paragraph only.
#[test]
fn a_mid_paragraph_noting_line_places_on_the_committed_floor() {
    // Note A (1 line) rides line 3 and commits. Note N (1 line)
    // rides line 10 (baseline 4200): its join ADMITS (body
    // bottom 4000 <= floor with it 4096) but the line sits above
    // that floor - the line must still PLACE against the
    // committed floor 4396 (the all-own/admitting reading moves
    // it, which is the p5c2 bug).
    let mut body = para(lines(25));
    body.widow_control = false;
    let doc = Document {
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
            start: 1,
            footnotes: vec![
                NoteFlow {
                    paragraphs: vec![1],
                },
                NoteFlow {
                    paragraphs: vec![2],
                },
            ],
            endnotes: Vec::new(),
            refs: vec![
                LineNoteRef {
                    paragraph: 0,
                    line: 3,
                    footnote: 0,
                },
                LineNoteRef {
                    paragraph: 0,
                    line: 10,
                    footnote: 1,
                },
            ],
            separator_tw: 255,
        },
        paragraphs: vec![body, para(lines(1)), para(lines(1))],
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    let pages = run(&doc);
    let p1 = &pages[0];
    let col1: Vec<i32> = p1
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw == 1000)
        .map(|l| l.baseline_tw)
        .collect();
    assert_eq!(
        col1.len(),
        11,
        "the mid-paragraph noting line places (11 lines)"
    );
    assert_eq!(*col1.last().unwrap(), 4200, "line 10 at 4200");
    let noting = p1
        .lines
        .iter()
        .find(|l| l.box_tw.x0_tw == 1000 && l.line == 10)
        .expect("the noting line places in col1");
    assert_eq!(noting.baseline_tw, 4200);
    // Only the committed note renders on page 1; note N defers
    // (it cannot fit under the grown body 4300 > 4096).
    assert_eq!(
        p1.footnotes.len(),
        1,
        "only the committed note renders on page 1"
    );
    assert_eq!(p1.footnotes[0].box_tw.x0_tw, 1000, "note A in col1");
}

/// T31w-bis (the 07725 p6c2 empty column, ratifica differita):
/// the T31v pairing's "committed" check is PAGE-scoped, not
/// column-scoped. The real case: p6 col1 carries the carry
/// notes (joined[0] non-empty), a note deferred in col1 (the
/// law-3 re-check) blocks the first col2 line's own note - the
/// column-scoped reading (joined[1] empty) fired the pairing
/// and the line FLED to the next page, leaving p6c2 EMPTY (210
/// words vs LO's 41 lines). LibreOffice fills the column: once
/// ANY column of the page has a committed note area, the
/// pairing never fires.
#[test]
fn a_page_with_committed_notes_never_pairs_later_columns() {
    // Col1: para A (8 lines, note A commits on line 3) + para B
    // lines 0-2. Note E (4 lines) is referenced TWICE: on para B
    // line 1 (col1, mid-paragraph: the law-1 committed floor
    // places the line while E's join fails - E defers) and again
    // on para B line 3, the col2 OPENER. The column-scoped
    // "committed" reading (joined[1] empty) fires the pairing and
    // the opener flees to the next page - the real 07725 p6c2
    // empty column. The page-scoped law (col1 carries A's
    // committed area) keeps the line in col2.
    let mut para_a = para(lines(8));
    para_a.widow_control = false;
    let mut para_b = para(lines(10));
    para_b.widow_control = false;
    let doc = Document {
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
            start: 2,
            footnotes: vec![
                NoteFlow {
                    paragraphs: vec![2],
                },
                NoteFlow {
                    paragraphs: vec![3],
                },
            ],
            endnotes: Vec::new(),
            refs: vec![
                LineNoteRef {
                    paragraph: 0,
                    line: 3,
                    footnote: 0,
                },
                LineNoteRef {
                    paragraph: 1,
                    line: 1,
                    footnote: 1,
                },
                LineNoteRef {
                    paragraph: 1,
                    line: 3,
                    footnote: 1,
                },
            ],
            separator_tw: 255,
        },
        paragraphs: vec![para_a, para_b, para(lines(1)), para(lines(4))],
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    let pages = run(&doc);
    let p1 = &pages[0];
    let col1: Vec<i32> = p1
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw == 1000)
        .map(|l| l.baseline_tw)
        .collect();
    assert_eq!(col1.len(), 11, "col1 fills to its note floor");
    let col2: Vec<usize> = p1
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw == 4200)
        .map(|l| l.line)
        .collect();
    assert_eq!(
        col2.first(),
        Some(&3),
        "para B line 3 opens col2 (it does not flee the page)"
    );
    assert!(
        !col2.is_empty(),
        "col2 carries the paragraph's continuation"
    );
    // Note A renders in col1; E rides the next page's carry.
    assert_eq!(p1.footnotes.len(), 1, "only note A renders on p1");
    assert_eq!(p1.footnotes[0].box_tw.x0_tw, 1000, "in col1");
}

/// T31v refinement (the 07725 p5c2 measurement): once a column
/// has a committed note (its area exists), a later line whose own
/// note cannot fit PLACES against the committed floor - the note
/// overflows silently to the next page (T31l) and the line stays.
/// The pairing fires only for the column's FIRST note (see
/// a_line_whose_note_cannot_fit_defers_with_it): LibreOffice p5c2
/// keeps "Proton Lumo, 2 and Dia 3 )." on the page while notes 2
/// and 3 land on p6.
#[test]
fn a_committed_note_lets_later_noting_lines_place() {
    // Body of 26 lines, widow off. Note 0 (1 line) rides line 3
    // and joins early (the area opens). Note 1 (3 lines) rides
    // line 10: its stack cannot fit under the body bottom 4000
    // (floor with it 3496) so it defers - but the line places
    // against the committed floor 4396 (baseline 4200). The 15
    // remaining lines fill col2 (13) and open page 2 (2), where
    // the overflowed note rides the carry.
    let mut body = para(lines(26));
    body.widow_control = false;
    let mut note0 = para(lines(1));
    note0.widow_control = false;
    let mut note1 = para(lines(3));
    note1.widow_control = false;
    let doc = Document {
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
            start: 1,
            footnotes: vec![
                NoteFlow {
                    paragraphs: vec![1],
                },
                NoteFlow {
                    paragraphs: vec![2],
                },
            ],
            endnotes: Vec::new(),
            refs: vec![
                LineNoteRef {
                    paragraph: 0,
                    line: 3,
                    footnote: 0,
                },
                LineNoteRef {
                    paragraph: 0,
                    line: 10,
                    footnote: 1,
                },
            ],
            separator_tw: 255,
        },
        paragraphs: vec![body, note0, note1],
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    let pages = run(&doc);
    assert_eq!(pages.len(), 2, "the overflow tail opens page 2");
    let p1 = &pages[0];
    let col1: Vec<i32> = p1
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw == 1000)
        .map(|l| l.baseline_tw)
        .collect();
    assert_eq!(col1.len(), 11, "the noting line places (11 lines)");
    assert_eq!(
        *col1.last().unwrap(),
        4200,
        "line 10 (baseline 4200) stays under the committed floor"
    );
    assert_eq!(
        p1.footnotes.len(),
        1,
        "only the committed note renders on page 1"
    );
    assert_eq!(p1.footnotes[0].box_tw.x0_tw, 1000, "in column 1");
    // The overflowed note rides the next page's first column
    // (three rendered lines, one entry per line).
    assert_eq!(
        pages[1].footnotes.len(),
        3,
        "note 1 lands on page 2 (3 lines)"
    );
    assert!(
        pages[1].footnotes.iter().all(|n| n.box_tw.x0_tw == 1000),
        "as the carry in column 1"
    );
}

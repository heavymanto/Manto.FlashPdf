// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the keepNext chain limits (ADV1 passo 0, first defect
//! of 2608.30231v1-GOLDEN: `index out of bounds: len 46, index
//! usize::MAX` at the chain walk). The panic repro: a keepNext chain
//! that starts at the very top of the column (a paper title block -
//! title, abstract, heading, all keepNext styles) whose next
//! paragraph fails the fit against the NOTE FLOOR. The whole-move
//! retreat walks the chain back; when the last step would set
//! `split = 0` the loop indexes `current[split - 1]` and underflows.
//!
//! The laws pinned here (R-12 D6 refinement, column-scoped like the
//! T22a widow/keep law):
//!
//! - L-CHAINTOP (`sonda599.py`): a chain that already opens a page of
//!   one column is not moved again, not even in part;
//! - a keepNext paragraph is never split (`sonda600.py`);
//! - the chain never crosses into a previous column of the same
//!   page (T22a: keep decisions are per-column).
//!
//! Frame: text area 1000..5000, A=200, D=100, single=300, first
//! baseline 1200, boundary step 300. One-line footnote: the floor
//! sits at 5000 - 300 - 104 - 200 = 4396.

use layout::{
    Document, LineFlow, LineNoteRef, NoteFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The standard frame: text top 1000, bottom 5000, one column from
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

/// The same frame with two columns of 2940 tw (gap 120).
fn two_column_frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        column_count: 2,
        column_width_tw: 2940,
        column_gap_tw: 120,
        column_widths_tw: Vec::new(),
        column_gaps_tw: Vec::new(),
        ..frame()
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

fn keep_next(lines: Vec<LineFlow>) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        keep_with_next: true,
        ..para(lines)
    }
}

/// A document whose note paragraph lives at the tail of the
/// paragraph vector.
fn note_document(
    body: Vec<ParagraphFlow>,
    tail: Vec<ParagraphFlow>,
    refs: Vec<LineNoteRef>,
    sections: Vec<SectionFrame>,
) -> Document {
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
        sections,
        notes: Notes {
            start,
            footnotes: vec![NoteFlow {
                paragraphs: vec![start],
            }],
            endnotes: Vec::new(),
            refs,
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

// --- the panic repro --------------------------------------------------------

#[test]
fn keepnext_chain_never_empties_the_page() {
    // The title block of a scientific paper: P0 title (keepNext),
    // P1 abstract (keepNext, 9 lines at 1500..3900), P2 heading
    // (keepNext, at 4200); the footnote reference sits on the title
    // line, so the note floor is 4396. P3's only line would sit at
    // 4500: 4600 > 4396 does not fit, the whole-move retreat fires
    // and the chain walks back through P2, P1 and P0. The last step
    // would set split = 0 - today the loop underflows `current[-1]`
    // (the ADV1 panic). L-CHAINTOP, erratum of the first reading: the
    // chain opens the page already, so P3 moves alone.
    let doc = note_document(
        vec![
            keep_next(lines(1)), // P0: title, baseline 1200
            keep_next(lines(9)), // P1: abstract, 1500..3900
            keep_next(lines(1)), // P2: heading, 4200
            para(lines(1)),      // P3: first body line, 4500 - over the floor
        ],
        vec![para(lines(1))], // the footnote (one line)
        vec![LineNoteRef {
            paragraph: 0,
            line: 0,
            footnote: 0,
        }],
        vec![frame()],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2, "the body line moves");
    // Page 1 keeps the chain with the footnote area.
    assert_eq!(pages[0].lines.len(), 11, "the chain stays on page 1");
    assert_eq!(pages[0].lines[0].paragraph, 0);
    assert_eq!(pages[0].lines[0].baseline_tw, 1200);
    assert_eq!(
        pages[0].footnotes.len(),
        1,
        "the footnote follows its reference"
    );
    assert_eq!(pages[1].lines.len(), 1);
    assert_eq!(pages[1].lines[0].paragraph, 3);
    assert_eq!(pages[1].lines[0].baseline_tw, 1200);
}

#[test]
fn keepnext_follows_across_the_column_boundary() {
    // The legitimate half of the law (a pin: this must NOT change
    // with the fix). Two columns; the note reference rides the
    // filler's line 5, so COLUMN 0's fit floor is 4396 from there
    // on. Column 0: the widow-off filler places 11 lines (line 10
    // at 4200; line 11 at 4500 goes over the floor) and the
    // geometric break opens column 1.
    //
    // ERRATA (T31j, law L-NOTECOL): the note floor now applies
    // ONLY to column 0 - the column of the reference. Column 1
    // carries no note and keeps its full depth, so A (keepNext
    // heading) re-anchors at the column-1 top (1200) and B
    // (keepLines, 11 lines) fits whole below it (1800..4800): NO
    // retreat fires, the block stays, and the page does not turn.
    // (The pre-T31j reading had the floor on both columns, B's
    // line 10 failing in column 1 too, the whole-move chain
    // pulling A out - the heading following across the boundary
    // to page 2.)
    let doc = note_document(
        vec![
            para_widow_off(lines(12)), // P1: filler, 11 lines fit
            keep_next(lines(1)),       // A: heading
            ParagraphFlow {
                after_autospacing: None,
                before_autospacing: None,
                keep_lines: true,
                ..para(lines(11))
            }, // B: never splits
        ],
        vec![para(lines(1))], // the footnote (one line)
        vec![LineNoteRef {
            paragraph: 0,
            line: 5,
            footnote: 0,
        }],
        vec![two_column_frame()],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1, "the freed column 1 holds the block");
    // Page 1: the filler - eleven lines in column 0 (last at 4200;
    // line 11 goes over column 0's note floor at 4396) re-anchored
    // at the column-1 top (1200) - then A and B whole.
    let first = &pages[0];
    assert_eq!(first.lines.len(), 24);
    assert!(first.lines.iter().all(|l| l.paragraph != 3));
    assert_eq!(first.lines[10].baseline_tw, 4200);
    assert_eq!(
        first.lines[11].baseline_tw, 1200,
        "line 11 re-anchors at the column-1 top"
    );
    assert_eq!(first.lines[12].paragraph, 1, "A follows in column 1");
    assert_eq!(first.lines[12].baseline_tw, 1500);
    assert!(first.lines[13..].iter().all(|l| l.paragraph == 2));
    assert_eq!(first.lines.last().unwrap().baseline_tw, 4800);
    assert_eq!(first.footnotes.len(), 1);
}

/// The widow-off variant of the plain paragraph (clean geometric
/// splits, no retreats - the paginate.rs fixture).
fn para_widow_off(lines: Vec<LineFlow>) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        widow_control: false,
        ..para(lines)
    }
}

#[test]
fn keepnext_chain_pulls_a_tall_trailing_paragraph() {
    // ADV1-C (2608.31041v1 p1: LO keeps the TITLE ALONE in column 1
    // and moves the whole author block with the abstract to column
    // 2). The CHAIN extension check is PROGRESS-bounded: the block
    // must place its already-placed lines plus THE FAILING LINE on a
    // fresh column - not the whole remaining paragraph. A trailing
    // paragraph taller than any column (nothing of it placed, k=0)
    // must not stop the chain: B + C + D's first line fit a fresh
    // column, so the chain extends past B and C up to the page's
    // first paragraph (A) and they move with D's head.
    //
    // Geometry (column = 13 lines, baselines 1200..4800): A@1200,
    // B@1500, C lines 0..10 at 1800..4800; D's first line fails
    // (5100+100 > 5000, k=0), the whole-move fires and the chain
    // walks back through C and B (keepNext) to A (the page's first -
    // the chain stops there). B, C and D's head move to column 2:
    // B@1200, C 0..10 at 1500..4500, D line 0 at 4800; line 1 fails
    // there and D continues on page 2 (the geometric split - the
    // guard stays conservative for a paragraph with placed lines).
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
        sections: vec![two_column_frame()],
        notes: Notes::none(4),
        paragraphs: vec![
            keep_next(lines(1)),       // A: the page's first paragraph
            keep_next(lines(1)),       // B: follows A
            keep_next(lines(11)),      // C: the chain's body
            para_widow_off(lines(40)), // D: taller than any column
        ],
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    let pages = run(&doc);
    // Page 1: A alone in column 1, B + C + D's head in column 2.
    let first = &pages[0];
    let col1: Vec<_> = first
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw < 3000)
        .collect();
    let col2: Vec<_> = first
        .lines
        .iter()
        .filter(|l| l.box_tw.x0_tw >= 3000)
        .collect();
    assert_eq!(col1.len(), 1, "A stays alone in column 1");
    assert_eq!(col1[0].paragraph, 0);
    assert_eq!(col1[0].baseline_tw, 1200);
    assert_eq!(
        col2.len(),
        13,
        "B + C's eleven lines + D's first line fill column 2"
    );
    assert_eq!(col2[0].paragraph, 1, "B follows the retreat");
    assert_eq!(col2[0].baseline_tw, 1200);
    assert_eq!(col2[1].paragraph, 2);
    assert_eq!(col2[1].baseline_tw, 1500);
    assert_eq!(col2[11].paragraph, 2);
    assert_eq!(col2[11].baseline_tw, 4500);
    assert_eq!(col2[12].paragraph, 3, "D's first line follows the block");
    assert_eq!(col2[12].baseline_tw, 4800);
    // D continues on page 2 from line 1: 39 lines over both columns
    // (13 + 13) and page 3 (13).
    assert!(pages.len() >= 2);
    let second = &pages[1];
    let d_lines: Vec<_> = second.lines.iter().filter(|l| l.paragraph == 3).collect();
    assert_eq!(d_lines.len(), 26);
    assert_eq!(d_lines[0].line, 1);
    assert_eq!(d_lines[0].baseline_tw, 1200);
}

/// The paragraph and the line that open every page.
fn openers(paragraphs: Vec<ParagraphFlow>) -> Vec<(usize, usize)> {
    let notes = Notes::none(paragraphs.len());
    let doc = Document {
        notes,
        ..note_document(paragraphs, Vec::new(), Vec::new(), vec![frame()])
    };
    let first = |page: &Page| (page.lines[0].paragraph, page.lines[0].line);
    run(&doc).iter().map(first).collect()
}

#[test]
fn a_chain_longer_than_a_page_moves_once() {
    // 13 lines a page: two free ones, then 30 paragraphs in a chain. The
    // chain opens the second page and flows from there (L5-60).
    let mut paragraphs = vec![para(lines(1)), para(lines(1))];
    paragraphs.extend((0..30).map(|_| keep_next(lines(1))));
    paragraphs.push(para(lines(1)));
    assert_eq!(openers(paragraphs), [(0, 0), (2, 0), (15, 0), (28, 0)]);
}

#[test]
fn a_chained_paragraph_is_never_split() {
    // Paragraphs of 5 lines, no widow control: two fill 10 of the 13 lines
    // and the third would leave 3 of its own on the page.
    let chained = || ParagraphFlow {
        keep_with_next: true,
        ..para_widow_off(lines(5))
    };
    let free = || para(lines(1));
    let chain = vec![chained(), chained(), chained(), free()];
    assert_eq!(openers(chain), [(0, 0), (2, 0)]);
    // The whole chain moves first, whatever its length.
    let behind = vec![free(), chained(), chained(), chained(), free()];
    assert_eq!(openers(behind), [(0, 0), (1, 0), (3, 0)]);
}

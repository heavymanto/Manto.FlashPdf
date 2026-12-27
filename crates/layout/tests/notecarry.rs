// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3, for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the note machinery's column membership (G3, law
//! L-NOTECARRY, the L4-162 lost notes): the note machinery decides
//! which column a placed line belongs to with a half-open test on
//! the line's LEFT EDGE (`x0 >= column_left`), but a paragraph with
//! a negative effective indent places its lines LEFT of the column
//! edge - the real L4-162 shape (`w:ind w:left="-5"` on the
//! reference paragraph, and `hanging=454` over a style `left=449`
//! making the first line -5): every line lands at
//! `column_left - 5`, the membership test drops it from EVERY
//! column, and the footnote reference never enters the page's
//! flows - the superscript NUMBER renders (the engine composes it)
//! while the note line vanishes from every page (bodies 3 and 10
//! of L4-162; the deferral state stays empty the whole walk - the
//! note is invisible to the machinery, not deferred).
//!
//! The law: column membership reads the line's BOX, not its left
//! edge alone - a line belongs to the column its box overlaps
//! (`x0 < column_right && x0 + width >= column_left`). Columns are
//! disjoint and wrap to their own width, so the assignment stays
//! unambiguous; a non-negative indent behaves exactly as before
//! (the membership answer does not change for it).
//!
//! Census (`TMP\g3\notecarry\census_negind.py`): zero
//! negative-indent paragraphs in corpus 78 and campaign 50 (the
//! certified park is untouched by construction); the G3 park
//! carries 38 negative-indent documents, 2 with references on such
//! lines (L4-093, L4-162).
//!
//! RED stage: runtime - both notes vanish from the footnote areas
//! (`page.footnotes` empty) while the body lines place normally.

use layout::{
    Document, LineFlow, LineNoteRef, NoteFlow, Notes, ParagraphFlow, SectionFrame, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The note_columns.rs single-column shape with the L4-162 left
/// edge: text left 1134, one column of 2800 tw.
fn frame(count: u32) -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1134,
        column_width_tw: 2800,
        column_count: count,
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

/// A body line with the L4-162 negative indent: the box starts 5 tw
/// LEFT of the column edge (`w:ind w:left="-5"`).
fn neg_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: -5,
        box_width_tw: 2800,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn neg_lines(count: usize) -> Vec<LineFlow> {
    (0..count).map(|_| neg_line()).collect()
}

/// A note paragraph's line: its own (zero) indent - the note area
/// anchors at the column edge regardless of the body's indent.
fn note_line() -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 0,
        box_width_tw: 2800,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn note_lines(count: usize) -> Vec<LineFlow> {
    (0..count).map(|_| note_line()).collect()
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

fn run(doc: &Document) -> Vec<layout::Page> {
    paginate(doc).expect("a valid document must paginate")
}

/// The L4-162 reproduction, simplified: a single-column section, a
/// 5-line paragraph whose lines all carry the -5 indent, one
/// reference riding line 2 (mid-page, the note area fits easily
/// under the body placed so far). The note is a one-line footnote
/// with its own (zero) indent.
#[test]
fn negative_indent_reference_keeps_its_note_on_the_page() {
    let body_para = para(neg_lines(5));
    let start = 1;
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
        sections: vec![frame(1)],
        notes: Notes {
            start,
            footnotes: vec![NoteFlow {
                paragraphs: vec![start],
            }],
            endnotes: Vec::new(),
            refs: vec![LineNoteRef {
                paragraph: 0,
                line: 2,
                footnote: 0,
            }],
            separator_tw: 255,
        },
        paragraphs: vec![body_para, para(note_lines(1))],
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    let pages = run(&doc);
    assert_eq!(pages.len(), 1, "5 lines fit one page");
    let page = &pages[0];
    // The reference's line places at column_left - 5 (the indent).
    let noting: Vec<i32> = page
        .lines
        .iter()
        .filter(|l| l.line == 2)
        .map(|l| l.box_tw.x0_tw)
        .collect();
    assert_eq!(noting, vec![1129], "the noting line keeps its -5 indent");
    // The law: the note still renders in the page's area.
    assert_eq!(page.footnotes.len(), 1, "the note renders on the page");
    assert_eq!(
        page.footnotes[0].paragraph, start,
        "it is the reference's own note"
    );
    assert_eq!(
        page.footnotes[0].box_tw.x0_tw, 1134,
        "the note anchors at the column edge (its own indent is zero)"
    );
    assert_eq!(
        page.footnotes[0].baseline_tw, 4900,
        "bottom-anchored: baseline at area bottom - descent"
    );
    assert_eq!(
        page.footnote_separators.len(),
        1,
        "one separator above the note stack"
    );
}

/// The multi-column half of the law (the T31j dispatch pinned
/// against the fix): the note_columns.rs `each_note_lands_in_the_
/// column_of_its_reference` shape with every body line at -5 - the
/// column-2 reference places at `4200 - 5 = 4195`, left of its
/// column edge. The dispatch must keep sending it to column 2: the
/// note bottom-anchors in the column its box overlaps, and only
/// that column's floor rises.
#[test]
fn negative_indent_lines_keep_their_column_dispatch() {
    let mut body_para = para(neg_lines(22));
    body_para.widow_control = false;
    let start = 1;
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
        sections: vec![frame(2)],
        notes: Notes {
            start,
            footnotes: vec![
                NoteFlow {
                    paragraphs: vec![start],
                },
                NoteFlow {
                    paragraphs: vec![start + 1],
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
                    line: 16,
                    footnote: 1,
                },
            ],
            separator_tw: 255,
        },
        paragraphs: vec![body_para, para(note_lines(1)), para(note_lines(1))],
        tables: Vec::new(),
        blocks: Vec::new(),
    };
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
        vec![(1134, 4900), (4334, 4900)],
        "each note bottom-anchors in its reference's column"
    );
    assert_eq!(
        page.footnote_separators.len(),
        2,
        "one separator per noting column"
    );
}

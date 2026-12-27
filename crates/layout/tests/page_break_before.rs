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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of `w:pageBreakBefore` in the paginator (G3 batch 1, law
//! L-PBB of `TMP\g3\diag-pagina\verbale.md`): a paragraph carrying the
//! flag - directly or inherited from its style - closes the page
//! BEFORE itself and opens the next one. Hermetic fixtures on the
//! standard frame of `paginate.rs`, no faces, no corpus, no I/O.
//! Fast lane.
//!
//! Measured ground (the verbale, sondes S1/S2/S3): LibreOffice without
//! the three `w:pageBreakBefore` of L4-165 renders 11 pages - exactly
//! our current count that ignores the flag; with them it renders 13
//! (L4-166: 12). L5-199 carries the flag in the TOCHeading STYLE
//! alone ("Contents" moves from p1 to p2 when it is removed) - the
//! style-cascade shape has its own end-to-end test in the `engine`
//! suite; here only the paginator law, fed through the new
//! `ParagraphFlow::page_break_before` field (I-06 amendment).
//!
//! RED stage: compile-time E0560 - the field does not exist yet;
//! once it exists, the two law tests fail at runtime (the flag is
//! not consumed: 1 page instead of 2).

use layout::{Document, LineFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate};
use shaping::{LineMetrics, LineRule};

/// The standard frame: text top 1000, bottom 5000, column from
/// x=1000, 6000 twips wide (same as `paginate.rs`).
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

fn line(metrics: LineMetrics) -> LineFlow {
    LineFlow {
        metrics,
        box_left_tw: 0,
        box_width_tw: 6000,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

fn lines(metrics: LineMetrics, count: usize) -> Vec<LineFlow> {
    (0..count).map(|_| line(metrics)).collect()
}

/// A plain paragraph of section 0 (same as `paginate.rs`, plus the
/// new `page_break_before` flag of the law).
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
        page_break_before: false,
        begins_with_page_break: false,
        lines,
    }
}

fn document(paragraphs: Vec<ParagraphFlow>) -> Document {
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
        tables: Vec::new(),
        blocks: Vec::new(),
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

fn baselines(page: &Page) -> Vec<i32> {
    page.lines.iter().map(|placed| placed.baseline_tw).collect()
}

#[test]
fn page_break_before_opens_a_new_page() {
    // Law L-PBB: the flagged paragraph closes the page before
    // itself. Three one-line paragraphs, the last flagged: A and B
    // share page 1 (baselines 1200, 1500), C opens page 2 and
    // anchors at the plain text-top baseline 1200 (R-12 D4 shape:
    // the page opens like after a natural break).
    let pages = run(&document(vec![
        para(lines(body(), 1)),
        para(lines(body(), 1)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            page_break_before: true,
            begins_with_page_break: false,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(pages.len(), 2, "the flagged paragraph opens page 2");
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
    assert_eq!(baselines(&pages[1]), vec![1200]);
    assert_eq!(pages[1].lines[0].paragraph, 2);
}

#[test]
fn page_break_before_on_a_separator_paragraph_emits_no_phantom_line() {
    // Law L-PBB, the L4-165 shape: the flagged paragraph is an EMPTY
    // separator (a paragraph whose only line is the synthesized
    // pilcrow, R-04 D3) in front of the real heading. The page opens
    // before the separator, which contributes EXACTLY its own one
    // line - no phantom line beyond it: page 2 carries the
    // separator's line and the following paragraph, nothing else.
    let pages = run(&document(vec![
        para(lines(body(), 1)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            page_break_before: true,
            begins_with_page_break: false,
            ..para(lines(body(), 1))
        },
        para(lines(body(), 1)),
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1200]);
    let sequence: Vec<usize> = pages[1]
        .lines
        .iter()
        .map(|placed| placed.paragraph)
        .collect();
    assert_eq!(
        sequence,
        vec![1, 2],
        "page 2 = separator + heading, no phantom"
    );
    assert_eq!(baselines(&pages[1]), vec![1200, 1500]);
}

#[test]
fn page_break_before_on_the_first_paragraph_is_inert() {
    // Regression pin: a flagged paragraph at the very document start
    // has nothing to close - the flag must not open an empty leading
    // page (the mirror of the trailing-page pin of the hard breaks).
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        page_break_before: true,
        begins_with_page_break: false,
        ..para(lines(body(), 2))
    }]));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

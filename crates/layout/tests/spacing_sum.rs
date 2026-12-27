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

//! L1 suite of the sum boundary (G3 batch 1, law L-SPACINGSUM of
//! `TMP\g3\diag-pagina\verbale.md`): with
//! `w:doNotUseHTMLParagraphAutoSpacing` switched on in
//! `word/settings.xml`, the paragraph boundary takes
//! `after_A + before_B` (SUM) instead of `max(after_A, before_B)`
//! (R-04 D1, valid without the flag). Hermetic fixtures on the
//! standard frame of `paginate.rs`, no faces, no corpus, no I/O.
//! Fast lane.
//!
//! Measured ground (the verbale, L4-160): the question/answer couple
//! carries after=284 / before=120 - LibreOffice renders the boundary
//! at 404 tw (sum) with the flag, 284 tw (max) without; the flag
//! alone moves the document from 28 to 30 pages (= LO).
//!
//! RED stage: compile-time E0560 - the `Document::spacing_sum` field
//! does not exist yet (I-06 amendment); once it exists, the sum test
//! fails at runtime (the boundary stays max).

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

/// A plain paragraph of section 0 (same as `paginate.rs`).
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

/// The L4-160 couple: A closes with after=284, B opens with
/// before=120 (the measured question/answer shape of the verbale).
fn couple() -> Vec<ParagraphFlow> {
    vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 284,
            ..para(vec![line(body())])
        },
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 120,
            ..para(vec![line(body())])
        },
    ]
}

fn document(paragraphs: Vec<ParagraphFlow>, spacing_sum: bool) -> Document {
    Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        sections: vec![frame()],
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
        spacing_sum,
        web_view: false,
        vml_lines: Vec::new(),
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

fn baselines(page: &Page) -> Vec<i32> {
    page.lines.iter().map(|placed| placed.baseline_tw).collect()
}

#[test]
fn the_sum_flag_makes_the_boundary_after_plus_before() {
    // Law L-SPACINGSUM: with the flag the boundary spacing term is
    // after + before = 284 + 120 = 404 tw (the verbale's L4-160
    // number), so the full boundary is round(D+A) 300 + extra 0 +
    // 404 = 704 and B lands at 1200 + 704 = 1904.
    let pages = run(&document(couple(), true));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1200, 1904]);
}

#[test]
fn without_the_flag_the_boundary_stays_max() {
    // R-04 D1 pin (the law without the flag, unchanged): the
    // boundary takes max(284, 120) = 284 tw, so B lands at
    // 1200 + 300 + 284 = 1784.
    let pages = run(&document(couple(), false));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1200, 1784]);
}

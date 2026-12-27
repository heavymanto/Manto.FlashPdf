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

//! L1 tests of the header/footer clamp (task T20a, campaign «50
//! uguali», cause C5 - law L5 of the passo-0 verbale): the text area
//! of a page with a header/footer shrinks to the content extents.
//!
//! ```
//! text_top_eff  = max(text_top,  header_extent_bottom)   (lifted on
//! text_bot_eff  = min(text_bot,  footer_extent_top)       the first
//! ```                                                        page of a
//! titlePg section)
//!
//! The extents are `Option`: `None` keeps the raw margin (the hf
//! lives in the margin, R-12 D1 - the no-collision shape of com-03).
//! `title_page` lifts BOTH clamps on the section's first page only
//! (the default hf is suppressed there, law L2). Hermetic fixtures,
//! fast lane.
//!
//! The frame of every test (the paginate.rs idiom): text area from
//! y=1000 to y=5000 twips, column at x=1000, 6000 twips wide; the
//! body line A=200, D=100, single=300 - first baseline 1200, step
//! 300. The fixture extents: header bottom 1600 (first baseline
//! 1800), footer top 4200 (last fitting baseline 3900: the fit test
//! is `baseline + D <= bottom`).

use layout::{Document, LineFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate};
use shaping::{LineMetrics, LineRule};

/// The standard frame, no header/footer extents.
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

/// Single spacing (240 = 1.0 line).
fn single() -> LineRule {
    LineRule::Auto { line: 240 }
}

/// A line of the standard column (box at the column origin).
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

/// A plain paragraph of section 0: no spacing, single rule, widow
/// control on (the R-12 D5 default).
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

fn document(frame: SectionFrame, paragraphs: Vec<ParagraphFlow>) -> Document {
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

/// The frame with a header extent pushing the top to 1600.
fn clamped_top() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        header_extent_bottom_tw: Some(1600),
        ..frame()
    }
}

/// The frame with a footer extent pulling the bottom to 4200.
fn clamped_bottom() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        footer_extent_top_tw: Some(4200),
        ..frame()
    }
}

// --- L5: the clamp --------------------------------------------------------

#[test]
fn header_extent_pushes_the_page_top() {
    // Effective top = max(1000, 1600) = 1600: the first baseline is
    // 1600 + 200 = 1800, not 1200.
    let pages = run(&document(clamped_top(), vec![para(lines(body(), 1))]));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1800]);
}

#[test]
fn no_extent_keeps_the_raw_text_top() {
    // Control: `None` keeps R-12 D1 - the hf lives in the margin and
    // the body starts at the margin top.
    let pages = run(&document(frame(), vec![para(lines(body(), 1))]));
    assert_eq!(baselines(&pages[0]), vec![1200]);
}

#[test]
fn footer_extent_clamps_the_page_bottom() {
    // Effective bottom = min(5000, 4200) = 4200: the fit test
    // `baseline + 100 <= 4200` keeps baselines up to 4100 - ten
    // lines (1200..3900); the last two re-anchor on page 2.
    let pages = run(&document(clamped_bottom(), vec![para(lines(body(), 12))]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]).len(), 10);
    assert_eq!(baselines(&pages[0])[0], 1200);
    assert_eq!(baselines(&pages[0])[9], 3900);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500]);
}

// --- L2: titlePg lifts the clamps on the section's first page --------------

#[test]
fn title_page_lifts_the_header_clamp_on_the_first_page_only() {
    // `title_page`: page 1 uses the raw top 1000 (baseline 1200),
    // page 2 - opened by the hard break - uses the clamp (1800).
    let mut first = line(body());
    first.page_break_after = true;
    let pages = run(&document(
        SectionFrame {
            break_kind: docx_model::SectionBreakKind::NextPage,
            grid_line_pitch_tw: None,
            title_page: true,
            ..clamped_top()
        },
        vec![para(vec![first, line(body())])],
    ));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1200]);
    assert_eq!(baselines(&pages[1]), vec![1800]);
}

#[test]
fn title_page_lifts_the_footer_clamp_on_the_first_page_only() {
    // 24 lines: page 1 (first, lifted) fits to the raw bottom 5000 -
    // 13 lines (1200..4800); page 2 fits to the clamp 4200 - 10
    // lines (1200..3900); the 24th lands alone on page 3.
    let pages = run(&document(
        SectionFrame {
            break_kind: docx_model::SectionBreakKind::NextPage,
            grid_line_pitch_tw: None,
            title_page: true,
            ..clamped_bottom()
        },
        vec![para(lines(body(), 24))],
    ));
    assert_eq!(pages.len(), 3);
    assert_eq!(baselines(&pages[0]).len(), 13);
    assert_eq!(baselines(&pages[0])[12], 4800);
    assert_eq!(baselines(&pages[1]).len(), 10);
    assert_eq!(baselines(&pages[1])[9], 3900);
    assert_eq!(baselines(&pages[2]), vec![1200]);
}

// --- the progress rule under a degenerate clamp ----------------------------

#[test]
fn degenerate_clamp_still_places_the_progress_line() {
    // A header extent below the raw bottom (1600 -> 6000): the
    // effective area is empty, but the paginator never stalls - the
    // line places anyway at 6000 + 200 = 6200 (one page, one line).
    let pages = run(&document(
        SectionFrame {
            break_kind: docx_model::SectionBreakKind::NextPage,
            grid_line_pitch_tw: None,
            header_extent_bottom_tw: Some(6000),
            ..frame()
        },
        vec![para(lines(body(), 1))],
    ));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![6200]);
}

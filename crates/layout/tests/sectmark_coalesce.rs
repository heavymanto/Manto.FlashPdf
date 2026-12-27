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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-SECTMARK-COALESCE, `TMP\g3\sectmark\step0_probes_v2.txt`):
//! a MARK-ONLY paragraph hosting an inline `w:sectPr` whose single
//! line does not fit the last column of a page WITH content never
//! opens a page of its own - the section break absorbs the mark and
//! the next section starts directly on the following page.
//!
//! The LO probes (fixture L1-001 container, A4, calibrated to a full
//! first page):
//! - w-coalesce: LO renders 2 pages with AFTER at the next page's
//!   FIRST line position (no ghost line: the mark and its spacing
//!   vanish); the pre-law engine opened a blank page in between (3
//!   pages) - the L6-233 divergence (its p2 is completely empty and
//!   the whole document shifts by one page).
//! - w-mutz: a host carrying TEXT opens its own page in BOTH engines
//!   (the pin of the non-empty case).
//! - w-fit: a mark that FITS consumes its step mid-page with no
//!   downstream effect (both engines agree).
//! - w-spacing: the host's `w:spacing before/after` does not save the
//!   mark - the coalescing ignores it (LO stays 2 pages).
//! - w-double: two consecutive empty hosts - the first coalesces, the
//!   second places at the top of the page the first section opened.
//! - w-endbody: a trailing host keeps today's page count in BOTH
//!   engines (the page a trailing empty section opens belongs to the
//!   empty-section family, not to the mark) - the law must NOT fire
//!   when no block follows the host.
//!
//! Hermetic geometry: text area 1000..5000, lines A=200 D=100
//! single=300 - thirteen lines fill page 1 exactly (baselines
//! 1200..4800, bottoms 1300..4900); the fourteenth line opens page 2.

use docx_model::SectionBreakKind;
use layout::{Document, LineFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate};
use shaping::{LineMetrics, LineRule};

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

/// A plain single-line paragraph of the given section.
fn para(section: usize) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section,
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
        lines: vec![line()],
    }
}

/// The paragraph that fills page 1 exactly (thirteen lines).
fn filler(section: usize) -> ParagraphFlow {
    let mut p = para(section);
    p.lines = (0..13).map(|_| line()).collect();
    p
}

fn frame(break_kind: SectionBreakKind) -> SectionFrame {
    SectionFrame {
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
        break_kind,
        grid_line_pitch_tw: None,
    }
}

fn document(
    sections: Vec<SectionFrame>,
    paragraphs: Vec<ParagraphFlow>,
    mark_only: Vec<usize>,
) -> Document {
    Document {
        float_push: Vec::new(),
        mark_only,
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum: false,
        web_view: false,
        vml_lines: Vec::new(),
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        sections,
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

fn lines_of(page: &Page) -> Vec<(usize, i32)> {
    page.lines
        .iter()
        .map(|line| (line.paragraph, line.baseline_tw))
        .collect()
}

/// The law: the empty host of an inline sectPr whose mark does not
/// fit never opens a page of its own - AFTER starts the next page at
/// the first line position and the host's line never places.
#[test]
fn an_empty_section_host_never_opens_a_page_of_its_own() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0), para(0), para(1)],
        vec![1],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2, "the mark must not open a page of its own");
    assert_eq!(lines_of(&pages[0]).len(), 13, "page 1 keeps its filler");
    assert_eq!(
        lines_of(&pages[1]),
        vec![(2, 1200)],
        "AFTER opens the next page at the top"
    );
    assert!(
        pages
            .iter()
            .all(|p| p.lines.iter().all(|l| l.paragraph != 1)),
        "the host's mark line never places"
    );
}

/// w-double: two consecutive empty hosts - the first coalesces, the
/// second is itself a section host (the follower opens a THIRD
/// section, mirroring the LO probe) and places at the top of the page
/// the first break opened; the second break then moves AFTER on.
#[test]
fn two_consecutive_empty_hosts_open_one_page() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0), para(0), para(1), para(2)],
        vec![1, 2],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 3, "one page per break, none for the marks");
    assert_eq!(lines_of(&pages[0]).len(), 13);
    assert_eq!(
        lines_of(&pages[1]),
        vec![(2, 1200)],
        "the second host places at the page top"
    );
    assert_eq!(lines_of(&pages[2]), vec![(3, 1200)]);
}

/// w-mutz pin: a host that is NOT mark-only (it carries content)
/// keeps its own page - the law never fires on a content host.
#[test]
fn a_host_with_content_keeps_its_own_page() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0), para(0), para(1)],
        // the host carries content: no mark_only entry
        Vec::new(),
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 3, "the content host opens its own page");
    assert_eq!(
        lines_of(&pages[1]),
        vec![(1, 1200)],
        "the host line on its own page"
    );
    assert_eq!(lines_of(&pages[2]), vec![(2, 1200)]);
}

/// w-fit pin: a mark that FITS consumes its step at the bottom of
/// page 1 - the mid-page behavior is the certified one (the corpus
/// byte identity).
#[test]
fn an_empty_host_that_fits_consumes_its_step() {
    let mut twelve = filler(0);
    twelve.lines.truncate(12);
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![twelve, para(0), para(1)],
        vec![1],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    let placed = lines_of(&pages[0]);
    assert_eq!(placed.len(), 13, "twelve fillers plus the mark");
    assert_eq!(
        placed[12],
        (1, 4800),
        "the mark rides the thirteenth line slot"
    );
    assert_eq!(lines_of(&pages[1]), vec![(2, 1200)]);
}

/// L-FIX-195 (mid-page): a mark-only host of a `continuous` next
/// section takes no height even when it FITS - LibreOffice gives the
/// NormalWeb mark its autospacing as nothing (the L5-195 Introduction
/// at LO's y 682,5 with the host present). The continuous follower
/// takes the thirteenth slot the mark would have consumed.
#[test]
fn a_continuous_host_that_fits_takes_no_height() {
    let mut twelve = filler(0);
    twelve.lines.truncate(12);
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::Continuous),
        ],
        vec![twelve, para(0), para(1)],
        vec![1],
    );
    let pages = run(&doc);
    assert!(
        pages
            .iter()
            .all(|p| p.lines.iter().all(|l| l.paragraph != 1)),
        "the continuous host's mark never places, fitting or not"
    );
    assert_eq!(
        lines_of(&pages[0]).len(),
        13,
        "twelve fillers plus the follower in the thirteenth slot"
    );
    assert_eq!(placed_last(&pages[0]), (2, 4800));
}

fn placed_last(page: &Page) -> (usize, i32) {
    let l = page.lines.last().expect("a line on the page");
    (l.paragraph, l.baseline_tw)
}

/// w-endbody pin: a trailing empty host (no block follows, the final
/// section is empty) keeps today's page count - the page a trailing
/// empty section opens belongs to the empty-section family, not to
/// the mark (both engines measured at 2 pages).
#[test]
fn a_trailing_empty_host_keeps_its_page() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0), para(0)],
        vec![1],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2, "the trailing host keeps its page");
    assert_eq!(lines_of(&pages[1]), vec![(1, 1200)]);
}

/// L-FIX-195: a mark-only host whose following section is `continuous`
/// takes no height - LibreOffice renders the NormalWeb mark with its
/// autospacing as nothing, so the continuous flow starts where the
/// host would have stood (the L5-195 Introduction at LO's y).
#[test]
fn a_continuous_next_section_mark_takes_no_height() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::Continuous),
        ],
        vec![filler(0), para(0), para(1)],
        vec![1],
    );
    let pages = run(&doc);
    assert!(
        pages
            .iter()
            .all(|p| p.lines.iter().all(|l| l.paragraph != 1)),
        "the continuous host's mark never places"
    );
    assert_eq!(
        lines_of(&pages[1]),
        vec![(2, 1200)],
        "the continuous flow starts at the page top the filler closed"
    );
}

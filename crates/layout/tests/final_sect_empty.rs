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

//! G3 (law L-FINALSECT-EMPTY, `TMP\g3\finalsect\probes*.txt`): the
//! FINAL section - the one the body-level `w:sectPr` defines - can
//! hold no block at all (the last body block is then the inline host
//! that ends the previous section), and LibreOffice still gives it a
//! page:
//! - A1/D1/E1/E3 (next-page final): LO opens the final section's
//!   page even when the trailing host's mark fits (LO 2 vs MC 1) and
//!   even behind a content host that opened its own page (LO 3 vs
//!   MC 2).
//! - A2 (the claim): when the trailing mark-only host's line opens
//!   the page itself (the retreat), that page BELONGS to the final
//!   section - the w-endbody parity keeps its count and the mark
//!   keeps its position, only the ownership moves.
//! - E2 (hard break): a hard page break before the trailing host
//!   does not double the final page (LO 2).
//! - E2j/E2k (rule C): a MARK-ONLY host whose line would be the
//!   first of the page a HARD break just opened never claims the
//!   fresh page top - LO absorbs it and the follower lands at the
//!   first position (QQQ at the fresh top, not below a ghost mark
//!   step).
//! - E6 (continuous final): a continuous final section opens a page
//!   only when the flow leaves it no room (LO 2 with the page
//!   exactly full, LO 1 with a line of room); the trailing mark
//!   that stayed on the page counts as the continuation (B1: LO 1).
//! - F2 (empty document): LO renders one blank page; the pre-law
//!   engine emitted a zero-page PDF.
//!
//! Hermetic geometry (mirrors sectmark_coalesce.rs): text area
//! 1000..5000, lines A=200 D=100 single=300 - thirteen lines fill
//! page 1 exactly (baselines 1200..4800, bottoms 1300..4900); the
//! fourteenth line opens page 2.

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

fn br_line() -> LineFlow {
    let mut l = line();
    l.page_break_after = true;
    l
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
fn filler(section: usize, lines: usize) -> ParagraphFlow {
    let mut p = para(section);
    p.lines = (0..lines).map(|_| line()).collect();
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

/// A1 (probe r-endbody-fit): twelve fillers plus the trailing
/// mark-only host - the mark FITS the thirteenth slot, and the final
/// empty section still opens its own page behind it.
#[test]
fn the_final_empty_section_opens_its_page_when_the_trailing_mark_fits() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0, 12), para(0)],
        vec![1],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2, "the final empty section opens its page");
    assert_eq!(
        lines_of(&pages[0]).len(),
        13,
        "twelve fillers plus the mark on page 1"
    );
    assert_eq!(
        lines_of(&pages[0])[12],
        (1, 4800),
        "the mark rides the thirteenth slot"
    );
    assert_eq!(pages[1].section, 1, "the new page is the final section's");
    assert!(
        pages[1].lines.is_empty(),
        "the final section places nothing"
    );
}

/// A2 (the claim): thirteen fillers - the trailing mark's retreat
/// opens the page, and that page belongs to the FINAL section (the
/// w-endbody parity: same count, same mark position, new owner).
#[test]
fn the_trailing_marks_retreat_page_belongs_to_the_final_section() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0, 13), para(0)],
        vec![1],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(lines_of(&pages[0]).len(), 13, "page 1 keeps its filler");
    assert_eq!(
        lines_of(&pages[1]),
        vec![(1, 1200)],
        "the mark keeps its retreat position"
    );
    assert_eq!(
        pages[1].section, 1,
        "the retreat page is owned by the final section"
    );
}

/// D2 (probe f-mutz): a trailing host that carries CONTENT opens its
/// own page (the pre-law behavior) - and the final empty section
/// still opens one behind it.
#[test]
fn a_trailing_content_host_keeps_its_page_and_the_final_section_opens_one() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0, 13), para(0)],
        // the host carries content: no mark_only entry
        Vec::new(),
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 3, "the content host's page plus the final one");
    assert_eq!(
        lines_of(&pages[1]),
        vec![(1, 1200)],
        "the content host keeps its own page"
    );
    assert_eq!(
        pages[1].section, 0,
        "the content host's page stays section 0's"
    );
    assert_eq!(
        pages[2].section, 1,
        "the final empty section opens the last page"
    );
    assert!(pages[2].lines.is_empty());
}

/// E2 (probe f-hardbreak): a hard page break right before the
/// trailing mark-only host - the fresh page the mark opens is the
/// final section's; the hard break must not double it.
#[test]
fn a_hard_break_before_the_trailing_host_does_not_double_the_final_page() {
    let mut brk = para(0);
    brk.lines = vec![br_line()];
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0, 8), brk, para(0)],
        vec![2],
    );
    let pages = run(&doc);
    assert_eq!(
        pages.len(),
        2,
        "the hard break and the section break share one page turn"
    );
    assert_eq!(
        lines_of(&pages[1]),
        vec![(2, 1200)],
        "the trailing mark opens the fresh page"
    );
    assert_eq!(pages[1].section, 1, "the fresh page is the final section's");
}

/// E2j/E2k (rule C): a MARK-ONLY host right after a hard page break,
/// with a follower in the next section - the mark never claims the
/// fresh page top: LO absorbs it and the follower lands at the FIRST
/// position.
#[test]
fn a_mark_host_after_a_hard_break_never_claims_the_fresh_page_top() {
    let mut brk = para(0);
    brk.lines = vec![br_line()];
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0, 8), brk, para(0), para(1)],
        vec![2],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 2, "no ghost page for the absorbed mark");
    assert_eq!(
        lines_of(&pages[1]),
        vec![(3, 1200)],
        "the follower lands at the fresh page's first position"
    );
}

/// E3 (probe f-double-end): the trailing host of the LAST section
/// before the final one - every next-page section owns a page, even
/// when the trailing host's mark placed on the previous section's
/// fresh page.
#[test]
fn every_next_page_section_owns_a_page_even_behind_the_trailing_host() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0, 12), para(0), para(1)],
        vec![1, 2],
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 3, "one page per section");
    assert_eq!(
        lines_of(&pages[0]).len(),
        13,
        "fillers plus the fitting mark"
    );
    assert_eq!(
        lines_of(&pages[1]),
        vec![(2, 1200)],
        "the trailing host's mark keeps the second section's page top"
    );
    assert_eq!(pages[1].section, 1);
    assert_eq!(
        pages[2].section, 2,
        "the final empty section opens the last page"
    );
    assert!(pages[2].lines.is_empty());
}

/// E6 (probe e6-cont-mutz): a CONTINUOUS final section with no room
/// left on the page - the trailing content host filled the page and
/// the final section opens one of its own.
#[test]
fn a_continuous_final_section_opens_its_page_without_room() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::Continuous),
        ],
        vec![filler(0, 12), para(0)],
        // the host carries content and fills the page exactly
        Vec::new(),
    );
    let pages = run(&doc);
    assert_eq!(
        pages.len(),
        2,
        "a continuous section with no room opens a page"
    );
    assert_eq!(lines_of(&pages[0]).len(), 13);
    assert_eq!(pages[1].section, 1);
    assert!(pages[1].lines.is_empty());
}

/// F2 (probe f-emptydoc): a document with no block at all still
/// renders one blank page (the pre-law engine emitted a zero-page
/// PDF; LibreOffice renders one).
#[test]
fn an_empty_document_still_renders_one_page() {
    let doc = document(
        vec![frame(SectionBreakKind::NextPage)],
        Vec::new(),
        Vec::new(),
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1, "the empty document keeps one blank page");
    assert_eq!(pages[0].section, 0);
    assert!(pages[0].lines.is_empty());
}

/// B1 pin (probe f-cont-fit): a continuous final section with the
/// trailing mark ON the page - the mark counts as the section's
/// continuation and no page opens behind it (page exactly full).
#[test]
fn a_continuous_final_section_with_the_trailing_mark_stays_on_the_page() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::Continuous),
        ],
        vec![filler(0, 12), para(0)],
        vec![1],
    );
    let pages = run(&doc);
    assert_eq!(
        pages.len(),
        1,
        "the trailing mark continues the section on the same page"
    );
    assert_eq!(
        lines_of(&pages[0])[12],
        (1, 4800),
        "the mark rides the thirteenth slot"
    );
}

/// E6b pin (probe e6b-cont-mutz27): a continuous final section with
/// a line of room left - nothing opens behind the trailing content
/// host.
#[test]
fn a_continuous_final_section_with_room_stays_on_the_page() {
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::Continuous),
        ],
        vec![filler(0, 11), para(0)],
        Vec::new(),
    );
    let pages = run(&doc);
    assert_eq!(pages.len(), 1, "room on the page: the section continues");
    assert_eq!(lines_of(&pages[0]).len(), 12);
}

/// E2h (probe e2h-emptyp): a plain mark-only paragraph (NOT a host)
/// right after a hard page break still places at the fresh page top
/// - only a HOST's mark is absorbed by the break adjacency.
#[test]
fn a_plain_empty_paragraph_after_a_hard_break_still_places() {
    let mut brk = para(0);
    brk.lines = vec![br_line()];
    let doc = document(
        vec![
            frame(SectionBreakKind::NextPage),
            frame(SectionBreakKind::NextPage),
        ],
        vec![filler(0, 8), brk, para(0), para(0)],
        vec![2, 3],
    );
    let pages = run(&doc);
    assert_eq!(
        pages.len(),
        3,
        "the empty paragraph's page plus the final one"
    );
    assert_eq!(
        lines_of(&pages[1]),
        vec![(2, 1200), (3, 1500)],
        "the plain empty paragraph places, the trailing host's mark below it"
    );
    assert_eq!(
        pages[2].section, 1,
        "the final empty section opens the last page"
    );
    assert!(pages[2].lines.is_empty());
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! N2-4 stage B (laws L-WT1/L-WT2/L-WT5, `TMP\docx-new2\
//! verbale-n2-4.md`, probes `gen_probe_wtype*.py` on the LO golden):
//! a section whose break kind is `continuous` keeps the flow on the
//! SAME page - the new frame's columns restart from the current
//! content bottom (measured: the mid-page two-column section begins
//! at y = the previous section's content bottom, both columns), and
//! the page belongs to the section that OPENED it (the footer law:
//! a mid-page section never changes the carrying page's header or
//! footer). The explicit `nextPage` keeps the pre-N2-4 behavior.

use docx_model::SectionBreakKind;
use layout::{Document, LineFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate};
use shaping::{LineMetrics, LineRule};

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

fn line(width: i32) -> LineFlow {
    LineFlow {
        metrics: body(),
        box_left_tw: 0,
        box_width_tw: width,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }
}

/// A plain paragraph of the given section, single rule, widow
/// control on (the R-12 D5 default).
fn para(section: usize, count: usize, width: i32) -> ParagraphFlow {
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
        lines: (0..count).map(|_| line(width)).collect(),
    }
}

/// The single-column frame of section 0: text 1000..5000 from
/// x=1000, one 6000 tw column.
fn frame_single(break_kind: SectionBreakKind) -> SectionFrame {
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

/// The two-column frame of section 1 (the T22a geometry: columns of
/// 2800 tw, 400 gap, column 2 at x=4200).
fn frame_two(break_kind: SectionBreakKind) -> SectionFrame {
    SectionFrame {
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
        break_kind,
        grid_line_pitch_tw: None,
    }
}

fn document(sections: Vec<SectionFrame>, paragraphs: Vec<ParagraphFlow>) -> Document {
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
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

fn placed(page: &Page) -> Vec<(i32, i32)> {
    page.lines
        .iter()
        .map(|line| (line.box_tw.x0_tw, line.baseline_tw))
        .collect()
}

/// Section 0: five single-column lines (baselines 1200..2400);
/// section 1: ten two-column lines.
fn mixed_document(kind: SectionBreakKind) -> Document {
    document(
        vec![frame_single(SectionBreakKind::NextPage), frame_two(kind)],
        vec![
            para(0, 5, 6000),
            // The narrow box fits both columns.
            para(1, 10, 2800),
        ],
    )
}

#[test]
fn a_continuous_section_keeps_the_flow_on_the_same_page() {
    // L-WT1: no page break at the continuous section change - the
    // sixth line (the first of section 1) places below the fifth,
    // on the same page.
    let pages = run(&mixed_document(SectionBreakKind::Continuous));
    assert_eq!(pages.len(), 1, "the continuous section must not break");
    let placed = placed(&pages[0]);
    assert_eq!(placed.len(), 15);
    assert_eq!(placed[4], (1000, 2400), "the fifth line of section 0");
    // L-WT2: the first line of section 1 anchors at the content
    // bottom of section 0 (2400 + D 100 + A 200 = 2700), not at the
    // page top.
    assert_eq!(placed[5], (1000, 2700), "the continuous restart");
}

#[test]
fn continuous_columns_restart_from_the_current_bottom() {
    // L-WT2: the second column of the continuous section starts at
    // the SAME top as its first column (the content bottom), never
    // at the page top.
    let pages = run(&mixed_document(SectionBreakKind::Continuous));
    let placed = placed(&pages[0]);
    // Eight lines fit column 1 (2700..4800), the ninth opens
    // column 2 at the same content-bottom top.
    assert_eq!(placed[12], (1000, 4800), "the eighth line of column 1");
    assert_eq!(
        placed[13],
        (4200, 2700),
        "column 2 restarts at the content bottom, not the page top"
    );
}

#[test]
fn a_mixed_page_keeps_the_opening_section() {
    // L-WT5: the page belongs to the section that opened it - the
    // header/footer pair stays the opening section's even when a
    // continuous section carries half the page.
    let pages = run(&mixed_document(SectionBreakKind::Continuous));
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].section, 0, "the page belongs to its opener");
}

#[test]
fn an_explicit_next_page_section_still_breaks() {
    // L-WT4 pin: the next-page family (the ECMA default and the
    // golden master's oddPage) keeps the pre-N2-4 behavior.
    let pages = run(&mixed_document(SectionBreakKind::NextPage));
    assert_eq!(pages.len(), 2, "the next-page section breaks");
    assert_eq!(pages[1].section, 1);
    let placed = placed(&pages[1]);
    assert_eq!(placed[0], (1000, 1200), "the new page starts at the top");
}

/// `count` one-line paragraphs in two columns, then one paragraph in a
/// section of the given kind.
fn columns_then(count: usize, kind: SectionBreakKind) -> Vec<Page> {
    let mut paragraphs = vec![para(0, 1, 6000)];
    paragraphs.extend((0..count).map(|_| para(1, 1, 2800)));
    paragraphs.push(para(2, 1, 6000));
    run(&document(
        vec![
            frame_single(SectionBreakKind::NextPage),
            frame_two(SectionBreakKind::Continuous),
            frame_single(kind),
        ],
        paragraphs,
    ))
}

fn in_second_column(page: &Page) -> usize {
    placed(page).iter().filter(|(x, _)| *x == 4200).count()
}

/// L-COLBALANCE (R-24, `sonda485.py`, `sonda486.py`): the columns before a
/// continuous section share their lines, and the section starts below them.
#[test]
fn columns_before_a_continuous_section_are_balanced() {
    for (count, right) in [(2, 1), (3, 1), (8, 4), (9, 4)] {
        let pages = columns_then(count, SectionBreakKind::Continuous);
        assert_eq!(pages.len(), 1);
        assert_eq!(in_second_column(&pages[0]), right, "{count} lines");
        let deepest = (count - right) as i32;
        let below = placed(&pages[0]).last().copied();
        assert_eq!(below, Some((1000, 1000 + 300 * (deepest + 1) + 200)));
    }
}

/// Full pages stay full: only the last one is balanced.
#[test]
fn only_the_page_the_columns_end_on_is_balanced() {
    // 12 lines a column on the first page, 13 on the next.
    let pages = columns_then(24 + 6, SectionBreakKind::Continuous);
    assert_eq!(pages.len(), 2);
    assert_eq!(in_second_column(&pages[0]), 12);
    assert_eq!(in_second_column(&pages[1]), 3);
}

#[test]
fn columns_before_a_new_page_fill_in_order() {
    let pages = columns_then(8, SectionBreakKind::NextPage);
    assert_eq!(in_second_column(&pages[0]), 0);
}

/// One line, the paragraphs of the columns, one line below them.
fn columns_of(columns: Vec<ParagraphFlow>, kind: SectionBreakKind) -> Vec<Page> {
    let mut paragraphs = vec![para(0, 1, 6000)];
    paragraphs.extend(columns);
    paragraphs.push(para(2, 1, 6000));
    run(&document(
        vec![
            frame_single(SectionBreakKind::NextPage),
            frame_two(SectionBreakKind::Continuous),
            frame_single(kind),
        ],
        paragraphs,
    ))
}

/// L-COLTOP (R-24, `sonda486.py`): the space above the first paragraph of
/// the section stands above all its columns.
#[test]
fn the_space_above_the_section_lowers_every_column() {
    let mut first = para(1, 1, 2800);
    first.spacing_before_tw = 240;
    let pages = columns_of(vec![first, para(1, 1, 2800)], SectionBreakKind::Continuous);
    assert_eq!(placed(&pages[0])[1..3], [(1000, 1740), (4200, 1740)]);
}

/// L-COLBALANCE: balanced columns leave a line alone, widow control or not.
#[test]
fn balanced_columns_ignore_widow_control() {
    let pages = columns_of(
        vec![para(1, 2, 2800), para(1, 4, 2800)],
        SectionBreakKind::Continuous,
    );
    assert_eq!(in_second_column(&pages[0]), 3);
}

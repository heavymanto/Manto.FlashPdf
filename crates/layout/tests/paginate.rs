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

//! L1 suite of the paginator (task T11, interface I-06, rules R-04
//! section 4.1 errata, R-12, R-05 for the line box): hermetic
//! fixtures - hand-computed baselines on one synthetic section
//! frame, no faces, no corpus, no I/O. Fast lane.
//!
//! The frame of every test (unless stated): text area from y=1000 to
//! y=5000 twips (capacity 4000), column starting at x=1000, 6000
//! twips wide. The body line: 10 pt ascent (A=200 twips), 5 pt
//! descent (D=100 twips), single 300 twips - so the first baseline
//! of a plain paragraph is 1000+200=1200 and every further single
//! line steps 300. Every expected number below is derived in the
//! comments from R-04 (as amended 11 Nov 2026), R-12 and R-02 via
//! `line_advance_tw`/`boundary_advance_tw`.

use docx_model::{BorderBottom, BorderStyle};
use layout::{
    Box, Document, LayoutError, LineFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate,
};
use shaping::{LineMetrics, LineRule};

/// The standard frame: text top 1000, bottom 5000, column from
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

/// A plain paragraph of section 0: no spacing, single rule, all
/// keep/widow controls off except the widow control (R-12 D5
/// default on).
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

// --- R-04: the vertical rhythm (section 4.1 errata) ----------------------

#[test]
fn first_baseline_is_text_top_plus_ascent() {
    // R-12 D2: the first line of the document starts one ascent
    // below the text top: 1000 + 200 = 1200.
    let pages = run(&document(vec![para(lines(body(), 1))]));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1200]);
}

#[test]
fn document_start_before_pushes_first_baseline_down() {
    // R-04 D5: `before` applies exactly once, at document start
    // (and never at a page top): 1000 + 200 + 240 = 1440.
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        spacing_before_tw: 240,
        ..para(lines(body(), 1))
    }]));
    assert_eq!(baselines(&pages[0]), vec![1440]);
}

#[test]
fn intra_paragraph_steps_follow_per_line_metrics() {
    // R-02 D4 inside the paragraph: each step is
    // round_twips(D_prev + A_next) - here (5+20)pt = 500 and
    // (6+10)pt = 320 twips: 1200, 1700, 2020.
    let pages = run(&document(vec![para(vec![
        line(body()),
        line(LineMetrics {
            ascent_pt: 20.0,
            ambient_ascent_pt: 0.0,
            descent_pt: 6.0,
            single_tw: 400,
            blank_single_tw: 0,
        }),
        line(body()),
    ])]));
    assert_eq!(baselines(&pages[0]), vec![1200, 1700, 2020]);
}

#[test]
fn auto_rule_extra_applies_within_the_paragraph() {
    // R-02 par. 4.4: `auto 276` adds trunc(0.15 x 300) = 45 to the
    // natural 300 of every arriving line: 1200, 1545, 1890.
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        line_rule: LineRule::Auto { line: 276 },
        ..para(lines(body(), 3))
    }]));
    assert_eq!(baselines(&pages[0]), vec![1200, 1545, 1890]);
}

#[test]
fn at_least_rule_slack_applies_within_the_paragraph() {
    // R-02 D7: `atLeast 480` adds max(0, 480 - 300) = 180 to the
    // natural step: the PITCH is 480. Re-pin (G3 law
    // L-ATLEAST-ANCHOR, `TMP\g3\wt-atleast\`): the first baseline
    // now anchors the line BOX at the page top - the ink sits
    // shift = 180 lower (1000 + 200 + 180 = 1380, was 1200) - so
    // 1380, 1860, 2340 (the slack the test pins, the 480 pitch, is
    // unchanged between the two readings).
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        line_rule: LineRule::AtLeast { twips: 480 },
        ..para(lines(body(), 3))
    }]));
    assert_eq!(baselines(&pages[0]), vec![1380, 1860, 2340]);
}

#[test]
fn boundary_step_is_the_full_errata_law() {
    // R-04 section 4.1 errata: the paragraph boundary is
    // round_twips(D_A + A_B) + extra(rule_A on A's last single) +
    // max(after_A, before_B) + border_bottom(A)
    // = 300 + 45 + 200 + 0 = 545, so B starts at 1200 + 545 = 1745.
    let pages = run(&document(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 200,
            line_rule: LineRule::Auto { line: 276 },
            ..para(lines(body(), 1))
        },
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 100,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(baselines(&pages[0]), vec![1200, 1745]);
}

#[test]
fn boundary_extra_uses_the_departing_paragraph_single() {
    // probe5b (Q02->Q03 vs Q03->Q04): the boundary extra belongs to
    // the departing paragraph - trunc(0.15 x 240) = 36 on A's
    // single 240, not 72 on B's 480. 1200 + 300 + 36 = 1536.
    let pages = run(&document(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            line_rule: LineRule::Auto { line: 276 },
            ..para(vec![line(LineMetrics {
                ascent_pt: 10.0,
                ambient_ascent_pt: 0.0,
                descent_pt: 5.0,
                single_tw: 240,
                blank_single_tw: 0,
            })])
        },
        para(vec![line(LineMetrics {
            ascent_pt: 10.0,
            ambient_ascent_pt: 0.0,
            descent_pt: 5.0,
            single_tw: 480,
            blank_single_tw: 0,
        })]),
    ]));
    assert_eq!(baselines(&pages[0]), vec![1200, 1536]);
}

#[test]
fn boundary_spacing_is_max_not_sum() {
    // R-04 D2: the boundary takes max(after, before) = 300, never
    // the sum: 1200 + 300 + 300 = 1800.
    let pages = run(&document(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 300,
            ..para(lines(body(), 1))
        },
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 100,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(baselines(&pages[0]), vec![1200, 1800]);
}

#[test]
fn boundary_adds_the_bottom_border() {
    // R-04 section 4.1 errata: a single/8/4pt bottom border adds
    // (4 + 8/8)pt = 100 twips: 1200 + 300 + 100 = 1600.
    let pages = run(&document(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            border_bottom: Some(BorderBottom {
                style: BorderStyle::Single,
                width_eighths: 8,
                space_pt: 4,
                color: None,
            }),
            ..para(lines(body(), 1))
        },
        para(lines(body(), 1)),
    ]));
    assert_eq!(baselines(&pages[0]), vec![1200, 1600]);
}

#[test]
fn nil_border_contributes_nothing() {
    // R-04 section 4.1 errata / R-01 par. 4.5: `Nil` is the
    // explicit no-border - the boundary stays 300, B at 1500.
    let pages = run(&document(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            border_bottom: Some(BorderBottom {
                style: BorderStyle::Nil,
                width_eighths: 8,
                space_pt: 4,
                color: None,
            }),
            ..para(lines(body(), 1))
        },
        para(lines(body(), 1)),
    ]));
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

// --- R-12: the page fit ---------------------------------------------------

#[test]
fn exact_fit_with_before_stays_on_the_page() {
    // R-12 D2: the fit is `baseline + D <= bottom` and `before`
    // competes. B lands at 1200 + 300 + 3400 = 4900 and stays
    // (4900 + 100 = 5000); C would land at 5200 and opens page 2.
    let pages = run(&document(vec![
        para(lines(body(), 1)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 3400,
            ..para(lines(body(), 1))
        },
        para(lines(body(), 1)),
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1200, 4900]);
    assert_eq!(baselines(&pages[1]), vec![1200]);
    assert_eq!(pages[1].lines[0].paragraph, 2);
}

#[test]
fn fourteen_lines_split_thirteen_and_one() {
    // Pure geometric fit (D5 off: with the default widow control a
    // 13+1 split would retreat to 12+2 - see the widow suite).
    // Baselines 1200 + 300k: the 13th line (4800, +D = 4900) fits,
    // the 14th (5100) does not.
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        widow_control: false,
        ..para(lines(body(), 14))
    }]));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 13);
    assert_eq!(pages[0].lines[12].baseline_tw, 4800);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

#[test]
fn fourteen_lines_with_widow_control_retreat_to_twelve() {
    // D5 (default on): the geometric 13+1 split would leave the
    // last line alone on page 2 - a widow - so the break point
    // retreats until both sides have at least 2 lines: 12+2.
    let pages = run(&document(vec![para(lines(body(), 14))]));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 12);
    assert_eq!(pages[0].lines[11].baseline_tw, 4500);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500]);
}

#[test]
fn before_is_suppressed_at_page_top() {
    // R-12 D4: B (before 500) would land at 5600, moves to page 2
    // and starts at the plain text-top baseline 1200 - the before
    // is suppressed after a natural break.
    let pages = run(&document(vec![
        para(lines(body(), 13)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 500,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

#[test]
fn after_does_not_carry_over_a_page_break() {
    // R-04 D6: A's after (500) is spent at the bottom of page 1
    // and does not follow B onto page 2: B starts at 1200.
    let pages = run(&document(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 500,
            ..para(lines(body(), 13))
        },
        para(lines(body(), 1)),
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

#[test]
fn before_competes_for_the_fit() {
    // R-12 D2: B's candidate baseline is 4200 + 300 + 460 = 4960;
    // with the descent 4960 + 100 = 5060 > 5000, so B moves. If
    // the before did not compete, B would fit at 4500.
    let pages = run(&document(vec![
        para(lines(body(), 11)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 460,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

// --- R-12 D5: widows and orphans ------------------------------------------

#[test]
fn widow_retreats_one_line() {
    // B (5 lines from 3900) would leave its last line alone on
    // page 2 (a 4+1 widow); widow control retreats one line:
    // 3 on page 1, 2 on page 2.
    let pages = run(&document(vec![
        para(lines(body(), 9)),
        para(lines(body(), 5)),
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0])[9..].to_vec(), vec![3900, 4200, 4500]);
    let moved: Vec<usize> = pages[1].lines.iter().map(|placed| placed.line).collect();
    assert_eq!(moved, vec![3, 4]);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500]);
}

#[test]
fn widow_retreat_below_minimum_moves_the_whole_paragraph() {
    // B (3 lines from 4500) splits 2+1: retreating one line would
    // leave a single line on page 1 (below the minimum of 2 per
    // side), so the whole paragraph moves.
    let pages = run(&document(vec![
        para(lines(body(), 11)),
        para(lines(body(), 3)),
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 11);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500, 1800]);
}

#[test]
fn orphan_moves_the_whole_paragraph() {
    // Only B's first line fits (4800): an orphan - the whole
    // paragraph moves to page 2.
    let pages = run(&document(vec![
        para(lines(body(), 12)),
        para(lines(body(), 5)),
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 12);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500, 1800, 2100, 2400]);
}

#[test]
fn widow_control_off_leaves_one_line_behind() {
    // With widowControl off the geometric break stands: B's first
    // line stays at 4800 and the other four move on.
    let pages = run(&document(vec![
        para(lines(body(), 12)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            widow_control: false,
            ..para(lines(body(), 5))
        },
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(
        pages[0]
            .lines
            .last()
            .expect("B line 0 on page 1")
            .baseline_tw,
        4800
    );
    assert_eq!(baselines(&pages[1]), vec![1200, 1500, 1800, 2100]);
}

#[test]
fn two_line_paragraph_moves_whole() {
    // A 2-line paragraph never splits 1+1: both lines move.
    let pages = run(&document(vec![
        para(lines(body(), 12)),
        para(lines(body(), 2)),
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 12);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500]);
}

// --- R-12 D6/D7: keepNext and keepLines -----------------------------------

#[test]
fn keep_lines_moves_the_whole_paragraph() {
    // B splits 2+3 geometrically (4500, 4800 fit, 5100 does not);
    // with keepLines the whole paragraph moves to page 2.
    let pages = run(&document(vec![
        para(lines(body(), 11)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            keep_lines: true,
            ..para(lines(body(), 5))
        },
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 11);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500, 1800, 2100, 2400]);
}

#[test]
fn keep_next_moves_the_paragraph_with_the_next() {
    // R-12 D6: B (before 500) does not fit at 4200 + 300 + 500 =
    // 5000 (+D = 5100); A is keepNext, so A follows B onto page 2.
    // There A starts at the top (1200, 1500) and B's before applies
    // mid-page: 1500 + 300 + 500 = 2300.
    let pages = run(&document(vec![
        para(lines(body(), 9)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            keep_with_next: true,
            ..para(lines(body(), 2))
        },
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 500,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 9);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500, 2300]);
}

#[test]
fn keep_next_chain_moves_together() {
    // R-12 D6: C does not fit at 4800 + 300 = 5100; the keepNext
    // chain A -> B -> C moves as one block: page 2 is
    // 1200, 1500, 1800, 2100, 2400.
    let pages = run(&document(vec![
        para(lines(body(), 9)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            keep_with_next: true,
            ..para(lines(body(), 2))
        },
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            keep_with_next: true,
            ..para(lines(body(), 2))
        },
        para(lines(body(), 1)),
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].lines.len(), 9);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500, 1800, 2100, 2400]);
    let sequence: Vec<(usize, usize)> = pages[1]
        .lines
        .iter()
        .map(|placed| (placed.paragraph, placed.line))
        .collect();
    assert_eq!(sequence, vec![(1, 0), (1, 1), (2, 0), (2, 1), (3, 0)]);
}

// --- R-12 D8/D9: hard and section breaks ----------------------------------

#[test]
fn page_break_after_splits_the_paragraph() {
    // The line flagged `page_break_after` closes the page; the rest
    // of the paragraph restarts at the text top.
    let mut flow = para(lines(body(), 4));
    flow.lines[1].page_break_after = true;
    let pages = run(&document(vec![flow]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
    assert_eq!(baselines(&pages[1]), vec![1200, 1500]);
    let sequence: Vec<(usize, usize)> = pages[1]
        .lines
        .iter()
        .map(|placed| (placed.paragraph, placed.line))
        .collect();
    assert_eq!(sequence, vec![(0, 2), (0, 3)]);
}

#[test]
fn after_a_hard_break_the_next_line_starts_at_text_top() {
    // R-04 D5 + R-12 D8: the before applies once at the document
    // start (line 0 at 1000 + 200 + 500 = 1700); after the hard
    // break the next line restarts at the plain text top 1200 -
    // no step and no second application of the before.
    let mut flow = ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        spacing_before_tw: 500,
        ..para(lines(body(), 2))
    };
    flow.lines[0].page_break_after = true;
    let pages = run(&document(vec![flow]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1700]);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

#[test]
fn before_after_a_break_that_opens_its_own_paragraph_survives() {
    // Law L-BREAKSPACE (R-40), the discriminant L-DIAG-173/201 missed:
    // what survives is the part of the `before` the paragraph above
    // does not already cover with its `after` (none here: 1200 + 500).
    let closing = para(lines(body(), 1));
    let flow = ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        spacing_before_tw: 500,
        page_break_before: true,
        begins_with_page_break: true,
        ..para(lines(body(), 1))
    };
    let pages = run(&document(vec![closing, flow]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1700]);
}

#[test]
fn a_break_in_its_own_paragraph_suppresses_the_before() {
    // L-DIAG-173 control (R-12 D4, f-12 and probe d_brpara_h1 - LO
    // 71,75 = ours): the break sits in an empty paragraph of its own,
    // so the paragraph after it carries its before and the fresh
    // page top drops it: first baseline 1200.
    let mut closing = para(lines(body(), 1));
    closing.lines[0].page_break_after = true;
    let pages = run(&document(vec![
        closing,
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 500,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

#[test]
fn document_ending_on_a_flagged_line_has_no_trailing_page() {
    // A flagged LAST line closes the paragraph and the document:
    // no empty trailing page.
    let mut flow = para(lines(body(), 2));
    flow.lines[1].page_break_after = true;
    let pages = run(&document(vec![flow]));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

#[test]
fn section_change_opens_a_new_page_with_its_own_frame() {
    // R-12 D9 (nextPage default): the second section starts its own
    // page with its own geometry - first baseline 600 + 200 = 800,
    // box from x=2000.
    let second = SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: None,
        text_top_tw: 600,
        text_bottom_tw: 3000,
        text_left_tw: 2000,
        column_width_tw: 5000,
        column_count: 1,
        column_gap_tw: 0,
        column_widths_tw: Vec::new(),
        column_gaps_tw: Vec::new(),
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    };
    let paragraphs = vec![
        para(lines(body(), 1)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            section: 1,
            ..para(lines(body(), 1))
        },
    ];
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
        sections: vec![frame(), second],
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].section, 0);
    assert_eq!(baselines(&pages[0]), vec![1200]);
    assert_eq!(pages[1].section, 1);
    assert_eq!(baselines(&pages[1]), vec![800]);
    assert_eq!(pages[1].lines[0].box_tw.x0_tw, 2000);
}

#[test]
fn section_break_page_top_applies_the_before() {
    // L-SSIM-229-TER: a page opened by a section break applies the
    // first paragraph's before (LibreOffice, measured 1pt per 20tw).
    // Second section starts at 600 + 200 (its ascent) + 200 (before).
    let second = SectionFrame {
        text_top_tw: 600,
        text_left_tw: 2000,
        column_width_tw: 5000,
        ..frame()
    };
    let paragraphs = vec![
        para(lines(body(), 1)),
        ParagraphFlow {
            section: 1,
            spacing_before_tw: 200,
            ..para(lines(body(), 1))
        },
    ];
    let doc = Document {
        sections: vec![frame(), second],
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        ..document(Vec::new())
    };
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1000]);
}

#[test]
fn natural_break_page_top_still_suppresses_the_before() {
    // Control: a natural break (no section boundary) keeps R-12 D4.
    let pages = run(&document(vec![
        para(lines(body(), 13)),
        ParagraphFlow {
            spacing_before_tw: 500,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

#[test]
fn explicit_break_page_top_still_suppresses_the_before() {
    // Control: a w:br type=page ends the page; the before is not applied.
    let mut first = para(lines(body(), 1));
    first.lines[0].page_break_after = true;
    let pages = run(&document(vec![
        first,
        ParagraphFlow {
            spacing_before_tw: 500,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

// --- I-06: rejection of incoherent composition ----------------------------

#[test]
fn section_index_out_of_range_is_rejected() {
    let paragraphs = vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section: 3,
        ..para(lines(body(), 1))
    }];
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
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    assert!(matches!(
        paginate(&doc),
        Err(LayoutError::InvalidDocument(_))
    ));
}

#[test]
fn empty_line_list_is_rejected() {
    let doc = document(vec![para(vec![])]);
    assert!(matches!(
        paginate(&doc),
        Err(LayoutError::InvalidDocument(_))
    ));
}

#[test]
fn non_positive_text_area_is_rejected() {
    for bottom in [1000, 900] {
        let paragraphs = vec![para(lines(body(), 1))];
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
            sections: vec![SectionFrame {
                break_kind: docx_model::SectionBreakKind::NextPage,
                grid_line_pitch_tw: None,
                text_bottom_tw: bottom,
                ..frame()
            }],
            notes: Notes::none(paragraphs.len()),
            paragraphs,
            tables: Vec::new(),
            blocks: Vec::new(),
        };
        assert!(
            matches!(paginate(&doc), Err(LayoutError::InvalidDocument(_))),
            "bottom {bottom} must be rejected"
        );
    }
}

// --- R-05/I-06: the line box and the progress rule -------------------------

#[test]
fn box_places_the_line_in_the_column() {
    // R-05: the line box is placed at the column origin plus the
    // line's own indent box; vertically it spans from one ascent
    // above the baseline to one descent below it.
    let pages = run(&document(vec![para(vec![LineFlow {
        metrics: body(),
        box_left_tw: 720,
        box_width_tw: 5000,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    }])]));
    let placed: &Box = &pages[0].lines[0].box_tw;
    assert_eq!(
        (
            placed.x0_tw,
            placed.y0_tw,
            placed.width_tw,
            placed.height_tw
        ),
        (1720, 1000, 5000, 300)
    );
}

#[test]
fn line_taller_than_the_page_is_placed_anyway() {
    // R-12 progress rule: a line that fits no page of its section
    // is placed anyway (the paginator never stalls) - here a
    // 200+1000 twips line on a 300-twip text area, one per page.
    let tall = LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 50.0,
        single_tw: 1200,
        blank_single_tw: 0,
    };
    let paragraphs = vec![para(vec![line(tall), line(tall)])];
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
        sections: vec![SectionFrame {
            break_kind: docx_model::SectionBreakKind::NextPage,
            grid_line_pitch_tw: None,
            text_bottom_tw: 1300,
            ..frame()
        }],
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1200]);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

#[test]
fn empty_document_produces_no_pages() {
    // I-06 errors section: zero paragraphs is valid and paginates
    // without an error. Re-pin (L-FINALSECT-EMPTY, the F2 probe
    // `TMP\g3\finalsect\probes2.txt`): LibreOffice renders the empty
    // document as ONE blank page - the pre-law zero-page output was
    // an unreadable 308-byte PDF, not parity. The final section owns
    // its page even when the whole document is that section.
    let pages = run(&document(vec![]));
    assert_eq!(pages.len(), 1, "the empty document keeps one blank page");
    assert_eq!(pages[0].section, 0);
    assert!(pages[0].lines.is_empty());
}

// --- I-06: global invariants -----------------------------------------------

#[test]
fn sweep_three_hundred_paragraphs_keeps_invariants() {
    // I-06 invariants on a large synthetic mix: dense page indices,
    // no empty page, the global (paragraph, line) order preserved,
    // every line inside the text area, boxes consistent.
    let metrics = [
        LineMetrics {
            ascent_pt: 10.0,
            ambient_ascent_pt: 0.0,
            descent_pt: 5.0,
            single_tw: 300,
            blank_single_tw: 0,
        },
        LineMetrics {
            ascent_pt: 12.0,
            ambient_ascent_pt: 0.0,
            descent_pt: 6.0,
            single_tw: 360,
            blank_single_tw: 0,
        },
        LineMetrics {
            ascent_pt: 8.0,
            ambient_ascent_pt: 0.0,
            descent_pt: 4.0,
            single_tw: 240,
            blank_single_tw: 0,
        },
    ];
    let mut paragraphs = Vec::new();
    for i in 0..300usize {
        let count = 1 + i % 5;
        let mut flow = para((0..count).map(|_| line(metrics[i % 3])).collect());
        flow.spacing_before_tw = 60 * (i % 4) as i32;
        flow.spacing_after_tw = 40 * (i % 3) as i32;
        if i % 7 == 0 {
            flow.line_rule = LineRule::Auto { line: 276 };
        }
        flow.keep_with_next = i % 17 == 0;
        if i % 11 == 0 {
            flow.border_bottom = Some(BorderBottom {
                style: BorderStyle::Single,
                width_eighths: 8,
                space_pt: 4,
                color: None,
            });
        }
        let shift = 240 * (i % 2) as i32;
        for placed in &mut flow.lines {
            placed.box_left_tw = shift;
            placed.box_width_tw = 6000 - 2 * shift;
        }
        if i % 23 == 0 {
            flow.lines[count - 1].page_break_after = true;
        }
        paragraphs.push(flow);
    }
    let doc = document(paragraphs);
    let pages = run(&doc);

    assert!(pages.len() > 1, "the sweep must actually paginate");
    for (j, page) in pages.iter().enumerate() {
        assert_eq!(page.index, j, "dense page index");
        assert!(!page.lines.is_empty(), "page {j} is empty");
        assert_eq!(page.section, 0);
    }

    let mut expected = Vec::new();
    for i in 0..300usize {
        for j in 0..(1 + i % 5) {
            expected.push((i, j));
        }
    }
    let actual: Vec<(usize, usize)> = pages
        .iter()
        .flat_map(|page| page.lines.iter())
        .map(|placed| (placed.paragraph, placed.line))
        .collect();
    assert_eq!(actual, expected, "the input order must be preserved");

    for page in &pages {
        for placed in &page.lines {
            let m = metrics[placed.paragraph % 3];
            let ascent = (m.ascent_pt * 20.0).round() as i32;
            let descent = (m.descent_pt * 20.0).round() as i32;
            assert!(
                1000 <= placed.baseline_tw - ascent,
                "line ({}, {}) above the text area",
                placed.paragraph,
                placed.line
            );
            assert!(
                placed.baseline_tw + descent <= 5000,
                "line ({}, {}) below the text area",
                placed.paragraph,
                placed.line
            );
            let shift = 240 * (placed.paragraph % 2) as i32;
            assert_eq!(placed.box_tw.x0_tw, 1000 + shift);
            assert_eq!(placed.box_tw.width_tw, 6000 - 2 * shift);
            assert_eq!(placed.box_tw.y0_tw, placed.baseline_tw - ascent);
            assert_eq!(placed.box_tw.height_tw, ascent + descent);
        }
    }
}

#[test]
fn pagination_is_deterministic() {
    // I-06 principle 1: same input, same pages - baseline for
    // baseline.
    let doc = document(vec![
        para(lines(body(), 9)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            keep_with_next: true,
            ..para(lines(body(), 2))
        },
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 500,
            ..para(lines(body(), 1))
        },
    ]);
    assert_eq!(run(&doc), run(&doc));
}

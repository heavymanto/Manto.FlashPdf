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

//! L1 suite of the contextualSpacing boundary law (task T16a, R-04
//! amendment, evidence `TMP\t16\passo0\contextual2-report.txt` on the
//! golden master; ERRATA L-CTX-BEFORE, G3 batch 16, `TMP\g3\
//! consentement\verbale.md` sections 3-5): at the boundary A -> B of
//! two paragraphs of the SAME style, `after_A` is suppressed when A
//! carries the flag (own-flag) and `before_B` only when BOTH A and B
//! carry it (AND semantics, measured with the mutA-mutD surgery on
//! the real L5-178 form); different styles never suppress. The
//! original T16a probes only sampled the before term with the flag
//! on BOTH paragraphs (case F) - the mixed-flag side was never
//! measured. Hermetic fixtures on the standard T11 frame; fast lane.
//!
//! The frame and body of every test: text area y=1000..5000, body
//! A=200/D=100/single=300 twips, so the single-rule boundary is
//! round_twips(100 + 200) = 300 and the first baseline is 1200.

use layout::{Document, LineFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate};
use shaping::{LineMetrics, LineRule};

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

fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 300,
        blank_single_tw: 0,
    }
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

/// A plain one-line paragraph with a style key and the contextual
/// flag under test (single rule, no spacing unless overridden).
fn para(style_key: Option<u32>, contextual: bool) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        style_key,
        contextual_spacing: contextual,
        num_id: None,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: LineRule::Auto { line: 240 },
        keep_with_next: false,
        keep_lines: false,
        widow_control: true,
        border_bottom: None,
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        lines: vec![line()],
        page_break_before: false,
        begins_with_page_break: false,
    }
}

fn run(paragraphs: Vec<ParagraphFlow>) -> Vec<Page> {
    run_with(paragraphs, false)
}

/// The same under `doNotUseHTMLParagraphAutoSpacing` when `spacing_sum`.
fn run_with(paragraphs: Vec<ParagraphFlow>, spacing_sum: bool) -> Vec<Page> {
    let doc = Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum,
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
    paginate(&doc).expect("a valid document must paginate")
}

fn baselines(page: &Page) -> Vec<i32> {
    page.lines.iter().map(|line| line.baseline_tw).collect()
}

#[test]
fn same_style_flag_on_first_suppresses_its_after() {
    // Golden probe D/G': A carries the flag, same style as B - A's
    // after of 40 twips dies. 1200 + 300 = 1500 (not 1540).
    let pages = run(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 40,
            ..para(Some(0), true)
        },
        para(Some(0), false),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

#[test]
fn same_style_flag_on_second_suppresses_its_before() {
    // Golden probe F (RE-PINNED with the L-CTX-BEFORE errata): the
    // probe carried the flag on BOTH paragraphs - under the AND
    // semantics the before of B still dies with both flags on.
    // 1200 + 300 = 1500.
    let pages = run(vec![
        para(Some(0), true),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 100,
            ..para(Some(0), true)
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

#[test]
fn mixed_flags_keep_the_before_term() {
    // L-CTX-BEFORE (the law, L5-178 real shape): A does NOT carry
    // the effective flag (the explicit w:val="0" of [89] under the
    // ListParagraph style on), B does - LibreOffice APPLIES the
    // before of B (the 23.25 pt of the empty [90], boundary
    // 55.45 vs our 32.20). The old own-flag law suppressed it.
    // 1200 + 300 + 100 = 1600. L-CTXOWN: that document switches on
    // `doNotUseHTMLParagraphAutoSpacing`; without it the before dies.
    let pair = || {
        vec![
            para(Some(0), false),
            ParagraphFlow {
                after_autospacing: None,
                before_autospacing: None,
                spacing_before_tw: 100,
                ..para(Some(0), true)
            },
        ]
    };
    assert_eq!(baselines(&run_with(pair(), true)[0]), vec![1200, 1600]);
    assert_eq!(baselines(&run(pair())[0]), vec![1200, 1500]);
}

#[test]
fn mixed_flags_the_other_way_keep_the_before_term() {
    // L-CTX-BEFORE (mutation mutC): A carries the flag, B does not
    // (the explicit 0 moved onto [90]) - the before of B stays
    // alive as well (LO 63.45 = 32.20 + 23.25 before + 8.00 after).
    // Pins the side the own-flag law already got right: the GREEN
    // must not break it. 1200 + 300 + 100 = 1600.
    let pages = run(vec![
        para(Some(0), true),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 100,
            ..para(Some(0), false)
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1600]);
}

#[test]
fn flag_on_second_leaves_the_after_of_first_alone() {
    // Golden probe C: the flag on B does not touch A's after - the
    // boundary keeps max(40, 0) = 40. 1200 + 300 + 40 = 1540.
    let pages = run(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 40,
            ..para(Some(0), false)
        },
        para(Some(0), true),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1540]);
}

#[test]
fn different_styles_never_suppress() {
    // Golden probes E'/H'/J': same flag placement as the first test
    // but B resolves through another style - no suppression.
    // 1200 + 300 + 40 = 1540.
    let pages = run(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 40,
            ..para(Some(0), true)
        },
        para(Some(1), false),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1540]);
}

#[test]
fn both_flags_zero_the_whole_spacing_term() {
    // Golden probe B/F together: after 40 on A, before 100 on B,
    // both suppressed - max(0, 0) = 0. 1200 + 300 = 1500.
    let pages = run(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 40,
            ..para(Some(7), true)
        },
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 100,
            ..para(Some(7), true)
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

#[test]
fn two_default_style_paragraphs_share_the_key_none() {
    // Model decision (declared in the errata): a paragraph without
    // pStyle resolves through the default style, so two keyless
    // paragraphs are same-style for the law. 1200 + 300 = 1500.
    let pages = run(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 40,
            ..para(None, true)
        },
        para(None, false),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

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

//! L1 suite of the exact line box (task T12a, rules R-02 section 4.7
//! errata and R-04 section 4.1 second errata, interface I-06
//! unchanged): hermetic fixtures - hand-computed baselines on one
//! synthetic section frame, no faces, no corpus, no I/O. Fast lane.
//!
//! The law under test: a line of a paragraph with
//! `lineRule = exact { twips: N }` has a vertical box N tall with
//! the baseline at 80% - `a = round(0.8*N)`, `d = round(0.2*N)` in
//! twips - and those box parts REPLACE the font parts in every
//! vertical use: the page-top anchor, the boundary natural term, the
//! fit test and the rendering box. The intra-paragraph step stays N
//! (R-02 D8) and the exact rule contributes no boundary extra.
//!
//! The frame of every test: text area from y=1000 to y=5000 twips,
//! column starting at x=1000, 6000 twips wide. The body line:
//! A=200, D=100, single=300 twips (font parts; the box replaces
//! them under exact). Every expected number is derived in the
//! comments from the amended R-02/R-04.

use layout::{Document, LineFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate};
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

/// A plain paragraph of section 0 with an explicit line rule: no
/// spacing, all keep/widow controls off except the widow control
/// (R-12 D5 default on).
fn para_rule(lines: Vec<LineFlow>, rule: LineRule) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: rule,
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

fn para(lines: Vec<LineFlow>) -> ParagraphFlow {
    para_rule(lines, single())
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

/// `exact { twips: 280 }`: box parts a=224, d=56 (a+d=280).
fn exact_280() -> LineRule {
    LineRule::Exact { twips: 280 }
}

/// `exact { twips: 700 }`: box parts a=560, d=140 (a+d=700).
fn exact_700() -> LineRule {
    LineRule::Exact { twips: 700 }
}

/// `exact { twips: 200 }`: box parts a=160, d=40 (a+d=200; N is
/// below the font single 300 - no clamp, the line cuts).
fn exact_200() -> LineRule {
    LineRule::Exact { twips: 200 }
}

// --- R-02 section 4.7 errata: the box replaces the font parts ------

#[test]
fn exact_page_top_anchor_uses_box_ascent() {
    // First baseline of an exact paragraph: text_top + a_eff =
    // 1000 + 224 = 1224 (the font ascent would give 1200).
    let pages = run(&document(vec![para_rule(lines(body(), 1), exact_280())]));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1224]);
}

#[test]
fn exact_intra_paragraph_step_stays_n() {
    // R-02 D8 unchanged: every intra step is N = 280 (not the box
    // sum, not the font single): 1224, 1504, 1784.
    let pages = run(&document(vec![para_rule(lines(body(), 3), exact_280())]));
    assert_eq!(baselines(&pages[0]), vec![1224, 1504, 1784]);
}

#[test]
fn exact_box_below_single_has_no_clamp() {
    // N = 200 < single 300: the box is still 80/20 - a=160, d=40 -
    // with no clamp towards the font parts: 1160, 1360 (the font
    // law would give 1200, 1400).
    let pages = run(&document(vec![para_rule(lines(body(), 2), exact_200())]));
    assert_eq!(baselines(&pages[0]), vec![1160, 1360]);
}

#[test]
fn exact_render_box_is_n_tall() {
    // The rendering box of an exact line: top one box ascent above
    // the baseline, height a + d = N: y0 = 1224 - 224 = 1000,
    // height 280 (the font law would give y0 = 1024, height 300).
    let pages = run(&document(vec![para_rule(lines(body(), 1), exact_280())]));
    let placed = &pages[0].lines[0];
    assert_eq!(placed.box_tw.y0_tw, 1000);
    assert_eq!(placed.box_tw.height_tw, 280);
    assert_eq!(placed.box_tw.x0_tw, 1000);
    assert_eq!(placed.box_tw.width_tw, 6000);
}

#[test]
fn document_start_before_composes_with_box_ascent() {
    // R-04 D5 composed with the box: text_top + before + a_eff =
    // 1000 + 240 + 224 = 1464 (composed model, declared gap of the
    // errata: the probe anchors carry no `before`).
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        spacing_before_tw: 240,
        ..para_rule(lines(body(), 1), exact_280())
    }]));
    assert_eq!(baselines(&pages[0]), vec![1464]);
}

#[test]
fn page_top_after_hard_break_uses_box_ascent() {
    // The page top after a hard break anchors on the box ascent of
    // the arriving exact line: 1000 + 560 = 1560.
    let mut breaking = line(body());
    breaking.page_break_after = true;
    let doc = document(vec![
        para(vec![breaking]),
        para_rule(lines(body(), 1), exact_700()),
    ]);
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1560]);
}

// --- R-04 section 4.1 second errata: the boundary ------------------

#[test]
fn boundary_exact_to_auto_uses_box_descent() {
    // exact(280) -> auto: step = d_eff(56) + A_font(200) + 0 extra
    // + max(0,0) = 256: 1224, 1480 (the font law would give
    // round(100+200) = 300 -> 1524).
    let doc = document(vec![
        para_rule(lines(body(), 1), exact_280()),
        para(lines(body(), 1)),
    ]);
    assert_eq!(baselines(&run(&doc)[0]), vec![1224, 1480]);
}

#[test]
fn boundary_auto_to_exact_uses_box_ascent() {
    // auto(276) -> exact(280): step = D_font(100) + extra of the
    // departing auto rule trunc(36/240 * 300) = 45 + a_eff(224) =
    // 369: 1200, 1569 (the font law would give 345 -> 1545).
    let doc = document(vec![
        para_rule(lines(body(), 1), LineRule::Auto { line: 276 }),
        para_rule(lines(body(), 1), exact_280()),
    ]);
    assert_eq!(baselines(&run(&doc)[0]), vec![1200, 1569]);
}

#[test]
fn boundary_exact_to_exact_uses_both_boxes() {
    // exact(280) -> exact(700): step = d_eff(56) + a_eff(560) = 616
    // (the font law would give round(100+200) = 300).
    let doc = document(vec![
        para_rule(lines(body(), 1), exact_280()),
        para_rule(lines(body(), 1), exact_700()),
    ]);
    assert_eq!(baselines(&run(&doc)[0]), vec![1224, 1840]);
}

#[test]
fn boundary_exact_spacing_max_is_unchanged() {
    // exact(280) after=300 -> auto before=100: step = d_eff(56) +
    // A_font(200) + 0 + max(300,100) = 556: 1224, 1780 (max, not
    // the sum; the font law would give 300 + 300 = 600 -> 1824).
    let doc = document(vec![
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_after_tw: 300,
            ..para_rule(lines(body(), 1), exact_280())
        },
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            spacing_before_tw: 100,
            ..para(lines(body(), 1))
        },
    ]);
    assert_eq!(baselines(&run(&doc)[0]), vec![1224, 1780]);
}

#[test]
fn fit_test_uses_box_descent() {
    // Frame bottom 2380: the first line of the exact(700)
    // paragraph anchors at 1000 + 560 = 1560 (fits: 1560 + 140 =
    // 1700); the second sits at 1560 + 700 = 2260, where the box
    // descent 140 does not fit (2260 + 140 = 2400 > 2380) while
    // the font descent would (2360 <= 2380). Widow control off:
    // the geometric break moves the line - page 2 anchors it at
    // 1000 + 560 = 1560 again.
    let paragraphs = vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        widow_control: false,
        ..para_rule(lines(body(), 2), exact_700())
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
        sections: vec![SectionFrame {
            break_kind: docx_model::SectionBreakKind::NextPage,
            grid_line_pitch_tw: None,
            text_bottom_tw: 2380,
            ..frame()
        }],
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1560]);
    assert_eq!(baselines(&pages[1]), vec![1560]);
}

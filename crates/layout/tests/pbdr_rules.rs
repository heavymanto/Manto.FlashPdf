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

//! L1 tests of the pBdr bottom-rule emission of the paginator
//! (task T12c, I-06 amendment ratified 12 Nov 2026): every
//! paragraph with a non-Nil bottom border produces one `PageRule`
//! under its last line, on the page where the paragraph ends.
//!
//! The ratified drawing law (black-box probe `TMP\t12c\passo0\
//! rule-law.txt`, 20 rules on the refs), in page coordinates
//! measured from the page top like `baseline_tw`: **top edge =
//! baseline of the last line + D_eff + space_pt** (the ratified
//! law reads "baseline - D_eff - space" in PDF y-up coordinates;
//! the RED fixtures first pinned the minus in this y-down system
//! and were corrected before GREEN - the rule must sit *below*
//! the baseline, probe Delta = D_eff + space + w/2), thickness
//! **w = sz/8 pt downward**; D_eff is the effective descent of
//! that line (hhea for `auto`, the exact box for `exact`, law
//! T12a); the extents are the paragraph box (the column of the
//! last line). The rule is pure output: it never concurs to the
//! fit.
//!
//! The frame of every test: text area from y=1000 to y=5000 twips,
//! column at x=1000, 6000 twips wide. The body line: A=200, D=100,
//! single=300 twips.

use docx_model::{BorderBottom, BorderStyle, Color};
use layout::{Document, LineFlow, Notes, Page, PageRule, ParagraphFlow, SectionFrame, paginate};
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

fn para(lines: Vec<LineFlow>) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: LineRule::Auto { line: 240 },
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

/// The corpus Title border: single, sz=8 (1 pt), space=4 pt, blue.
fn title_border(color: Option<Color>) -> BorderBottom {
    BorderBottom {
        style: BorderStyle::Single,
        width_eighths: 8,
        space_pt: 4,
        color,
    }
}

fn accent() -> Option<Color> {
    Some(Color {
        r: 0x4F,
        g: 0x81,
        b: 0xBD,
    })
}

#[test]
fn rule_follows_the_ratified_law() {
    // One bordered line at baseline 1200: top edge =
    // 1200 + D(100) + space(4pt = 80) = 1380, thickness =
    // sz/8 = 1pt = 20 twips, extents = the column (1000..7000).
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        border_bottom: Some(title_border(accent())),
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        ..para(lines(body(), 1))
    }]));
    assert_eq!(pages.len(), 1);
    assert_eq!(
        pages[0].rules,
        vec![PageRule {
            x0_tw: 1000,
            x1_tw: 7000,
            top_tw: 1380,
            thickness_tw: 20,
            color: accent(),
        }]
    );
}

#[test]
fn rule_sits_under_the_last_line_only() {
    // A two-line bordered paragraph: baselines 1200 and 1500, one
    // rule - anchored at the second baseline:
    // 1500 + 100 + 80 = 1680.
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        border_bottom: Some(title_border(accent())),
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        ..para(lines(body(), 2))
    }]));
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].rules.len(), 1);
    assert_eq!(pages[0].rules[0].top_tw, 1680);
}

#[test]
fn nil_border_emits_no_rule() {
    // R-01 par. 4.5: `Nil` is the explicit no-border - no rule.
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        border_bottom: Some(BorderBottom {
            style: BorderStyle::Nil,
            width_eighths: 8,
            space_pt: 4,
            color: accent(),
        }),
        ..para(lines(body(), 1))
    }]));
    assert_eq!(pages.len(), 1);
    assert!(pages[0].rules.is_empty());
}

#[test]
fn rule_lands_on_the_page_where_the_paragraph_ends() {
    // Paragraph A fills page 1 (13 lines, baselines 1200..4800);
    // the bordered paragraph B does not fit (candidate baseline
    // 5100 + D > 5000) and moves whole to page 2 - the rule
    // follows the last line, so it lands on page 2 only.
    let pages = run(&document(vec![
        para(lines(body(), 13)),
        ParagraphFlow {
            after_autospacing: None,
            before_autospacing: None,
            border_bottom: Some(title_border(accent())),
            border_top: None,
            sides: Default::default(),
            out_of_flow: false,
            frame_at: None,
            mark_revision: false,
            ..para(lines(body(), 1))
        },
    ]));
    assert_eq!(pages.len(), 2);
    assert!(pages[0].rules.is_empty());
    assert_eq!(pages[1].rules.len(), 1);
    // Page 2 restarts at the text top: baseline 1200, rule at 1380.
    assert_eq!(pages[1].rules[0].top_tw, 1380);
}

#[test]
fn exact_rule_uses_the_box_descent() {
    // Law T12a: under `exact { 400 }` the line box is 400 twips
    // with the baseline at 80% - A_eff = 320, D_eff = 80. First
    // baseline 1000 + 320 = 1320; rule top = 1320 + 80 + 80 = 1480.
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        line_rule: LineRule::Exact { twips: 400 },
        border_bottom: Some(title_border(accent())),
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        ..para(lines(body(), 1))
    }]));
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].rules.len(), 1);
    assert_eq!(pages[0].rules[0].top_tw, 1480);
}

#[test]
fn rule_without_color_carries_none() {
    // A borderless color means the Word default (black): the rule
    // carries `None`, the drawing side decides the fallback.
    let pages = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        border_bottom: Some(title_border(None)),
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        ..para(lines(body(), 1))
    }]));
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].rules.len(), 1);
    assert_eq!(pages[0].rules[0].color, None);
}

#[test]
fn rules_are_pure_output_for_a_single_paragraph() {
    // The rule never concurs to the fit: a lone bordered paragraph
    // paginates exactly like the same paragraph without a border.
    let plain = run(&document(vec![para(lines(body(), 3))]));
    let bordered = run(&document(vec![ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        border_bottom: Some(title_border(accent())),
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        ..para(lines(body(), 3))
    }]));
    assert_eq!(plain.len(), bordered.len());
    assert_eq!(
        plain[0]
            .lines
            .iter()
            .map(|l| l.baseline_tw)
            .collect::<Vec<_>>(),
        bordered[0]
            .lines
            .iter()
            .map(|l| l.baseline_tw)
            .collect::<Vec<_>>()
    );
    assert_eq!(bordered[0].rules.len(), 1);
}

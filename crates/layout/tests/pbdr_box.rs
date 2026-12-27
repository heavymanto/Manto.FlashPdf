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

//! R-26 (L-PBDRBOX): neighbours with the same borders on the same
//! extents share one box - no rule and no room between them - and the
//! top rule is drawn, at the top of a page too.

use docx_model::{BorderBottom, BorderStyle, Color};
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

fn border(space_pt: u8, color: Option<Color>) -> Option<BorderBottom> {
    Some(BorderBottom {
        style: BorderStyle::Single,
        width_eighths: 4,
        space_pt,
        color,
    })
}

fn boxed(left: i32) -> ParagraphFlow {
    let mut line = line(body());
    line.box_left_tw = left;
    line.box_width_tw = 6000 - left;
    ParagraphFlow {
        border_top: border(1, None),
        border_bottom: border(1, None),
        ..para(vec![line])
    }
}

fn document(paragraphs: Vec<ParagraphFlow>) -> Document {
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
        spacing_sum: false,
        web_view: false,
        vml_lines: Vec::new(),
    }
}

fn baselines(page: &Page) -> Vec<i32> {
    page.lines.iter().map(|placed| placed.baseline_tw).collect()
}

fn pages_of(paragraphs: Vec<ParagraphFlow>) -> Vec<Page> {
    paginate(&document(paragraphs)).expect("the fixture paginates")
}

/// The top edge and the left end of every rule.
fn rules(page: &Page) -> Vec<(i32, i32)> {
    page.rules.iter().map(|r| (r.top_tw, r.x0_tw)).collect()
}

#[test]
fn a_box_is_drawn_above_and_below() {
    // Room above the first line of the page: space 20 + width 10.
    let pages = pages_of(vec![boxed(0)]);
    assert_eq!(baselines(&pages[0]), [1230]);
    assert_eq!(rules(&pages[0]), [(1000, 1000), (1350, 1000)]);
}

#[test]
fn equal_neighbours_share_the_box() {
    let mut third = boxed(0);
    third.border_bottom = border(5, None);
    let pages = pages_of(vec![boxed(0), boxed(0), third]);
    assert_eq!(baselines(&pages[0]), [1230, 1530, 1830]);
    assert_eq!(rules(&pages[0]), [(1000, 1000), (2030, 1000)]);
}

#[test]
fn another_indent_or_colour_opens_another_box() {
    let pages = pages_of(vec![boxed(0), boxed(720)]);
    assert_eq!(baselines(&pages[0]), [1230, 1590]);
    assert_eq!(
        rules(&pages[0]),
        [(1000, 1000), (1350, 1000), (1360, 1720), (1710, 1720)]
    );
    let mut red = boxed(0);
    red.border_top = border(1, Some(Color { r: 255, g: 0, b: 0 }));
    let pages = pages_of(vec![boxed(0), red]);
    assert_eq!(baselines(&pages[0]), [1230, 1590]);
}

#[test]
fn a_box_closes_and_reopens_at_the_page() {
    let pages = pages_of(vec![boxed(0); 14]);
    assert_eq!(pages[0].lines.len(), 13);
    assert_eq!(rules(&pages[0]), [(1000, 1000), (4950, 1000)]);
    assert_eq!(baselines(&pages[1]), [1230]);
    assert_eq!(rules(&pages[1]), [(1000, 1000), (1350, 1000)]);
}

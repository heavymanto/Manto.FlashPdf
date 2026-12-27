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
//! DIAG-204 (law L-DIAG-204): a leading hard page break in the FIRST
//! paragraph of the body. LibreOffice closes the page the break opens
//! (probe `TMP\diag-204\out\first.docx`: page 1 blank, text on page 2),
//! the mirror of the paragraph-level break that `page_break_before`
//! already models after the first paragraph. Hermetic fixtures on the
//! standard frame of `leading_break_before.rs`. Fast lane.
//!
//! RED stage: the first paragraph carries `begins_with_page_break`, and
//! the paginator closes the page only when a previous line exists
//! (`last.is_some()`), so the break is lost and the text stays on
//! page 1.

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

fn para(lines: Vec<LineFlow>, page_break_before: bool, begins: bool) -> ParagraphFlow {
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
        widow_control: false,
        border_bottom: None,
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        page_break_before,
        begins_with_page_break: begins,
        lines,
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

fn baselines(page: &Page) -> Vec<i32> {
    page.lines.iter().map(|l| l.baseline_tw).collect()
}

#[test]
fn leading_break_in_the_first_paragraph_opens_page_two() {
    let pages = paginate(&document(vec![para(vec![line()], true, true)])).expect("paginate");
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

#[test]
fn leading_break_in_the_second_paragraph_is_the_control() {
    let pages = paginate(&document(vec![
        para(vec![line()], false, false),
        para(vec![line()], true, true),
    ]))
    .expect("paginate");
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

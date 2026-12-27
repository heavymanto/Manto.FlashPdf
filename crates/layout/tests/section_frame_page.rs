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

//! Section frame of a page (L4-160 p23): a page closed by the break of
//! section 0 (margin 1440) keeps section 0's frame for EVERY line on
//! it, including the lines of the following section 1 (margin 1134)
//! that continue on the same page. Measured on the golden master: every
//! line of L4-160 p23 sits at x=72.1 (1440). Hermetic fixtures, fast
//! lane.

use layout::{Document, LineFlow, Notes, ParagraphFlow, SectionFrame, paginate};
use shaping::{LineMetrics, LineRule};

fn frame(text_left_tw: i32, break_kind: docx_model::SectionBreakKind) -> SectionFrame {
    SectionFrame {
        break_kind,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw,
        column_width_tw: 6000,
        column_count: 1,
        column_gap_tw: 0,
        column_widths_tw: Vec::new(),
        column_gaps_tw: Vec::new(),
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
        grid_line_pitch_tw: None,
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

fn para(section: usize) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section,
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
        page_break_before: false,
        begins_with_page_break: false,
        lines: vec![line()],
    }
}

#[test]
fn trailing_section_line_on_a_closed_page_keeps_the_closing_frame() {
    // Paragraph A (section 0, 1440) and paragraph B (section 1, 1134)
    // share one page: section 1 continues on the page section 0 opened,
    // so the page is section 0's and every line of it stands at 1440.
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
        sections: vec![
            frame(1440, docx_model::SectionBreakKind::NextPage),
            frame(1134, docx_model::SectionBreakKind::Continuous),
        ],
        notes: Notes::none(2),
        paragraphs: vec![para(0), para(1)],
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    let pages = paginate(&doc).expect("a valid document must paginate");
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].section, 0);
    let xs: Vec<i32> = pages[0].lines.iter().map(|l| l.box_tw.x0_tw).collect();
    assert_eq!(
        xs,
        vec![1440, 1440],
        "every line of the page uses the closing frame"
    );
}

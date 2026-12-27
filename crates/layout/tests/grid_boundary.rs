// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 MantoConvertPdf contributors

//! L-GRIDLAW boundary law: between two paragraphs the font-metric
//! step is quantized to the section line pitch when the section
//! declares a docGrid `lines` pitch, and stays the R-04 step when
//! it does not.

use layout::{Document, LineFlow, Notes, ParagraphFlow, SectionFrame, paginate};
use shaping::{LineMetrics, LineRule};

fn frame(pitch: Option<i32>) -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        grid_line_pitch_tw: pitch,
        text_top_tw: 1000,
        text_bottom_tw: 9000,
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

fn metrics() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 300,
        blank_single_tw: 0,
    }
}

fn one_line_paragraph() -> ParagraphFlow {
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
        lines: vec![LineFlow {
            metrics: metrics(),
            box_left_tw: 0,
            box_width_tw: 6000,
            page_break_after: false,
            column_break_after: false,
            image_height_tw: None,
        }],
        page_break_before: false,
        begins_with_page_break: false,
    }
}

fn document(pitch: Option<i32>) -> Document {
    let paragraphs = vec![one_line_paragraph(), one_line_paragraph()];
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
        sections: vec![frame(pitch)],
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    }
}

fn second_line_top(pitch: Option<i32>) -> i32 {
    let pages = paginate(&document(pitch)).expect("paginate");
    let page = &pages[0];
    let mut tops: Vec<i32> = page.lines.iter().map(|line| line.baseline_tw).collect();
    tops.sort_unstable();
    tops[1] - tops[0]
}

#[test]
fn grid_pitch_quantizes_the_paragraph_boundary_step() {
    assert_eq!(second_line_top(None), 300);
    assert_eq!(second_line_top(Some(312)), 312);
}

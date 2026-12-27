// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-DIAG-143 (RED): the auto-multiple excess under an image line is
//! ink-free space and does not enter the fit. The L3-073 probe: the
//! image (ink 396.65 pt) fits page 1 in LibreOffice, while our fit
//! charged the 13.8 pt AUTO-multiple excess below the picture
//! (`(ratio - 1) x single`, 276 tw) against the text bottom and pushed
//! the picture to page 2.

use layout::{Document, LineFlow, Notes, ParagraphFlow, SectionFrame, paginate};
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

fn image_line(height_tw: i32, descent_pt: f64) -> LineFlow {
    LineFlow {
        metrics: LineMetrics {
            ascent_pt: f64::from(height_tw) / 20.0,
            ambient_ascent_pt: 0.0,
            descent_pt,
            single_tw: 0,
            blank_single_tw: 0,
        },
        box_left_tw: 0,
        box_width_tw: 6000,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: Some(height_tw),
    }
}

fn para(line: LineFlow) -> ParagraphFlow {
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
        lines: vec![line],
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

#[test]
fn an_image_line_fits_when_only_its_auto_excess_overflows() {
    // A text line above the picture (as in L3-073) puts the picture
    // on a non-empty page, so the progress rule cannot place it. The
    // 3600 tw image ink fits the area; its 276 tw AUTO excess overflows.
    let text = LineFlow {
        metrics: LineMetrics {
            ascent_pt: 10.0,
            ambient_ascent_pt: 0.0,
            descent_pt: 5.0,
            single_tw: 300,
            blank_single_tw: 0,
        },
        box_left_tw: 0,
        box_width_tw: 6000,
        page_break_after: false,
        column_break_after: false,
        image_height_tw: None,
    };
    let pages = paginate(&document(vec![para(text), para(image_line(3600, 13.8))]))
        .expect("a valid document must paginate");
    assert_eq!(pages.len(), 1);
}

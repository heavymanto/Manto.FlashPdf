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

//! L1 suite of the top paragraph border (L-SSIM-136-P41, law
//! L-BORDERTOP, I-02 amendment additive - ratifica differita): the
//! arriving paragraph B with `w:pBdr/w:top` reserves
//! `space_pt + width_eighths/8` points above its line, on the
//! boundary from A to B (the cousin of the bottom term of A).
//! Measured black-box on LibreOffice (probes d..h, `TMP\l-ssim-136-p41\
//! probe\`): top sz4/space1 moves the bordered line by -1,50;
//! sz8/space1 by -2,00; sz4/space4 by -4,50; sz12/space1 by -2,50;
//! sz4/space0 by -0,50 (pypdf y-up). Hermetic fixtures on the standard
//! frame of `spacing_sum.rs`. Fast lane.
//!
//! RED stage: compile-time E0560 - the `ParagraphFlow::border_top`
//! field does not exist yet.

use docx_model::{BorderBottom, BorderStyle};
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

fn top_border(width_eighths: u8, space_pt: u8) -> BorderBottom {
    BorderBottom {
        style: BorderStyle::Single,
        width_eighths,
        space_pt,
        color: None,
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

#[test]
fn the_top_border_reserves_space_plus_half_width_above_the_arriving_line() {
    // Law L-BORDERTOP: sz4 (0,5 pt) + space 1 pt = 1,5 pt = 30 tw.
    // A at 1200 (first line), B = 1200 + 300 (single advance) + 30
    // = 1530. Without the top B would sit at 1500.
    let a = para(vec![line(body())]);
    let b = ParagraphFlow {
        border_top: Some(top_border(4, 1)),
        ..para(vec![line(body())])
    };
    let pages = paginate(&document(vec![a, b])).expect("a valid document must paginate");
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1200, 1530]);
}

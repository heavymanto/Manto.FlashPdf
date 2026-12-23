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

//! L1 suite of the leading `w:br type=page` that carries a `before`
//! (law L-DIAG-201, the reinstated D4 errata of DIAG-173): when a
//! paragraph's first run is a page break, the break closes the page
//! and the paragraph's own `spacing before` is KEPT on the new page.
//! LibreOffice keeps it (DIAG-200 golden L5-205 p2: title at top-down
//! 97,6 pt; the suppressing reading gives 85,6 pt). Hermetic fixtures
//! on the standard frame of `paginate.rs`, no faces, no I/O. Fast lane.
//!
//! RED stage: the leading break reaches the paginator as a paragraph
//! with `page_break_before` set and its `before` carried intact. The
//! current paginator suppresses the `before` at page top, so the first
//! line sits at the natural text top (1200) instead of 1440.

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

fn para(lines: Vec<LineFlow>, before_tw: i32, page_break_before: bool) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        section: 0,
        spacing_before_tw: before_tw,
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
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        page_break_before,
        begins_with_page_break: page_break_before,
        lines,
    }
}

fn document(paragraphs: Vec<ParagraphFlow>) -> Document {
    Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        spacing_sum: false,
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

/// REVERTED LAW (L-DIAG-201, reverted same day): the leading break
/// does NOT keep the paragraph's own `before` unconditionally. The
/// blanket law regressed L5-186 (LO suppresses the before there,
/// -0.046 SSIM) while it fixed L5-205 (LO keeps it, +0.032): the
/// discriminant is unfound (hypothesis: LO keeps the before only when
/// the break closes a page with content). Until the scoped re-landing
/// the law is suppression: the first line of the new page sits at the
/// natural text top (1200), matching the pre-law behavior of both
/// documents' worse-but-known side. The law patch is preserved in
/// TMP\diag-173\green-attempt-full.patch.
#[test]
fn leading_break_before_is_suppressed_pending_the_discriminant() {
    let pages = paginate(&document(vec![
        para(vec![line()], 0, false),
        para(vec![line()], 240, true),
    ]))
    .expect("paginate");
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the auto-below-single line box in the paginator (tasks
//! T28s/T28s-bis, R-02 errata "percent box", I-06 unchanged - the
//! `effective_metrics` hook of T12a extends): hermetic fixtures on
//! one synthetic section frame, no faces, no corpus, no I/O. Fast
//! lane.
//!
//! The law under test: a line of a paragraph with
//! `lineRule = auto { line: N }`, N < 240, has a box
//! `H = trunc(single * round(N*100/240) / 100)` tall with the
//! baseline at `B = floor(0.8 * H)` - and those box parts replace
//! the font parts in every vertical use (the T12a pattern): the
//! page-top anchor, the boundary natural term, the fit test, the
//! rendering box. The INTRA step is the fractional rounding
//! (T28s-bis refinement: 201 per step at N=232 - the real DDS1
//! wobble averages 200.8; the T28s trunc box gave 200 and
//! regressed).
//!
//! The fixture metrics are Arial 9 pt (the DDS1 nota): A = 169 tw,
//! D = 38 tw, single = 207 tw. The auto-232 box: H = 200, B = 160,
//! D = 40. Every expected number matches a measurement on the
//! golden master (`verbale-passo0.md` T28s: LO pitches 599/601/209
//! on the heading / empty-194 / body-232 sequence of DDS1 p3).
//!
//! The frame of every test: text area from y=1000 to y=5000 twips,
//! column starting at x=1000, 6000 twips wide.
//!
//! RED stage: runtime - the anchor, the boundary and the intra
//! steps all read the font parts at HEAD (the T28s GREEN was
//! rolled back; this suite pins the refined law).

use layout::{Document, LineFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate};
use shaping::{LineMetrics, LineRule};

/// The standard frame: text top 1000, bottom 5000.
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

/// Arial 9 pt font parts: A 169 tw, D 38 tw, single 207 tw.
fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 8.45,
        ambient_ascent_pt: 0.0,
        descent_pt: 1.9,
        single_tw: 207,
        blank_single_tw: 0,
    }
}

fn single() -> LineRule {
    LineRule::Auto { line: 240 }
}

fn auto232() -> LineRule {
    LineRule::Auto { line: 232 }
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

fn para_before(lines: Vec<LineFlow>, rule: LineRule, before: i32) -> ParagraphFlow {
    ParagraphFlow {
        after_autospacing: None,
        before_autospacing: None,
        spacing_before_tw: before,
        ..para_rule(lines, rule)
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

fn baselines(page: &Page) -> Vec<i32> {
    page.lines.iter().map(|placed| placed.baseline_tw).collect()
}

// --- the page-top anchor ----------------------------------------------

#[test]
fn auto_below_single_page_top_anchor_is_box_ascent() {
    // First baseline of an auto-232 paragraph: text_top + B =
    // 1000 + 160 = 1160 (the font ascent would give 1169; measured
    // anchor delta +7 tw on the DDS1 nota body).
    let pages = run(&document(vec![para_rule(lines(body(), 1), auto232())]));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1160]);
}

// --- the intra-paragraph step -----------------------------------------

#[test]
fn auto_below_single_intra_step_rounds_the_fractional_parts() {
    // Every intra step is round(H_frac) = 201: 1160, 1361, 1562
    // (the real DDS1 wobble averages 200.8; the T28s trunc box
    // gave 200 and regressed p1 by +0.8 tw per line).
    let pages = run(&document(vec![para_rule(lines(body(), 3), auto232())]));
    assert_eq!(baselines(&pages[0]), vec![1160, 1361, 1562]);
}

// --- the paragraph boundary -------------------------------------------

#[test]
fn single_into_auto_below_single_boundary_reads_box_ascent() {
    // A single paragraph then an auto-232 one: the boundary is
    // D_font(38) + B(160) = 198 - the golden heading->nota-body
    // pitch of DDS1 p3 (the font law gives 207).
    let pages = run(&document(vec![
        para_rule(lines(body(), 1), single()),
        para_rule(lines(body(), 1), auto232()),
    ]));
    assert_eq!(baselines(&pages[0]), vec![1169, 1367]);
}

#[test]
fn auto_below_single_into_single_boundary_reads_box_descent() {
    // An auto-232 paragraph then a single one: the boundary is
    // D_box(40) + A_font(169) = 209 (the font law gives 201).
    let pages = run(&document(vec![
        para_rule(lines(body(), 1), auto232()),
        para_rule(lines(body(), 1), single()),
    ]));
    assert_eq!(baselines(&pages[0]), vec![1160, 1369]);
}

#[test]
fn empty_mark_paragraph_between_single_and_auto() {
    // The DDS1 p3 sequence: single heading / empty mark paragraph
    // with before=194 / auto-232 body. The empty paragraph
    // contributes its own single box (207) and the two boundaries
    // read the box parts: 1169 + (38+169+194) = 1570, then
    // 1570 + (38+160) = 1768. The whole pitch 1169 -> 1768 = 599
    // is the golden measurement (our engine gives 608).
    let pages = run(&document(vec![
        para_rule(lines(body(), 1), single()),
        para_before(lines(body(), 1), single(), 194),
        para_rule(lines(body(), 1), auto232()),
    ]));
    assert_eq!(baselines(&pages[0]), vec![1169, 1570, 1768]);
}

// --- the render box ----------------------------------------------------

#[test]
fn auto_below_single_render_box_is_box_parts() {
    // The rendering box of an auto-232 line: top one box ascent
    // above the baseline, height B + D = H = 200: y0 = 1160-160 =
    // 1000, height 200 (the font law would give y0 = 991, 207).
    let pages = run(&document(vec![para_rule(lines(body(), 1), auto232())]));
    let placed = &pages[0].lines[0];
    assert_eq!(placed.box_tw.y0_tw, 1000);
    assert_eq!(placed.box_tw.height_tw, 200);
}

// --- regression pins: the untouched domain -----------------------------

#[test]
fn auto_at_single_boundary_is_unchanged() {
    // N = 240 is the single rule: font parts everywhere (the
    // historical law, pinned by the whole corpus).
    let pages = run(&document(vec![
        para_rule(lines(body(), 1), single()),
        para_rule(lines(body(), 1), LineRule::Auto { line: 240 }),
    ]));
    assert_eq!(baselines(&pages[0]), vec![1169, 1376]);
}

#[test]
fn auto_above_single_boundary_is_unchanged() {
    // Departing an auto-276 line keeps the font parts plus the
    // truncated extra: the boundary 207 + 31 = 238 (pinned by the
    // corpus docDefaults; the golden a276->heading pitch).
    let pages = run(&document(vec![
        para_rule(lines(body(), 1), LineRule::Auto { line: 276 }),
        para_rule(lines(body(), 1), single()),
    ]));
    assert_eq!(baselines(&pages[0]), vec![1169, 1407]);
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the atLeast line anchor (G3 law L-ATLEAST-ANCHOR,
//! `TMP\g3\diag-c10\verbale.md` section 1, probes
//! `TMP\g3\wt-atleast\step0_leggi.py`): hermetic fixtures - hand
//! computed baselines on one synthetic section frame, no faces, no
//! corpus, no I/O. Fast lane.
//!
//! The law under test: a line of a paragraph with
//! `lineRule = atLeast { twips: N }` where N is beyond the line's
//! NATURAL box (A + D) lives in a stride box
//! `[baseline - A - shift, baseline + D + extra - shift]` (height
//! A + D + extra, the unchanged advance) with the ink at the
//! BOTTOM: the anchor baseline is `anchor + A + shift` with
//! `shift = max(0, N - natural)`. We used to anchor the ink at the
//! TOP of the stride, so every atLeast block sat `shift` too high
//! (the L1-009 constant dy). The boundary composition keeps the
//! downstream invariant: the departing box ends `extra - shift`
//! below the ink and the arriving line's box TOP anchors at the
//! boundary (its ink sits `shift` lower) - a paragraph after an
//! atLeast block lands exactly where it lands today. `auto` never
//! moves the anchor (probe step6h) and `exact` keeps its own 80%
//! box (T12a). Measured black-box on the fresh golden master
//! (P1 entry/pitch/exit, P2 vAlign, P3 page top; the +2.42 pt
//! constant of the fresh LibreOffice is version drift, section 0
//! of the verbale).
//!
//! The frame of every test: text area from y=1000 to y=5000 twips,
//! column starting at x=1000, 6000 twips wide. The body line:
//! A=200, D=100, single=300 twips (natural = A + D = 300, so
//! `extra = N - single` equals `shift = N - natural`); the
//! `narrow_single` variant carries single=250 to pin the two
//! quantities apart. Every expected number is derived in the
//! comments.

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

/// A frame with a custom text bottom (the fit tests).
fn frame_bottom(bottom: i32) -> SectionFrame {
    SectionFrame {
        text_bottom_tw: bottom,
        ..frame()
    }
}

/// The body line metrics: A=200, D=100, single=300 twips
/// (natural = 300).
fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 300,
        blank_single_tw: 0,
    }
}

/// The narrow-single variant: A=200, D=100 (natural = 300),
/// single=250 - the corpus regime where the advance extra
/// (`N - single`) and the anchor shift (`N - natural`) differ.
fn narrow_single() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
        ambient_ascent_pt: 0.0,
        descent_pt: 5.0,
        single_tw: 250,
        blank_single_tw: 0,
    }
}

/// Single spacing (240 = 1.0 line).
fn single() -> LineRule {
    LineRule::Auto { line: 240 }
}

fn atleast(n: i32) -> LineRule {
    LineRule::AtLeast { twips: n }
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
/// spacing, keep controls off, widow control off (the fit tests
/// place single lines).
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
        widow_control: false,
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

fn document_bottom(paragraphs: Vec<ParagraphFlow>, bottom: i32) -> Document {
    Document {
        sections: vec![frame_bottom(bottom)],
        ..document(paragraphs)
    }
}

fn run(doc: &Document) -> Vec<Page> {
    paginate(doc).expect("a valid document must paginate")
}

fn baselines(page: &Page) -> Vec<i32> {
    page.lines.iter().map(|placed| placed.baseline_tw).collect()
}

// --- the anchor: the extra sits ABOVE the ink ----------------------

#[test]
fn atleast_extra_sits_above_the_ink_at_the_page_top() {
    // atLeast 360, natural 300: shift = 60, the first baseline is
    // text_top + A + shift = 1000 + 200 + 60 = 1260 (the ink hugs
    // the box BOTTOM: baseline = box_bottom - D = 1360 - 100). The
    // top-anchored reading would give 1200.
    let pages = run(&document(vec![para_rule(lines(body(), 1), atleast(360))]));
    assert_eq!(pages.len(), 1);
    assert_eq!(baselines(&pages[0]), vec![1260]);
}

#[test]
fn atleast_below_natural_keeps_the_top_anchor() {
    // atLeast 280 < natural 300: no shift, no extra - the anchor is
    // the natural one (the corpus regime, probe step6h spirit).
    let pages = run(&document(vec![para_rule(lines(body(), 1), atleast(280))]));
    assert_eq!(baselines(&pages[0]), vec![1200]);
}

#[test]
fn atleast_intra_pitch_is_the_unchanged_stride() {
    // The advance is untouched: every intra step is
    // D + A + extra = 100 + 200 + 60 = 360: 1260, 1620, 1980.
    let pages = run(&document(vec![para_rule(lines(body(), 3), atleast(360))]));
    assert_eq!(baselines(&pages[0]), vec![1260, 1620, 1980]);
}

// --- the boundary: the downstream stays invariant -------------------

#[test]
fn atleast_exit_reads_the_box_bottom_not_the_departing_extra() {
    // narrow single (250): extra = 110, shift = 60, so the
    // departing lead below the ink is extra - shift = 50. The exit
    // step into the auto paragraph is D + A + 50 = 350: 1260, 1610.
    // The naive anchor-only fix (shift without the boundary
    // correction) would give 1260 + 410 = 1670; the pre-law code
    // anchored the first line at 1200.
    let doc = document(vec![
        para_rule(lines(narrow_single(), 1), atleast(360)),
        para(lines(narrow_single(), 1)),
    ]);
    assert_eq!(baselines(&run(&doc)[0]), vec![1260, 1610]);
}

#[test]
fn entry_into_atleast_carries_the_arriving_shift() {
    // auto -> atLeast 360 (narrow single): the arriving line's box
    // TOP anchors at the boundary, its ink sits shift = 60 lower:
    // step = D + A + 60 = 360: 1200, 1560 (the pre-law step was the
    // bare natural 300 -> 1500; the measured P1 entry gap grows
    // linearly with N).
    let doc = document(vec![
        para(lines(narrow_single(), 1)),
        para_rule(lines(narrow_single(), 1), atleast(360)),
    ]);
    assert_eq!(baselines(&run(&doc)[0]), vec![1200, 1560]);
}

#[test]
fn corpus_regime_below_natural_boundary_is_unchanged() {
    // narrow single, atLeast 280: extra = 30, shift = 0 - the
    // pre-law boundary keeps its full departing extra (the
    // probe5b-validated corpus regime): step = 300 + 30 = 330.
    let doc = document(vec![
        para_rule(lines(narrow_single(), 1), atleast(280)),
        para(lines(narrow_single(), 1)),
    ]);
    assert_eq!(baselines(&run(&doc)[0]), vec![1200, 1530]);
}

// --- the fit: the continuation anchors the box ----------------------

#[test]
fn atleast_continuation_on_the_next_page_anchors_the_box() {
    // text bottom 1400: line 1 fits (1260 + 100 = 1360), line 2
    // does not (1620 + 100) - the continuation on page 2 re-anchors
    // the box: 1000 + 200 + 60 = 1260 (the pre-law continuation sat
    // at 1200).
    let doc = document_bottom(vec![para_rule(lines(body(), 2), atleast(360))], 1400);
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1260]);
    assert_eq!(baselines(&pages[1]), vec![1260]);
}

#[test]
fn keepnext_fresh_page_prediction_reads_the_shifted_anchor() {
    // The retreat prediction mirrors the walk: the chain
    // atLeast(360, keepNext) -> auto on a 1650-tall area. The walk
    // places line 1 at 1260 (fits, 1360), the auto line fails
    // (1260 + 300 = 1560, bottom 1660 > 1650); the fresh-page
    // prediction reads the shifted anchor too (1260 -> 1560, still
    // over) so the keepNext breaks and the auto line moves alone to
    // page 2 at 1200. A prediction without the shift would accept
    // the retreat (1200 -> 1500, 1600 fits) and move both lines to
    // page 2.
    let mut head = para_rule(lines(body(), 1), atleast(360));
    head.keep_with_next = true;
    let doc = document_bottom(vec![head, para(lines(body(), 1))], 1650);
    let pages = run(&doc);
    assert_eq!(pages.len(), 2);
    assert_eq!(baselines(&pages[0]), vec![1260]);
    assert_eq!(baselines(&pages[1]), vec![1200]);
}

// --- the cell: the same anchor at the content top -------------------

mod cell {
    use super::*;
    use docx_model::VAlign;
    use layout::{CellParagraphFlow, FlowBlock, TableCellFlow, TableFlow, TableRowFlow};

    fn cell_para_rule(line: LineFlow, rule: LineRule) -> CellParagraphFlow {
        CellParagraphFlow {
            lead_single_tw: 240,
            contextual_spacing: false,
            style_id: None,
            note_flows: Vec::new(),
            ink_exceed_tw: 0,
            widow_control: true,
            line_rule: rule,
            spacing_before_tw: 0,
            spacing_after_tw: 0,
            border_bottom: None,
            lines: vec![line],
        }
    }

    fn cell_line() -> LineFlow {
        LineFlow {
            metrics: body(),
            box_left_tw: 108,
            box_width_tw: 2784,
            page_break_after: false,
            column_break_after: false,
            image_height_tw: None,
        }
    }

    fn row(rule: LineRule) -> TableRowFlow {
        TableRowFlow {
            cells: vec![TableCellFlow {
                paragraphs: vec![cell_para_rule(cell_line(), rule)],
                blocks: Vec::new(),
                v_align: VAlign::Top,
                vmerge_host: false,
                vmerge_rows: 0,
                blank: false,
                opens_blank: false,
            }],
            tr_height: None,
            tbl_header: false,
            cant_split: false,
            keep_with_next: false,
            border_top_tw: 10,
            cells_top_tw: 10,
            own_border_top_tw: 10,
            cells_own_top_tw: 10,
            border_bottom_tw: 10,
            cells_bottom_tw: 10,
            margin_top_tw: 0,
            margin_bottom_tw: 0,
            has_empty_cell: false,
            anchor_footprint_tw: None,
        }
    }

    fn table(rows: Vec<TableRowFlow>) -> TableFlow {
        TableFlow {
            floating_y_tw: None,
            top_float: None,
            section: 0,
            border_bottom_tw: 10,
            left_offset_tw: -108,
            grid: vec![6000],
            entry_bt_tw: (rows).first().map(|r| r.border_top_tw).unwrap_or(0),
            rows,
            nested: None,
        }
    }

    fn doc(rules: Vec<LineRule>) -> Document {
        let blocks = rules
            .iter()
            .map(|_| FlowBlock::Table(0))
            .collect::<Vec<_>>();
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
            notes: Notes::none(0),
            paragraphs: Vec::new(),
            tables: vec![table(rules.into_iter().map(row).collect())],
            blocks,
        }
    }

    #[test]
    fn cell_atleast_anchor_puts_the_extra_above_the_ink() {
        // Row content top = 1000 + border 10 = 1010: the atLeast
        // line anchors at 1010 + A + shift = 1010 + 200 + 60 = 1270
        // (the pre-law cell anchor sat at 1210).
        let pages = run(&doc(vec![atleast(360), single()]));
        assert_eq!(pages.len(), 1);
        let placed = &pages[0].tables[0];
        assert_eq!(placed.rows[0].lines[0].baseline_tw, 1270);
        // The downstream row is INVARIANT: the departing lead lost
        // exactly the shift the baseline gained (content bottom
        // 1270 + 100 + 0 == 1210 + 100 + 60), so the second row's
        // line keeps today's position 1580 (fixture errata: the
        // first draft expected 1590, a hand-arithmetic slip of one
        // border in the row height - the invariance, not the
        // absolute border arithmetic, is the pinned property; the
        // row heights and the vAlign stacks do not move - probe
        // P2).
        assert_eq!(placed.rows[1].lines[0].baseline_tw, 1580);
    }
}

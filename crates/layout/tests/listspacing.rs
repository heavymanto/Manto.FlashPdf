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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the list-spacing boundary law (G3, law L-LISTSPACING,
//! `TMP\g3\diag-c2\verbale.md` law 2, probes `probe_listspace.py` /
//! `probe_autospace.py` / `probe_v5.py` on the carrier L1-012) - and
//! its ERRATA of batch 10 (`TMP\g3\lsp-errata\verbale-passo0.md`, the
//! diag-c5 §4.1 falsification): the same-numId suppression is NOT
//! unconditional. A spacing term drops at a same-list boundary only
//! when its OWNING paragraph carries an effective autospacing
//! attribute (`w:afterAutospacing`/`w:beforeAutospacing` present with
//! ANY value - LibreOffice ignores the value, "0" activates the mode
//! too; direct declaration or style cascade). Without the attribute
//! the declared terms apply normally even between same-numId
//! paragraphs (L4-096: LO ctrl 'statistics' p5 y=259.8 vs the after=0
//! mutant 251.8 - and our engine sat exactly at the mutant position).
//! The per-term shape: the after drops only on its owner's flag, the
//! before only on its own (the b160 matrix cell: afterAutospacing +
//! before=160 declared keeps max(0,160) = 160), and toward a NON-list
//! successor the declared after survives (the exit measurement:
//! auto0-after exit delta 23.4 == ctrl).
//!
//! The L1-012 world (where LibreOffice suppresses and the original
//! measurement was taken) carries BOTH attributes on the direct pPr -
//! its pins keep the flags and stay green. The boundary reappears at
//! a numId change (probe v4, run under the attributes) and the
//! explicit `w:contextualSpacing` of T16a keeps its own law.
//! Hermetic fixtures on the standard T11 frame; fast lane.
//!
//! The frame and body of every test: text area y=1000..5000, body
//! A=200/D=100/single=300 twips, so the single-rule boundary is
//! round_twips(100 + 200) = 300 and the first baseline is 1200.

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

/// A plain one-line paragraph with a style key, a list numId, the
/// contextual flag and the two effective autospacing flags under test
/// (single rule, no spacing unless overridden).
#[allow(clippy::too_many_arguments)]
fn para(
    style_key: Option<u32>,
    num_id: Option<u32>,
    contextual: bool,
    after_autospacing: Option<bool>,
    before_autospacing: Option<bool>,
) -> ParagraphFlow {
    ParagraphFlow {
        style_key,
        num_id,
        contextual_spacing: contextual,
        after_autospacing,
        before_autospacing,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: LineRule::Auto { line: 240 },
        keep_with_next: false,
        keep_lines: false,
        widow_control: true,
        border_bottom: None,
        border_top: None,
        sides: Default::default(),
        out_of_flow: false,
        frame_at: None,
        mark_revision: false,
        lines: vec![line()],
        page_break_before: false,
        begins_with_page_break: false,
    }
}

fn run(paragraphs: Vec<ParagraphFlow>) -> Vec<Page> {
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
        sections: vec![frame()],
        notes: Notes::none(paragraphs.len()),
        paragraphs,
        tables: Vec::new(),
        blocks: Vec::new(),
    };
    paginate(&doc).expect("a valid document must paginate")
}

fn baselines(page: &Page) -> Vec<i32> {
    page.lines.iter().map(|line| line.baseline_tw).collect()
}

#[test]
fn same_num_id_suppresses_the_boundary() {
    // L1-012 ctrl (RE-PINNED with the errata, `TMP\g3\lsp-errata\
    // verbale-passo0.md`): three bullets of the same numId,
    // before/after 200 twips each - LibreOffice renders the pure line
    // pitch at both internal boundaries (17.2 pt: no max(200, 200)).
    // The suppression survives the errata because the L1-012
    // paragraphs carry BOTH autospacing attributes on their direct
    // pPr (`w:beforeAutospacing="0" w:afterAutospacing="0"`) - the
    // fixtures gain the two flags, the expectations do not move.
    // 1200 + 300 + 300. (Fixture correction, documented: the first
    // paragraph's own `before` was zeroed - it applies at the
    // document start per R-04 D and is not this law's business; the
    // first RED run measured it at 1400.)
    let pages = run(vec![
        ParagraphFlow {
            spacing_before_tw: 0,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false, Some(false), Some(false))
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false, Some(false), Some(false))
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false, Some(false), Some(false))
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500, 1800]);
}

#[test]
fn same_num_id_without_autospacing_applies_the_boundary() {
    // ERRATA L-LISTSPACING (`TMP\g3\lsp-errata\verbale-passo0.md`,
    // the diag-c5 §4.1 falsification): the same-numId suppression is
    // NOT unconditional. On L4-096 (naked numPr bullets, after=160,
    // NO autospacing attributes) LibreOffice APPLIES the declared
    // after between same-numId paragraphs: ctrl 'statistics' p5
    // y=259.8 vs after=0 mutant 251.8 - the 8 pt boundary is there,
    // and our engine sat exactly at the after=0 position (the
    // suppression where LO applies). The matrix restricts the law:
    // a spacing term drops at a same-list boundary only when its
    // owning paragraph carries an effective autospacing attribute.
    // Here: two same-numId paragraphs, after=160 declared, no
    // autospacing - the boundary keeps max(160, 0) = 160.
    // 1200 + 300 + 160.
    let pages = run(vec![
        ParagraphFlow {
            spacing_before_tw: 0,
            spacing_after_tw: 160,
            ..para(Some(0), Some(7), false, None, None)
        },
        para(Some(0), Some(7), false, None, None),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1660]);
}

#[test]
fn auto_after_drops_only_the_after_term() {
    // The b160 matrix cell (L4-096 `auto0-after-b160`): the departing
    // paragraph carries afterAutospacing with after=160 declared, the
    // arriving one declares before=160 WITHOUT the attribute. The
    // auto mode zeroes the after only - the declared before survives
    // and the boundary keeps max(0, 160) = 160 (measured pitch 24.2
    // = 16.2 line + 8 pt). A boundary COLLAPSE would give 1500.
    // 1200 + 300 + 160.
    let pages = run(vec![
        ParagraphFlow {
            spacing_before_tw: 0,
            spacing_after_tw: 160,
            ..para(Some(0), Some(7), false, Some(false), None)
        },
        ParagraphFlow {
            spacing_before_tw: 160,
            ..para(Some(0), Some(7), false, None, None)
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1660]);
}

#[test]
fn auto_before_drops_only_the_before_term() {
    // The auto0-before matrix cell (L4-096): the arriving paragraph
    // carries beforeAutospacing with before=160 declared, the
    // departing one declares after=160 WITHOUT the attribute. The
    // auto mode zeroes the before only - max(160, 0) = 160 (measured
    // pitch 24.2, the value the old law cannot express: it drops
    // both terms on the bare same-list predicate).
    // 1200 + 300 + 160.
    let pages = run(vec![
        ParagraphFlow {
            spacing_before_tw: 0,
            spacing_after_tw: 160,
            ..para(Some(0), Some(7), false, None, None)
        },
        ParagraphFlow {
            spacing_before_tw: 160,
            ..para(Some(0), Some(7), false, None, Some(false))
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1660]);
}

#[test]
fn same_num_id_different_styles_still_suppresses() {
    // The law is relation-owned, not style-owned: two list paragraphs
    // of DIFFERENT styles but the same numId lose the boundary too
    // (the verbale's shared-numId predicate, not a same_style
    // extension). Both carry the autospacing attributes (the L1-012
    // signature), so the errata keeps the suppression.
    // 1200 + 300.
    let pages = run(vec![
        ParagraphFlow {
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false, Some(false), Some(false))
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            ..para(Some(1), Some(7), false, Some(false), Some(false))
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

#[test]
fn num_id_change_restores_the_boundary() {
    // Probe v4 (run under the attributes, L1-012): the third
    // paragraph switches to another numId - the boundary before it
    // applies max(200, 200) = 200 again. The auto mode zeroes the
    // terms only INSIDE the list: at the numId change same-list is
    // false and both declared values return.
    // 1200 + 300 + 300 + 200. (Same fixture correction as the first
    // test: the opening paragraph's `before` stays zero.)
    let pages = run(vec![
        ParagraphFlow {
            spacing_before_tw: 0,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false, Some(false), Some(false))
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false, Some(false), Some(false))
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            spacing_after_tw: 200,
            ..para(Some(0), Some(9), false, Some(false), Some(false))
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500, 2000]);
}

#[test]
fn auto_after_keeps_the_declared_value_toward_a_non_list_paragraph() {
    // The exit measurement (L4-096 `x-auto0-after`, exit.txt): under
    // afterAutospacing the declared after survives toward a NON-list
    // successor - the auto zero is list-internal only (measured exit
    // delta 23.4 == ctrl; the after=0 mutant measures 15.4). The
    // departing paragraph carries the flag AND after=200: the
    // boundary toward the plain paragraph keeps max(200, 0) = 200.
    // 1200 + 300 + 200.
    let pages = run(vec![
        ParagraphFlow {
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false, Some(false), Some(false))
        },
        para(Some(0), None, false, None, None),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1700]);
}

#[test]
fn zero_num_id_never_matches() {
    // The layout contract mirrors the engine discriminator: a zero
    // numId is no list identity (R-05 par. 4.6 errata), so two
    // Some(0) paragraphs keep the plain R-04 boundary even with the
    // autospacing attributes present (the auto zero needs the list).
    // 1200 + 300 + 200.
    let pages = run(vec![
        ParagraphFlow {
            spacing_after_tw: 200,
            ..para(Some(0), Some(0), false, Some(false), Some(false))
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            ..para(Some(0), Some(0), false, Some(false), Some(false))
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1700]);
}

#[test]
fn contextual_flag_keeps_its_own_law_across_lists() {
    // T16a pin: the explicit flag of a same-style pair suppresses the
    // flagged paragraph's own term even when the two numIds DIFFER -
    // the list law neither replaces nor weakens the contextual one.
    // 1200 + 300 (the after of 40 dies, T16a probe D/G').
    let pages = run(vec![
        ParagraphFlow {
            spacing_after_tw: 40,
            ..para(Some(0), Some(7), true, None, None)
        },
        para(Some(0), Some(9), false, None, None),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

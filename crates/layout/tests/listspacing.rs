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
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 suite of the list-spacing boundary law (G3, law L-LISTSPACING,
//! `TMP\g3\diag-c2\verbale.md` law 2, probes `probe_listspace.py` /
//! `probe_autospace.py` / `probe_v5.py` on the carrier L1-012): at the
//! boundary of two adjacent paragraphs that share the same EFFECTIVE
//! numId, LibreOffice applies no `max(after, before)` at all - the
//! implicit contextualSpacing of list continuity (LO pitch 17.2 pt vs
//! our 23.2: the 6 pt boundary was the whole residual). The boundary
//! reappears at a numId change (probe v4: 23.2), survives toward a
//! non-list paragraph (probe v2) and the explicit
//! `w:contextualSpacing` of T16a keeps its own law. Hermetic fixtures
//! on the standard T11 frame; fast lane.
//!
//! The frame and body of every test: text area y=1000..5000, body
//! A=200/D=100/single=300 twips, so the single-rule boundary is
//! round_twips(100 + 200) = 300 and the first baseline is 1200.

use layout::{Document, LineFlow, Notes, Page, ParagraphFlow, SectionFrame, paginate};
use shaping::{LineMetrics, LineRule};

fn frame() -> SectionFrame {
    SectionFrame {
        break_kind: docx_model::SectionBreakKind::NextPage,
        text_top_tw: 1000,
        text_bottom_tw: 5000,
        text_left_tw: 1000,
        column_width_tw: 6000,
        column_count: 1,
        column_gap_tw: 0,
        header_extent_bottom_tw: None,
        footer_extent_top_tw: None,
        title_page: false,
        hf_variants: Default::default(),
    }
}

fn body() -> LineMetrics {
    LineMetrics {
        ascent_pt: 10.0,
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
    }
}

/// A plain one-line paragraph with a style key, a list numId and the
/// contextual flag under test (single rule, no spacing unless
/// overridden).
fn para(style_key: Option<u32>, num_id: Option<u32>, contextual: bool) -> ParagraphFlow {
    ParagraphFlow {
        style_key,
        num_id,
        contextual_spacing: contextual,
        section: 0,
        spacing_before_tw: 0,
        spacing_after_tw: 0,
        line_rule: LineRule::Auto { line: 240 },
        keep_with_next: false,
        keep_lines: false,
        widow_control: true,
        border_bottom: None,
        mark_revision: false,
        lines: vec![line()],
        page_break_before: false,
    }
}

fn run(paragraphs: Vec<ParagraphFlow>) -> Vec<Page> {
    let doc = Document {
        float_push: Vec::new(),
        spacing_sum: false,
        textboxes: Vec::new(),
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
    // L1-012 ctrl: three bullets of the same numId, before/after 200
    // twips each - LO renders the pure line pitch at both internal
    // boundaries (17.2 pt: no max(200, 200)). 1200 + 300 + 300.
    // (Fixture correction, documented: the first paragraph's own
    // `before` was zeroed - it applies at the document start per
    // R-04 D and is not this law's business; the first RED run
    // measured it at 1400.)
    let pages = run(vec![
        ParagraphFlow {
            spacing_before_tw: 0,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false)
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false)
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false)
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500, 1800]);
}

#[test]
fn same_num_id_without_autospacing_applies_the_boundary() {
    // ERRATA L-LISTSPACING (G3, `TMP\g3\lsp-errata\verbale-passo0.md`,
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
            ..para(Some(0), Some(7), false)
        },
        para(Some(0), Some(7), false),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1660]);
}

#[test]
fn same_num_id_different_styles_still_suppresses() {
    // The law is relation-owned, not style-owned: two list paragraphs
    // of DIFFERENT styles but the same numId lose the boundary too
    // (the verbale's shared-numId predicate, not a same_style
    // extension). 1200 + 300.
    let pages = run(vec![
        ParagraphFlow {
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false)
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            ..para(Some(1), Some(7), false)
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

#[test]
fn num_id_change_restores_the_boundary() {
    // Probe v4: the third paragraph switches to another numId - the
    // boundary before it applies max(200, 200) = 200 again.
    // 1200 + 300 + 300 + 200. (Same fixture correction as the first
    // test: the opening paragraph's `before` stays zero.)
    let pages = run(vec![
        ParagraphFlow {
            spacing_before_tw: 0,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false)
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false)
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            spacing_after_tw: 200,
            ..para(Some(0), Some(9), false)
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500, 2000]);
}

#[test]
fn boundary_toward_a_plain_paragraph_keeps_the_spacing() {
    // Probe v2: the boundary between a list paragraph and a NON-list
    // successor keeps R-04 - only the list's own after applies.
    // 1200 + 300 + 200.
    let pages = run(vec![
        ParagraphFlow {
            spacing_after_tw: 200,
            ..para(Some(0), Some(7), false)
        },
        para(Some(0), None, false),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1700]);
}

#[test]
fn zero_num_id_never_matches() {
    // The layout contract mirrors the engine discriminator: a zero
    // numId is no list identity (R-05 par. 4.6 errata), so two
    // Some(0) paragraphs keep the plain R-04 boundary.
    // 1200 + 300 + 200.
    let pages = run(vec![
        ParagraphFlow {
            spacing_after_tw: 200,
            ..para(Some(0), Some(0), false)
        },
        ParagraphFlow {
            spacing_before_tw: 200,
            ..para(Some(0), Some(0), false)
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
            ..para(Some(0), Some(7), true)
        },
        para(Some(0), Some(9), false),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

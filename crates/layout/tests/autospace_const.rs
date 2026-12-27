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

//! L1 suite of the HTML auto-spacing constant law (G3, law L-AUTOSPACE,
//! `TMP\g3\autospace\verbale-passo0.md`, the component 2 the
//! L-LISTSPACING errata declared out of scope): when
//! `w:beforeAutospacing`/`w:afterAutospacing` carries the ACTIVE value
//! ="1", LibreOffice does NOT render the declared term - it renders the
//! HTML constant, measured black-box on the parametric matrix
//! (`TMP\g3\autospace\matrix.txt`):
//!
//! - the constant is **280 tw (14 pt)**, REPLACING the declared value
//!   (X = 0/160/400 all render 14.0: not a max, not the declared) at
//!   every boundary that is not same-numId, on both sides (before term
//!   and after term), font-size independent (10/12/20 pt);
//! - under `w:doNotUseHTMLParagraphAutoSpacing` (the L-SPACINGSUM flag,
//!   `Document::spacing_sum`) the constant is **100 tw (5 pt)**
//!   (`compat2.txt`);
//! - the composition rule stays R-04: max against the other side's
//!   declared term without the flag (D=120 -> 14.0, D=400 -> 20.0),
//!   SUM under it (100 + D: 120 -> 11.0, 400 -> 25.0) (`compose.txt`);
//! - at the DOCUMENT START the active before renders **ZERO** (not the
//!   constant: entry X=160/400 both measure +0.0 - the "+14 pt at the
//!   entrance" of the lsp-errata verbale was the non-list -> LIST
//!   block boundary, which does carry the constant); under the compat
//!   flag the entry renders the 100 tw constant (`compat.txt`);
//! - the same-numId boundary stays ZERO under any value (the
//!   L-LISTSPACING errata is value-inert: auto1-both intra == auto0);
//! - the inactive value ="0" (`Some(false)`) keeps the declared term
//!   toward non-list (the errata's exit pin).
//!
//! Hermetic fixtures on the standard T11 frame; fast lane. The frame
//! and body of every test: text area y=1000..5000, body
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

/// A plain one-line paragraph carrying the two effective autospacing
/// attributes under test (single rule, no spacing unless overridden).
fn para(after_autospacing: Option<bool>, before_autospacing: Option<bool>) -> ParagraphFlow {
    ParagraphFlow {
        style_key: Some(0),
        num_id: None,
        contextual_spacing: false,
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

fn run_sum(paragraphs: Vec<ParagraphFlow>) -> Vec<Page> {
    let doc = Document {
        float_push: Vec::new(),
        mark_only: Vec::new(),
        empty_box_hosts: Vec::new(),
        line_drops: Vec::new(),
        spacing_sum: true,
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
fn active_autospacing_replaces_the_declared_before_term_with_the_constant() {
    // Matrix cell A (before side, X=400, `matrix.txt`): the arriving
    // paragraph carries beforeAutospacing ="1" with a declared before
    // of 400 tw - LibreOffice renders 14.0 pt (280 tw), NOT the
    // declared 20.0 pt: the constant REPLACES the value (X=0 and
    // X=160 render 14.0 too). Boundary = 300 (single rule) + 280.
    // The declared-value reading would give 1200 + 300 + 400 = 1900.
    let pages = run(vec![
        para(None, None),
        ParagraphFlow {
            spacing_before_tw: 400,
            ..para(None, Some(true))
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1780]);
}

#[test]
fn active_autospacing_replaces_the_declared_after_term_with_the_constant() {
    // Matrix cell A (after side, X=400): the departing paragraph
    // carries afterAutospacing ="1" with a declared after of 400 tw
    // toward a NON-list successor - the term renders 280 tw. The
    // x-auto1-after exit measurement of the lsp-errata matrix
    // (291.4 -> 297.4 = +14 pt over the declared surviving under
    // ="0"). The declared-value reading would give 1900.
    let pages = run(vec![
        ParagraphFlow {
            spacing_after_tw: 400,
            ..para(Some(true), None)
        },
        para(None, None),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1780]);
}

#[test]
fn active_autospacing_renders_zero_before_at_the_document_start() {
    // Matrix seat B (entry, X=400, `matrix.txt`): the OPENING
    // paragraph carries beforeAutospacing ="1" with a declared before
    // of 400 tw - LibreOffice renders ZERO at the document start
    // (both X=160 and X=400 measure +0.0; the declared applies under
    // ="0" and without the attribute, R-04 D). First baseline stays
    // 1200; the declared-value reading would give 1600.
    let pages = run(vec![
        ParagraphFlow {
            spacing_before_tw: 400,
            ..para(None, Some(true))
        },
        para(None, None),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

#[test]
fn the_constant_sums_under_the_compat_flag() {
    // Matrix seat compat (`compat.txt` + `compose.txt`): under
    // w:doNotUseHTMLParagraphAutoSpacing (L-SPACINGSUM) the constant
    // is 100 tw AND the boundary composes as a SUM: departing
    // afterAutospacing ="1" (declared 0) + arriving declared before
    // 120 -> 100 + 120 = 220. Boundary = 300 + 220.
    // The max-with-declared reading would give 300 + 120 = 1620.
    let pages = run_sum(vec![
        para(Some(true), None),
        ParagraphFlow {
            spacing_before_tw: 120,
            ..para(None, None)
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1720]);
}

#[test]
fn the_entry_uses_the_flag_constant_under_the_compat_flag() {
    // Matrix seat compat (entry, `compat.txt`): under the compat flag
    // the document-start before of an ACTIVE paragraph renders the
    // 100 tw constant (measured +5.0 with X=400) - the no-flag seat
    // renders zero. First baseline = 1200 + 100.
    // The zero reading would give 1200; the declared 1600.
    let pages = run_sum(vec![
        ParagraphFlow {
            spacing_before_tw: 400,
            ..para(None, Some(true))
        },
        para(None, None),
    ]);
    assert_eq!(baselines(&pages[0]), vec![1300, 1600]);
}

#[test]
fn inactive_autospacing_keeps_the_declared_term() {
    // PIN of the errata's exit measurement (matrix A, auto0 column):
    // the value ="0" (attribute present, inactive) keeps the declared
    // term toward a non-list successor - X=400 renders 20.0 pt in
    // LibreOffice. Boundary = 300 + 400.
    let pages = run(vec![
        para(None, None),
        ParagraphFlow {
            spacing_before_tw: 400,
            ..para(None, Some(false))
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1900]);
}

#[test]
fn the_constant_composes_with_max_against_the_other_declared_term() {
    // PIN of the composition (`compose.txt`, noflag): the constant
    // takes the departing after's slot, the arriving before stays
    // declared - the ordinary R-04 max composes them:
    // max(280, 400) = 400. Boundary = 300 + 400 (the same ink the
    // declared-only pair renders - LibreOffice measures 20.0).
    let pages = run(vec![
        para(Some(true), None),
        ParagraphFlow {
            spacing_before_tw: 400,
            ..para(None, None)
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1900]);
}

#[test]
fn same_list_boundary_stays_zero_under_the_active_value() {
    // PIN of the value-inert intra drop (matrix seat C): two
    // same-numId paragraphs with BOTH attributes ="1" and declared
    // before/after of 400 tw each - LibreOffice renders the pure line
    // pitch (intra 13.8 = LINE with 400/400 declared, the
    // auto1-both cell of the lsp-errata matrix). The constant never
    // enters a same-list boundary. 1200 + 300.
    let pages = run(vec![
        ParagraphFlow {
            spacing_after_tw: 400,
            num_id: Some(7),
            ..para(Some(true), Some(true))
        },
        ParagraphFlow {
            spacing_before_tw: 400,
            num_id: Some(7),
            ..para(Some(true), Some(true))
        },
    ]);
    assert_eq!(baselines(&pages[0]), vec![1200, 1500]);
}

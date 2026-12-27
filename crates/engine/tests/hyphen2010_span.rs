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

//! L1 suite of L-HYPHEN2010's ToUnicode half (G3 lotto 27, the
//! handed-over measurement of `TMP\g3\hdranchor-bis\REPORT.md`
//! par. 1.1): the HYPHEN U+2010 extracts VERBATIM. The golden
//! master's mechanism is NOT a CMap entry - its ToUnicode maps the
//! shared hyphen cid to U+002D exactly like ours does (step0_cmap:
//! LO cid 45 -> '-', MC cid 77 -> '-') and the verbatim codepoint
//! rides a per-use `/Span<</ActualText<FEFF2010>>> BDC ... Tj EMC`
//! around the glyph's show op (step0b: the golden wraps all four
//! L4-145 uses, the cid shown is the same `<2D>` the ASCII hyphens
//! use). The law: every NAKED U+2010 use renders inside its own
//! single-glyph ActualText span - the T22g vehicle, synthesized at
//! the placement translation (`local_spans`) where the per-use
//! cluster text of `ComposedLine::uses` is still in reach. The
//! engine's first-write-wins `to_unicode` note of the shared gid
//! stays untouched (the golden's own CMap keeps '-'): a document
//! whose first hyphen-family use is a U+2011/U+2010 before any ASCII
//! hyphen would note the other codepoint first - a declared lacuna,
//! zero instances in the park (census `census2010.txt`).
//!
//! Fast lane: no corpus, no bench, no I/O.

use docx_model::Alignment;
use engine::align::{ComposedLine, LineActualSpan, LineGlyph, LineRun, LineUse, place_line};
use pdf_out::{ActualTextSpan, Color};

/// One inch of left edge, 7200 tw of thread (the label_race
/// fixtures).
const BOX_LEFT: i32 = 1440;
const BOX_WIDTH: i32 = 7200;

/// A plain black run at 11 pt on font 0, 1000 units per em, no
/// tracking.
fn run() -> LineRun {
    LineRun {
        font: 0,
        size_pt: 11.0,
        color: Color::default(),
        underline: false,
        highlight: None,
        baseline_offset_tw: 0,
        units_per_em: 1000,
        tracking_tw: 0,
        revision: None,
        scale: 1.0,
        zero_ink: false,
        glyph_scale: 1.0,
    }
}

/// A word glyph of `units` font units on run 0.
fn glyph(id: u16, units: i32) -> LineGlyph {
    LineGlyph {
        id,
        advance_pt: units as f64 / 1000.0 * 11.0,
        run: 0,
        stretchable: false,
        advance_units: units,
        x_offset_pt: 0.0,
        gap_tw: 0,
        east_asian: false,
    }
}

/// The line under test: one run, left aligned, closing its paragraph
/// (no justify stretch - the law under test is the span synthesis,
/// not the e-rule).
fn line_with(
    glyphs: Vec<LineGlyph>,
    actual: Vec<LineActualSpan>,
    uses: Vec<LineUse>,
) -> ComposedLine {
    ComposedLine {
        centre_pt: None,
        alignment: Alignment::Left,
        last_line: true,
        compressed: false,
        marker: None,
        anchors: Vec::new(),
        runs: vec![run()],
        glyphs,
        actual,
        uses,
        images: Vec::new(),
        math: Vec::new(),
        checkboxes: Vec::new(),
        width_pt: f64::from(BOX_WIDTH) / 20.0,
    }
}

/// The core law: a naked use whose cluster is exactly U+2010 renders
/// inside its own single-glyph ActualText span - the golden's
/// `/Span<</ActualText<FEFF2010>>>` around the show op. The engine
/// today emits no span for it (the extraction falls to the shared
/// gid's ToUnicode '-', the L4-145 p10 channel defect).
#[test]
fn naked_u2010_use_becomes_a_single_glyph_actualtext_span() {
    // 'Gomez' + U+2010 + 'Salazar' - the L4-145 portator shape: the
    // hyphen glyph (id 45) is the SHARED one the ASCII hyphens use.
    let line = line_with(
        vec![
            glyph(10, 500),
            glyph(11, 500),
            glyph(12, 500),
            glyph(13, 500),
            glyph(14, 500),
            glyph(45, 300),
            glyph(20, 500),
        ],
        Vec::new(),
        vec![
            LineUse {
                index: 0,
                text: "G".to_string(),
            },
            LineUse {
                index: 1,
                text: "o".to_string(),
            },
            LineUse {
                index: 2,
                text: "m".to_string(),
            },
            LineUse {
                index: 3,
                text: "e".to_string(),
            },
            LineUse {
                index: 4,
                text: "z".to_string(),
            },
            LineUse {
                index: 5,
                text: "\u{2010}".to_string(),
            },
            LineUse {
                index: 6,
                text: "S".to_string(),
            },
        ],
    );
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(placed.len(), 1, "one run: {placed:?}");
    assert_eq!(
        placed[0].spans,
        vec![ActualTextSpan {
            start: 5,
            end: 6,
            text: "\u{2010}".to_string(),
        }],
        "the U+2010 use extracts through its own span: {placed:?}"
    );
}

/// The negative twin: the ASCII hyphen use on the same shared glyph
/// never spans - its extraction is the ToUnicode entry ('-'), the
/// golden's own channel for '535-553'.
#[test]
fn ascii_hyphen_use_never_spans() {
    let line = line_with(
        vec![glyph(10, 500), glyph(45, 300), glyph(20, 500)],
        Vec::new(),
        vec![
            LineUse {
                index: 0,
                text: "a".to_string(),
            },
            LineUse {
                index: 1,
                text: "-".to_string(),
            },
            LineUse {
                index: 2,
                text: "b".to_string(),
            },
        ],
    );
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert!(
        placed[0].spans.is_empty(),
        "the ASCII hyphen keeps the ToUnicode channel: {placed:?}"
    );
}

/// The guard: a use already covered by a decomposition group's
/// ActualText span never synthesizes a second one - the group owns
/// the extraction (the T22g law). The group and the synthesized law
/// share the translation point, so the no-duplicate guard lives
/// there too.
#[test]
fn group_covered_use_never_duplicates_the_span() {
    let line = line_with(
        vec![glyph(40, 500), mark(41, 0.05), glyph(42, 500)],
        vec![LineActualSpan {
            start: 0,
            end: 2,
            text: "à".to_string(),
        }],
        vec![
            // The group's base use: its cluster text is the whole
            // group's - a theoretical U+2010-headed decomposition
            // would land here, and the group must keep the span.
            LineUse {
                index: 0,
                text: "\u{2010}".to_string(),
            },
            LineUse {
                index: 2,
                text: "b".to_string(),
            },
        ],
    );
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(
        placed[0].spans,
        vec![ActualTextSpan {
            start: 0,
            end: 2,
            text: "à".to_string(),
        }],
        "the decomposition group owns its span alone: {placed:?}"
    );
}

/// A zero-advance combining mark drawn at the pen plus `x_offset_pt`
/// (the label_race fixture).
fn mark(id: u16, x_offset_pt: f64) -> LineGlyph {
    LineGlyph {
        id,
        advance_pt: 0.0,
        run: 0,
        stretchable: false,
        advance_units: 0,
        x_offset_pt,
        gap_tw: 0,
        east_asian: false,
    }
}

/// The golden's own emission law holds the run SPLIT too: a U+2010
/// use in its own placed run (the L4-145 source carries it in a
/// `w:r` of its own - the run split mirrors it) carries the span in
/// that run's local indices.
#[test]
fn u2010_span_translates_into_the_run_local_indices() {
    let mut glyphs = vec![
        glyph(10, 500),
        glyph(11, 500),
        glyph(45, 300),
        glyph(20, 500),
        glyph(21, 500),
    ];
    // Runs 0..2 on run 0, the hyphen and the rest on run 1.
    for glyph in glyphs.iter_mut().skip(2) {
        glyph.run = 1;
    }
    let line = ComposedLine {
        centre_pt: None,
        runs: vec![run(), run()],
        glyphs,
        actual: Vec::new(),
        uses: vec![
            LineUse {
                index: 0,
                text: "a".to_string(),
            },
            LineUse {
                index: 1,
                text: "b".to_string(),
            },
            LineUse {
                index: 2,
                text: "\u{2010}".to_string(),
            },
            LineUse {
                index: 3,
                text: "c".to_string(),
            },
            LineUse {
                index: 4,
                text: "d".to_string(),
            },
        ],
        ..line_with(Vec::new(), Vec::new(), Vec::new())
    };
    let placed = place_line(&line, BOX_LEFT, BOX_WIDTH);
    assert_eq!(placed.len(), 2, "two runs: {placed:?}");
    assert!(placed[0].spans.is_empty(), "run 0 has no span: {placed:?}");
    assert_eq!(
        placed[1].spans,
        vec![ActualTextSpan {
            start: 0,
            end: 1,
            text: "\u{2010}".to_string(),
        }],
        "the span addresses the hyphen's own run locally: {placed:?}"
    );
}

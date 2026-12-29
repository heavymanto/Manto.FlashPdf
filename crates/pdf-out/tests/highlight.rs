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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the highlight rendering (task T23, I-07 amendment -
//! ratifica differita): one `w:highlight` run paints one filled
//! rectangle BEHIND its glyphs, spanning the run extent (not the
//! line), with the vertical extent of the OS/2 win box of the run's
//! face at the run's effective size and baseline, in the floor-safe
//! color channel of T12b. The law is the black-box probe
//! `TMP\t23\passo0\probe-highlight-2.txt` on the LO references
//! (mkt-03/04/06, f-03): the rect coincides with the poppler word
//! bbox (the win-metrics channel of errata R-02) within 0.05 pt,
//! horizontally from the run's first pen position to its last.
//!
//! Fixture geometry: A4 (11906 x 16838 tw -> 595.3 x 841.9 pt, the
//! T22h y law residue -0.0102), one 'H' line at baseline 896 tw
//! (44.8 pt), run at x 720 tw (36 pt), face 1000 units per em with
//! win ascent 950 / descent 250 at 11 pt -> 10.45 pt above, 2.75 pt
//! below the baseline (13.2 pt tall), 'H' advancing 3.63 pt.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    WinBox, render,
};

use support::{FaceSpec, face_bytes, fills, glyph_id, text_shows, to_unicode, widths};

/// The probe face: 'H' advances 330 units at 1000 units per em,
/// win box 950/250 (the pair the highlight law reads).
fn face() -> FaceSpec {
    FaceSpec::new()
        .with_units_per_em(1000)
        .with_glyph('H', 330)
        .with_win(950, 250)
}

/// The Word `yellow` palette entry (T08 law): FF FF 00.
fn yellow() -> Color {
    Color {
        r: 1.0,
        g: 1.0,
        b: 0.0,
    }
}

/// One highlighted 'H' run at the fixture geometry.
fn highlighted_run() -> PlacedRun {
    let spec = face();
    PlacedRun {
        font: 0,
        size_pt: 11.0,
        x_tw: Twips::new(720),
        color: Color::default(),
        highlight: Some(yellow()),
        underline: false,
        baseline_offset_tw: Twips::new(0),
        glyphs: vec![PlacedGlyph {
            id: glyph_id(&spec, 'H'),
            advance_pt: 3.63,
            x_offset_pt: 0.0,
        }],
        spans: Vec::new(),
        revision: None,
        text_scale: 1.0,
    }
}

/// One A4 page with the given runs on one line (and no tables).
fn document(runs: Vec<PlacedRun>) -> RenderDocument {
    let spec = face();
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines: vec![RenderLine {
                rotated: false,
                downward: false,
                math: Vec::new(),
                baseline_tw: Twips::new(896),
                images: Vec::new(),
                runs,
                checkboxes: Vec::new(),
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: vec![RenderFont {
            name: "ProbeFace".to_string(),
            bytes: face_bytes(&spec),
            face_index: 0,
            units_per_em: spec.units_per_em,
            win: WinBox {
                ascent_units: spec.win.0,
                descent_units: spec.win.1,
            },
            underline: pdf_out::PostUnderline {
                position_units: spec.post.0,
                thickness_units: spec.post.1,
            },
            to_unicode: to_unicode(&spec),
            widths: widths(&spec),
            synthetic: Default::default(),
        }],
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
}

/// Renders and returns the single content stream.
fn content(document: &RenderDocument) -> Vec<u8> {
    let bytes = render(document).expect("render must succeed");
    let emitted = support::Emitted::new(bytes);
    let mut streams = emitted.content_streams();
    assert_eq!(streams.len(), 1, "one page, one content stream");
    streams.remove(0)
}

/// A plain (non-highlighted) 'H' run at the given x, for the
/// run-extent law.
fn plain_run(x_tw: i32) -> PlacedRun {
    let spec = face();
    PlacedRun {
        x_tw: Twips::new(x_tw),
        ..highlighted_run_template(&spec)
    }
}

/// The field template of a plain run (the shared literal of the
/// extent-law fixtures).
fn highlighted_run_template(spec: &FaceSpec) -> PlacedRun {
    PlacedRun {
        font: 0,
        size_pt: 11.0,
        x_tw: Twips::new(720),
        color: Color::default(),
        highlight: None,
        underline: false,
        baseline_offset_tw: Twips::new(0),
        glyphs: vec![PlacedGlyph {
            id: glyph_id(spec, 'H'),
            advance_pt: 3.63,
            x_offset_pt: 0.0,
        }],
        spans: Vec::new(),
        revision: None,
        text_scale: 1.0,
    }
}

#[test]
fn highlight_rect_is_the_win_box_behind_the_text() {
    // The law (probe-highlight-2.txt): one yellow fill per
    // highlighted run, spanning the run extent horizontally and the
    // win box vertically. x = 720/20 = 36; the run advances 3.63 ->
    // width 3.63. y_raw = 841.9 - 44.8 = 797.1; the win box at 11 pt
    // is 10.45 above and 2.75 below -> bottom 794.35 through the
    // T22h y law (trunc3(794.35 - 0.0102) = 794.339), height 13.2.
    // The text still shows (the fill never covers it).
    let stream = content(&document(vec![highlighted_run()]));
    let fills = fills(&stream);
    assert_eq!(fills.len(), 1, "one highlight fill");
    let fill = &fills[0];
    assert_eq!((fill.color.0, fill.color.1, fill.color.2), (1.0, 1.0, 0.0));
    assert_eq!(fill.x, 36.0, "the rect starts at the run pen");
    assert_eq!(fill.width, 3.63, "the rect spans the run advance");
    assert_eq!(fill.y, 794.339, "the rect bottom is the win descent");
    assert_eq!(fill.height, 13.2, "the rect is the full win box");
    assert_eq!(text_shows(&stream).len(), 1, "the glyph still renders");
}

#[test]
fn highlight_paints_before_the_text_objects() {
    // A fill is a path operator: it can never sit between BT and ET,
    // and the law places it before the text objects so the yellow
    // never covers the glyphs (probe-zorder.txt: LO paints `rg/re/f*`
    // before its BT).
    let stream = content(&document(vec![highlighted_run()]));
    let re_at = stream
        .windows(3)
        .position(|w| w == b" re")
        .expect("the highlight draws one rectangle");
    let bt_at = stream
        .windows(2)
        .position(|w| w == b"BT")
        .expect("the page carries text");
    assert!(
        re_at < bt_at,
        "the highlight fill precedes the text (re at {re_at}, BT at {bt_at})"
    );
}

#[test]
fn highlight_spans_the_run_not_the_line() {
    // mkt-03 law: the rect starts after the `[S3]` marker of the
    // line - the extent is the run's, never the line's. A plain run
    // at 720 tw then a highlighted run at 900 tw (45 pt): the fill
    // starts at 45, not at 36.
    let stream = content(&document(vec![
        plain_run(720),
        PlacedRun {
            x_tw: Twips::new(900),
            highlight: Some(yellow()),
            ..highlighted_run_template(&face())
        },
    ]));
    let fills = fills(&stream);
    assert_eq!(fills.len(), 1, "only the highlighted run fills");
    assert_eq!(fills[0].x, 45.0, "the rect follows the run origin");
    assert_eq!(fills[0].width, 3.63);
    assert_eq!(text_shows(&stream).len(), 2, "both runs render");
}

#[test]
fn highlight_follows_the_effective_baseline_and_size() {
    // Lacuna-declared law (no corpus carrier): a shifted run (the
    // vertAlign channel of T12d) paints its rect on the effective
    // baseline with the win box at the effective size. Offset 200 tw
    // (10 pt up), size 8 pt: asc 7.6, desc 2.0 (9.6 tall); y_raw =
    // 797.1 + 10 = 807.1, bottom 805.1 -> trunc3(805.1 - 0.0102) =
    // 805.089.
    let mut run = highlighted_run();
    run.baseline_offset_tw = Twips::new(200);
    run.size_pt = 8.0;
    let stream = content(&document(vec![run]));
    let fills = fills(&stream);
    assert_eq!(fills.len(), 1);
    assert_eq!(fills[0].y, 805.089, "the rect bottom follows the shift");
    assert_eq!(fills[0].height, 9.6, "the win box scales with the size");
}

#[test]
fn runs_without_highlight_paint_no_fill() {
    // Control: plain runs never fill (the vocabulary is opt-in per
    // run, like the underline flag).
    let stream = content(&document(vec![plain_run(720)]));
    assert!(fills(&stream).is_empty(), "no highlight, no fill");
}

#[test]
fn highlight_paints_after_the_cell_fills() {
    // Lacuna-declared z-order (L4): a highlighted run inside a
    // shaded cell paints its yellow over the cell fill - both before
    // the text, the highlight last among the fills.
    use pdf_out::{RenderFill, RenderTable};
    let mut doc = document(vec![highlighted_run()]);
    doc.pages[0].tables = vec![RenderTable {
        fills: vec![RenderFill {
            x0_tw: Twips::new(612),
            y0_tw: Twips::new(1173),
            x1_tw: Twips::new(4612),
            y1_tw: Twips::new(1403),
            color: Color {
                r: 0.95,
                g: 0.86,
                b: 0.86,
            },
        }],
        horizontals: Vec::new(),
        verticals: Vec::new(),
    }];
    let stream = content(&doc);
    let fills = fills(&stream);
    assert_eq!(fills.len(), 2, "the cell fill then the highlight");
    assert_eq!(
        (fills[0].color.0, fills[1].color.0),
        (0.95, 1.0),
        "the shd fill paints first, the highlight over it"
    );
}

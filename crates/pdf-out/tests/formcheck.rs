// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only, as published by the Free Software Foundation. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 tests of the checkbox emission (G3, law L-FORMCHECK,
//! `TMP\g3\formcheck\verbale.md`): every `RenderCheckBox` of a line
//! draws its square as four `m`/`l`/`S` segments on the stroke
//! channel (the same path the underline law and the pBdr rules use)
//! at 0.1 pt (the measured LO hairline, `w 0.1` at depth 0) in
//! black; a checked box adds the two corner-to-corner diagonals
//! (inset 1 tw). The reference emission:
//! `168.25 391.239 11.3 11.3 re S` with `0 0 0 RG` (L2-025 p1), the
//! X as `m`/`l`/`S` pairs (sonda 2).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderCheckBox, RenderDocument, RenderFont,
    RenderLine, RenderPage, render,
};

use support::{FaceSpec, face_bytes, glyph_id, strokes, to_unicode, widths};

/// The probe face: 'H' advances 330 units at 1000 units per em.
fn face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// One A4 page with a single 'H' line carrying the given checkboxes.
fn document(checkboxes: Vec<RenderCheckBox>) -> RenderDocument {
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
                checkboxes,
                baseline_tw: Twips::new(896),
                images: Vec::new(),
                runs: vec![PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(722),
                    color: Color::default(),
                    underline: false,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    glyphs: vec![PlacedGlyph {
                        id: glyph_id(&spec, 'H'),
                        advance_pt: 3.63,
                        x_offset_pt: 0.0,
                    }],

                    spans: Vec::new(),
                    revision: None,
                    text_scale: 1.0,
                }],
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
            underline: pdf_out::PostUnderline {
                position_units: spec.post.0,
                thickness_units: spec.post.1,
            },
            win: pdf_out::WinBox {
                ascent_units: spec.win.0,
                descent_units: spec.win.1,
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

/// The law square of the engine fixture (Probe 11 pt): side 170 tw,
/// top 151 tw above the baseline 896, pen 942 + inset 25 -> x 967.
fn law_checkbox(checked: bool) -> RenderCheckBox {
    RenderCheckBox {
        x_tw: Twips::new(967),
        side_tw: Twips::new(170),
        top_tw: Twips::new(151),
        checked,
    }
}

/// The rendered strokes of the first content stream.
fn rendered_strokes(document: &RenderDocument) -> Vec<support::Stroke> {
    let bytes = render(document).expect("render must succeed");
    let content = support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    strokes(&content)
}

#[test]
fn the_checkbox_square_draws_four_hairline_segments() {
    // x = 48.35, side = 8.5, baseline 44.8 from the top: the top edge
    // at 841.9 - 44.8 + 7.55 = 804.65 -> trunc3(804.65 - 0.0102) =
    // 804.639 (the T22h residue), the bottom at 796.139.
    let strokes = rendered_strokes(&document(vec![law_checkbox(false)]));
    assert_eq!(strokes.len(), 4, "four segments, one per side: {strokes:?}");
    for stroke in &strokes {
        assert!((stroke.width - 0.1).abs() < 1e-9, "the LO hairline");
        assert_eq!(stroke.color, (0.0, 0.0, 0.0), "black, floor-exact");
        assert_eq!(stroke.points.len(), 2, "one segment per stroke");
    }
    let expected: Vec<(f64, f64, f64, f64)> = vec![
        (48.35, 804.639, 56.85, 804.639),
        (56.85, 804.639, 56.85, 796.139),
        (56.85, 796.139, 48.35, 796.139),
        (48.35, 796.139, 48.35, 804.639),
    ];
    for (stroke, (x0, y0, x1, y1)) in strokes.iter().zip(expected) {
        assert!(
            (stroke.points[0].0 - x0).abs() < 1e-6,
            "start x: {stroke:?}"
        );
        assert!(
            (stroke.points[0].1 - y0).abs() < 1e-6,
            "start y: {stroke:?}"
        );
        assert!((stroke.points[1].0 - x1).abs() < 1e-6, "end x: {stroke:?}");
        assert!((stroke.points[1].1 - y1).abs() < 1e-6, "end y: {stroke:?}");
    }
}

#[test]
fn the_checked_box_adds_the_two_diagonals() {
    // The X: corner to corner, inset 1 tw (0.05 pt) - the measured
    // `168.25 402.539 m 179.5 391.289 l S` shape of sonda 2.
    let strokes = rendered_strokes(&document(vec![law_checkbox(true)]));
    assert_eq!(strokes.len(), 6, "square plus X: {strokes:?}");
    let diagonals: Vec<&support::Stroke> = strokes.iter().skip(4).collect();
    let expected: Vec<(f64, f64, f64, f64)> = vec![
        (48.4, 804.589, 56.8, 796.189),
        (56.8, 804.589, 48.4, 796.189),
    ];
    for (stroke, (x0, y0, x1, y1)) in diagonals.iter().zip(expected) {
        assert!(
            (stroke.points[0].0 - x0).abs() < 1e-6,
            "X start x: {stroke:?}"
        );
        assert!(
            (stroke.points[0].1 - y0).abs() < 1e-6,
            "X start y: {stroke:?}"
        );
        assert!(
            (stroke.points[1].0 - x1).abs() < 1e-6,
            "X end x: {stroke:?}"
        );
        assert!(
            (stroke.points[1].1 - y1).abs() < 1e-6,
            "X end y: {stroke:?}"
        );
    }
    for stroke in &strokes {
        assert!((stroke.width - 0.1).abs() < 1e-9, "the LO hairline");
    }
}

#[test]
fn a_line_without_checkboxes_draws_no_square() {
    let strokes = rendered_strokes(&document(Vec::new()));
    assert!(strokes.is_empty(), "no checkbox, no stroke: {strokes:?}");
}

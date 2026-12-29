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

//! L1 tests of the underline law (task T12, interface I-07 Q6,
//! ratified 11 Nov 2026): the sonda
//! `TMP\t12\passo0\probe_underline_law.py` measured LibreOffice on
//! 19 points — 16 generated combos (Cambria R at 8/11/16/24/36 pt,
//! Cambria B at 11/16, Calibri R at 8/11/16/24/36, Calibri B at
//! 11/16, Calibri I at 11/16) plus 3 reference strokes (f-02 at 11
//! and 12 pt, Cambria; com-01 at 11 pt, Cambria Bold) — and the law
//! below fits all of them:
//!
//! - thickness = ceil to 0.1 pt of `post.thick * size / upem`
//! - offset (from the baseline, negative) = -(round to 0.1 pt of
//!   ceil0.1(|post.pos| * size / upem) + thick * size / upem / 2)
//!
//! The post header fields are valid in every version of the table,
//! including 3.0 (I-04 amendment).
//!
//! RED stage: compile-time (`underline_geometry`, `UnderlineGeometry`).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    render, underline_geometry,
};

use support::{FaceSpec, face_bytes, glyph_id, to_unicode, widths};

/// One frozen point: (upem, thick, pos, size, expected thickness,
/// expected offset). Every row is a measured stroke, never a
/// prediction.
#[rustfmt::skip]
const FROZEN: [(u16, i16, i16, f64, f64, f64); 19] = [
    // sonda probe_underline_law.py, Cambria Regular (116, -125)
    (2048, 116, -125, 8.0, 0.5, -0.7),
    (2048, 116, -125, 11.0, 0.7, -1.0),
    (2048, 116, -125, 16.0, 1.0, -1.5),
    (2048, 116, -125, 24.0, 1.4, -2.2),
    (2048, 116, -125, 36.0, 2.1, -3.2),
    // sonda, Cambria Bold (156, -105)
    (2048, 156, -105, 11.0, 0.9, -1.0),
    (2048, 156, -105, 16.0, 1.3, -1.5),
    // sonda, Calibri Regular/Bold/Italic (134, -232)
    (2048, 134, -232, 8.0, 0.6, -1.3),
    (2048, 134, -232, 11.0, 0.8, -1.7),
    (2048, 134, -232, 16.0, 1.1, -2.4),
    (2048, 134, -232, 24.0, 1.6, -3.6),
    (2048, 134, -232, 36.0, 2.4, -5.3),
    (2048, 134, -232, 11.0, 0.8, -1.7),
    (2048, 134, -232, 16.0, 1.1, -2.4),
    (2048, 134, -232, 11.0, 0.8, -1.7),
    (2048, 134, -232, 16.0, 1.1, -2.4),
    // refs: f-02 (Cambria) at 11 and 12 pt
    (2048, 116, -125, 11.0, 0.7, -1.0),
    (2048, 116, -125, 12.0, 0.7, -1.1),
    // ref: synthetic/com-01 (Cambria Bold) at 11 pt
    (2048, 156, -105, 11.0, 0.9, -1.0),
];

fn law_font(upem: u16, position: i16, thickness: i16) -> RenderFont {
    let spec = FaceSpec::new()
        .with_units_per_em(upem)
        .with_post(position, thickness)
        .with_glyph('H', 330);
    RenderFont {
        name: "LawFace".to_string(),
        bytes: face_bytes(&spec),
        face_index: 0,
        units_per_em: spec.units_per_em,
        underline: pdf_out::PostUnderline {
            position_units: position,
            thickness_units: thickness,
        },
        win: pdf_out::WinBox {
            ascent_units: spec.win.0,
            descent_units: spec.win.1,
        },
        to_unicode: to_unicode(&spec),
        widths: widths(&spec),
        synthetic: Default::default(),
    }
}

#[test]
fn the_law_reproduces_all_nineteen_frozen_points() {
    for (upem, thick, pos, size, want_thickness, want_offset) in FROZEN {
        let font = law_font(upem, pos, thick);
        let geometry = underline_geometry(&font, size);
        assert!(
            (geometry.thickness_pt - want_thickness).abs() < 1e-9,
            "thickness at {size} pt (thick {thick}, upem {upem}): got {}, want {want_thickness}",
            geometry.thickness_pt
        );
        assert!(
            (geometry.offset_pt - want_offset).abs() < 1e-9,
            "offset at {size} pt (pos {pos}, thick {thick}, upem {upem}): got {}, want {want_offset}",
            geometry.offset_pt
        );
    }
}

/// A document with one underlined run of 'H' (advance 3.63 pt) and
/// 'i' (advance 2.42 pt) at 11 pt on a Cambria-law face, x = 72 pt,
/// baseline 100 pt from the top of an A4 page.
fn underlined_document(underline: bool) -> RenderDocument {
    let spec = FaceSpec::new()
        .with_units_per_em(2048)
        .with_post(-125, 116)
        .with_glyph('H', 676)
        .with_glyph('i', 451);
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
                baseline_tw: Twips::new(2000),
                images: Vec::new(),
                runs: vec![PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(1440),
                    color: Color {
                        r: 0.0,
                        g: 0.0,
                        b: 0.0,
                    },
                    underline,
                    highlight: None,
                    baseline_offset_tw: Twips::new(0),
                    glyphs: vec![
                        PlacedGlyph {
                            id: glyph_id(&spec, 'H'),
                            advance_pt: 3.63,
                            x_offset_pt: 0.0,
                        },
                        PlacedGlyph {
                            id: glyph_id(&spec, 'i'),
                            advance_pt: 2.42,
                            x_offset_pt: 0.0,
                        },
                    ],

                    spans: Vec::new(),
                    revision: None,
                    text_scale: 1.0,
                }],
                checkboxes: Vec::new(),
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: vec![RenderFont {
            name: "LawFace".to_string(),
            bytes: face_bytes(&spec),
            face_index: 0,
            units_per_em: spec.units_per_em,
            underline: pdf_out::PostUnderline {
                position_units: -125,
                thickness_units: 116,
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

#[test]
fn an_underlined_run_draws_one_stroke_at_the_law_geometry() {
    // Law at 11 pt on (116, -125, 2048): thickness 0.7, offset -1.0.
    // The stroke spans the run extent (6.05 pt from x = 72) at
    // trunc3(841.889763 - 100 - 1.0) = 740.889 (T22h residue).
    let bytes = render(&underlined_document(true)).expect("render must succeed");
    let content = support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    let strokes = support::strokes(&content);
    assert_eq!(strokes.len(), 1, "exactly one underline stroke");
    let stroke = &strokes[0];
    assert!((stroke.width - 0.7).abs() < 1e-9, "law thickness");
    assert_eq!(stroke.points.len(), 2, "a single line");
    assert!((stroke.points[0].0 - 72.0).abs() < 1e-6, "run start");
    assert!((stroke.points[1].0 - 78.05).abs() < 1e-6, "run extent");
    assert!(
        (stroke.points[0].1 - 740.889).abs() < 1e-6 && (stroke.points[1].1 - 740.889).abs() < 1e-6,
        "one tenth below the baseline, trunc3 residue: {stroke:?}"
    );
}

#[test]
fn the_underline_and_the_highlight_turn_with_the_line() {
    // `sonda548.py`: below the text is right of a line that runs up and
    // left of one that runs down.
    let turned = |downward: bool| {
        let mut document = underlined_document(true);
        let line = &mut document.pages[0].lines[0];
        (line.rotated, line.downward) = (true, downward);
        line.runs[0].highlight = Some(Color {
            r: 1.0,
            g: 1.0,
            b: 0.0,
        });
        let bytes = render(&document).expect("render must succeed");
        let content = support::Emitted::new(bytes).content_streams()[0].clone();
        let points = support::strokes(&content)[0].points.clone();
        let fill = String::from_utf8_lossy(&content)
            .lines()
            .find(|line| line.ends_with(" re"))
            .expect("the highlight is drawn")
            .split(' ')
            .take(4)
            .map(|number| number.parse::<f64>().expect("a number"))
            .collect::<Vec<_>>();
        (points, fill)
    };
    let near = |a: f64, b: f64| (a - b).abs() < 0.01;
    let start = 741.889;
    let (up, fill) = turned(false);
    assert!(near(up[0].0, 73.0) && near(up[1].0, 73.0), "{up:?}");
    assert!(
        near(up[0].1, start) && near(up[1].1, start + 6.05),
        "{up:?}"
    );
    assert!(near(fill[1], start) && near(fill[3], 6.05), "{fill:?}");
    let (down, fill) = turned(true);
    assert!(near(down[0].0, 71.0) && near(down[1].0, 71.0), "{down:?}");
    assert!(near(down[1].1, start - 6.05), "{down:?}");
    assert!(
        near(fill[1], start - 6.05) && near(fill[3], 6.05),
        "{fill:?}"
    );
}

#[test]
fn a_plain_run_draws_no_stroke() {
    let bytes = render(&underlined_document(false)).expect("render must succeed");
    let content = support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    assert!(
        support::strokes(&content).is_empty(),
        "no underline flag, no stroke"
    );
}

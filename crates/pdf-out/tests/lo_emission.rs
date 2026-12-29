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

//! L1 tests of the mark emission law (task T22g, I-07 amendment,
//! ratifica differita): a zero-advance combining mark renders at
//! the pen plus its x offset, without moving the pen.
//!
//! Law (verbale `TMP\t22\fix3\verbale-t22g-passo0.md`, section 12;
//! expectation `TMP\t22\fix3\lo-expectations.txt` PDF-1): within a
//! run the renderer accumulates `x = round4(x + advance_pt)` and
//! emits one `Tm` per glyph; a mark glyph carries
//! `x_offset_pt != 0` and advance 0, so its `Tm` sits at
//! `round4(x + x_offset_pt)` while `x` stays - the re-anchored
//! next run then emits from its own origin.
//!
//! RED stage: compile-time (`PlacedGlyph::x_offset_pt`).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    render,
};

use support::{FaceSpec, face_bytes, glyph_id, text_shows, to_unicode, widths};

/// The fixture face: 'H' advances 511 units, 'm' is the
/// zero-advance mark, 'x' advances 500.
fn mark_face() -> FaceSpec {
    FaceSpec::new()
        .with_units_per_em(1000)
        .with_glyph('H', 511)
        .with_glyph('m', 0)
        .with_glyph('x', 500)
}

fn probe_font(spec: &FaceSpec) -> RenderFont {
    RenderFont {
        name: "ProbeFace".to_string(),
        bytes: face_bytes(spec),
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
        to_unicode: to_unicode(spec),
        widths: widths(spec),
        synthetic: Default::default(),
    }
}

fn probe_metadata() -> Metadata {
    Metadata {
        title: None,
        author: None,
        subject: None,
        producer: "MantoFlashPdf test".to_string(),
    }
}

/// One A4 page, one line at baseline 2000 tw: a run whose base is
/// followed by a mark (advancing 5.621, the mark offset -1.034),
/// then a re-anchored run at 1549 tw.
fn mark_document() -> RenderDocument {
    let spec = mark_face();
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
                runs: vec![
                    PlacedRun {
                        font: 0,
                        size_pt: 11.0,
                        x_tw: Twips::new(1442),
                        color: Color::default(),
                        underline: false,
                        highlight: None,
                        baseline_offset_tw: Twips::new(0),
                        glyphs: vec![
                            PlacedGlyph {
                                id: glyph_id(&spec, 'H'),
                                advance_pt: 5.621,
                                x_offset_pt: 0.0,
                            },
                            PlacedGlyph {
                                id: glyph_id(&spec, 'm'),
                                advance_pt: 0.0,
                                x_offset_pt: -1.034,
                            },
                        ],

                        spans: Vec::new(),
                        revision: None,
                        text_scale: 1.0,
                    },
                    PlacedRun {
                        font: 0,
                        size_pt: 11.0,
                        x_tw: Twips::new(1549),
                        color: Color::default(),
                        underline: false,
                        highlight: None,
                        baseline_offset_tw: Twips::new(0),
                        glyphs: vec![PlacedGlyph {
                            id: glyph_id(&spec, 'x'),
                            advance_pt: 5.5,
                            x_offset_pt: 0.0,
                        }],

                        spans: Vec::new(),
                        revision: None,
                        text_scale: 1.0,
                    },
                ],
                checkboxes: Vec::new(),
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: vec![probe_font(&spec)],
        metadata: probe_metadata(),
    }
}

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn marks_emit_at_the_pen_plus_their_offset() {
    // PDF-1: the base Tm sits at 72.1 (1442 tw) and its advance
    // 5.621 moves the pen to 77.721; the mark Tm sits at
    // round4(77.721 - 1.034) = 76.687 while the pen stays; the
    // re-anchored run emits at round4(1549/20) = 77.45.
    let bytes = render(&mark_document()).expect("the fixture renders");
    let content = support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    let shows = text_shows(&content);
    assert_eq!(shows.len(), 3, "three glyphs shown, got {shows:?}");
    let xs: Vec<f64> = shows.iter().map(|show| show.x).collect();
    assert!(
        approx(xs[0], 72.1),
        "the base starts at the run origin, got {}",
        xs[0]
    );
    assert!(
        approx(xs[1], 76.687),
        "the mark emits at the pen plus its offset, got {}",
        xs[1]
    );
    assert!(
        approx(xs[2], 77.45),
        "the next run re-anchors at its own origin, got {}",
        xs[2]
    );
    for show in &shows {
        assert!(
            approx(show.y, 741.889),
            "every glyph sits on the line baseline (T22h trunc3 \
             residue: trunc3(841.889763 - 100)), got {}",
            show.y
        );
    }
}

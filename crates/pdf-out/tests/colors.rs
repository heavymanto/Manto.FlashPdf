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

//! L1 tests of the color channel of the emission (task T12b): every
//! color component must survive a consumer that parses the emitted
//! decimal, multiplies by 255 and floors. Rounding to nearest at
//! four decimals undershoots (0x5D -> 0.3647 -> 92.9985 -> 92), so a
//! floor consumer reads the neighboring byte of the source color.
//!
//! The law is checked in consumer semantics: the naive reader parses
//! the emitted decimal into an `f64` exactly like any PDF consumer,
//! so the assertion covers the whole serialization path including
//! the `f32` handoff to the PDF writer.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    render,
};

use support::{FaceSpec, face_bytes, glyph_id, strokes, text_shows, to_unicode, widths};

/// The palette under test: the theme colors of the corpus (the
/// reported off-by-one pair first), black, and the components that
/// are exact four-decimal fractions (153/51/102 -> 0.6/0.2/0.4).
const PALETTE: &[(u8, u8, u8)] = &[
    (0x17, 0x36, 0x5D), // theme text2: 0x5D undershoots with round-to-nearest
    (0x4F, 0x81, 0xBD), // theme accent1: 0x4F undershoots
    (0x36, 0x5F, 0x91), // 0x5F undershoots
    (0x24, 0x3F, 0x60),
    (0xC0, 0x50, 0x4D), // 0xC0 and 0x50 undershoot
    (0x00, 0x00, 0x00), // black, the default
    (0x99, 0x33, 0x66), // exact 4-decimal components: the boundary case
];

/// The face of the color fixtures: 'H' advances 330 units at 1000
/// units per em.
fn color_face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// A one-page A4 document with one run of one glyph per palette
/// color, one line each, in palette order.
fn palette_document(underline: bool) -> RenderDocument {
    let spec = color_face();
    let lines = PALETTE
        .iter()
        .enumerate()
        .map(|(index, &(r, g, b))| RenderLine {
            rotated: false,
            downward: false,
            math: Vec::new(),
            baseline_tw: Twips::new(2000 + 240 * index as i32),
            images: Vec::new(),
            runs: vec![PlacedRun {
                font: 0,
                size_pt: 11.0,
                x_tw: Twips::new(1440),
                color: Color {
                    r: f64::from(r) / 255.0,
                    g: f64::from(g) / 255.0,
                    b: f64::from(b) / 255.0,
                },
                underline,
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
            checkboxes: Vec::new(),
        })
        .collect();
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            frame: None,
            anchored_images: Vec::new(),
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines,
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

/// The consumer law for one component: parsed from the emitted
/// decimal, multiplied by 255, both a floor and a nearest consumer
/// must read the source byte back.
fn assert_component(channel: &str, emitted: f64, byte: u8) {
    let scaled = emitted * 255.0;
    let expected = f64::from(byte);
    assert_eq!(
        scaled.floor(),
        expected,
        "channel {channel}: a floor consumer reads {} from the emitted decimal {emitted}, expected byte {byte}",
        scaled.floor()
    );
    assert_eq!(
        scaled.round(),
        expected,
        "channel {channel}: a nearest consumer reads {} from the emitted decimal {emitted}, expected byte {byte}",
        scaled.round()
    );
}

/// Every text-show of the single content stream, in emission order.
fn fill_shows(document: &RenderDocument) -> Vec<support::TextShow> {
    let bytes = render(document).expect("render must succeed");
    let emitted = support::Emitted::new(bytes);
    let mut shows = Vec::new();
    for stream in emitted.content_streams() {
        shows.extend(text_shows(&stream));
    }
    shows
}

#[test]
fn fill_components_survive_floor_and_nearest_consumers() {
    let shows = fill_shows(&palette_document(false));
    assert_eq!(
        shows.len(),
        PALETTE.len(),
        "one text show per palette color, got {:?}",
        shows.iter().map(|s| s.fill).collect::<Vec<_>>()
    );
    for (show, &(r, g, b)) in shows.iter().zip(PALETTE.iter()) {
        assert_component("r", show.fill.0, r);
        assert_component("g", show.fill.1, g);
        assert_component("b", show.fill.2, b);
    }
}

#[test]
fn underline_stroke_components_survive_floor_and_nearest_consumers() {
    let bytes = render(&palette_document(true)).expect("render must succeed");
    let emitted = support::Emitted::new(bytes);
    let strokes: Vec<_> = emitted
        .content_streams()
        .iter()
        .flat_map(|stream| strokes(stream))
        .collect();
    assert_eq!(
        strokes.len(),
        PALETTE.len(),
        "one underline stroke per palette color"
    );
    for (stroke, &(r, g, b)) in strokes.iter().zip(PALETTE.iter()) {
        assert_component("r", stroke.color.0, r);
        assert_component("g", stroke.color.1, g);
        assert_component("b", stroke.color.2, b);
    }
}

#[test]
fn color_emission_respects_the_r06_four_decimal_law() {
    let bytes = render(&palette_document(true)).expect("render must succeed");
    let emitted = support::Emitted::new(bytes.clone());
    let skip = emitted.binary_stream_ranges();
    let seen = support::count_decimals_and_check_law(&bytes, &skip);
    assert!(seen > 0, "the scanner must have seen decimal numbers");
}

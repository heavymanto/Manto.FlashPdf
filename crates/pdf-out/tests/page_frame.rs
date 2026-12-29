// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! L1 tests of the page-frame emission (h24, law L-PGBORDERS, I-07
//! amendment): the strokes of `RenderPageFrame` paint after the
//! text objects like the pBdr rules - one stroke per frame side,
//! the line width equal to the thickness, the color under the
//! T12b floor-safe law. A colorless side strokes the Word black.
//!
//! The y operands follow the T22h law: the mm100 round-trip of an
//! A4 height (16838 tw = 841.9 pt) leaves a residue of
//! -0.010237 pt, so a centerline 25.5 pt from the page top lands
//! at trunc3(841.9 - 25.5 - 0.010237) = 816.389 in stream space -
//! the same coordinate the LO golden master emits for its top
//! border (probe page24, raw stream `24 816.389 m`).

mod support;

use mantoconvert_units::Twips;
use pdf_out::render;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderFrameStroke,
    RenderLine, RenderPage, RenderPageFrame,
};
use support::{FaceSpec, face_bytes, glyph_id, strokes, to_unicode, widths};

/// The probe face: 'H' advances 330 units at 1000 units per em.
fn face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// One A4 page with a single 'H' line and the given frame.
fn document(frame: RenderPageFrame) -> RenderDocument {
    let spec = face();
    RenderDocument {
        pages: vec![RenderPage {
            textboxes: Vec::new(),
            freeforms: Vec::new(),
            change_bars: Vec::new(),
            anchored_images: Vec::new(),
            frame: Some(frame),
            width_tw: Twips::new(11906),
            height_tw: Twips::new(16838),
            lines: vec![RenderLine {
                rotated: false,
                downward: false,
                math: Vec::new(),
                baseline_tw: Twips::new(896),
                images: Vec::new(),
                runs: vec![PlacedRun {
                    font: 0,
                    size_pt: 11.0,
                    x_tw: Twips::new(720),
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

/// One frame stroke, centerline coordinates in twips from the
/// page top-left (y downward), thickness in twips.
fn side(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    thickness: i32,
    color: Option<Color>,
) -> RenderFrameStroke {
    RenderFrameStroke {
        x0_tw: Twips::new(x0),
        y0_tw: Twips::new(y0),
        x1_tw: Twips::new(x1),
        y1_tw: Twips::new(y1),
        thickness_tw: Twips::new(thickness),
        color,
    }
}

fn accent() -> Option<Color> {
    Some(Color {
        r: f64::from(0x92) / 255.0,
        g: f64::from(0xD0) / 255.0,
        b: f64::from(0x50) / 255.0,
    })
}

/// The strokes of the single content stream, in emission order.
fn page_strokes(document: &RenderDocument) -> Vec<support::Stroke> {
    let bytes = render(document).expect("render must succeed");
    let emitted = support::Emitted::new(bytes);
    emitted
        .content_streams()
        .iter()
        .flat_map(|stream| strokes(stream))
        .collect()
}

/// The consumer law of T12b for one component: a floor and a
/// nearest consumer must read the source byte back.
fn assert_component(channel: &str, emitted: f64, byte: u8) {
    let scaled = emitted * 255.0;
    assert_eq!(
        scaled.floor(),
        f64::from(byte),
        "channel {channel}: a floor consumer reads {} from {emitted}, expected byte {byte}",
        scaled.floor()
    );
    assert_eq!(
        scaled.round(),
        f64::from(byte),
        "channel {channel}: a nearest consumer reads {} from {emitted}, expected byte {byte}",
        scaled.round()
    );
}

#[test]
fn frame_sides_paint_as_strokes_after_the_text() {
    // The page-offset carrier geometry (sz=24, space=24): the top
    // centerline sits 510 tw (25.5 pt) from the page top spanning
    // 480..11426 tw; the left centerline sits 510 tw from the
    // page left spanning 480..16358 tw. The stream y operands
    // flip with the T22h residue: 816.389 and 817.889/23.989.
    let frame = RenderPageFrame {
        strokes: vec![
            side(480, 510, 11426, 510, 60, accent()),
            side(510, 480, 510, 16358, 60, accent()),
        ],
    };
    let strokes = page_strokes(&document(frame));
    assert_eq!(strokes.len(), 2, "one stroke per frame side");
    assert_eq!(strokes[0].width, 3.0, "sz=24 is a 3 pt pen");
    assert_eq!(
        strokes[0].points,
        vec![(24.0, 816.389), (571.3, 816.389)],
        "the horizontal side spans the frame extents at the centerline"
    );
    assert_eq!(strokes[1].width, 3.0);
    assert_eq!(
        strokes[1].points,
        vec![(25.5, 817.889), (25.5, 23.989)],
        "the vertical side spans outer edge to outer edge, y flipped"
    );
    for stroke in &strokes {
        assert_component("r", stroke.color.0, 0x92);
        assert_component("g", stroke.color.1, 0xD0);
        assert_component("b", stroke.color.2, 0x50);
    }
}

#[test]
fn colorless_frame_side_strokes_black() {
    // The Word default of a colorless border is black - the same
    // default as the pBdr rules (the shadow bands ride it).
    let frame = RenderPageFrame {
        strokes: vec![side(11396, 540, 11396, 16298, 60, None)],
    };
    let strokes = page_strokes(&document(frame));
    assert_eq!(strokes.len(), 1);
    assert_component("r", strokes[0].color.0, 0x00);
    assert_component("g", strokes[0].color.1, 0x00);
    assert_component("b", strokes[0].color.2, 0x00);
}

#[test]
fn no_frame_paints_nothing() {
    // A page without a frame emits no frame strokes - the pre-law
    // document, byte for byte.
    let mut doc = document(RenderPageFrame {
        strokes: Vec::new(),
    });
    doc.pages[0].frame = None;
    let strokes = page_strokes(&doc);
    assert!(
        strokes.is_empty(),
        "no frame means no strokes beyond the text"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only, as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the L-SRCRECT emission (G3, law 4 of
//! `TMP\g3\diag-c2\verbale.md`; the LibreOffice content stream of
//! the L2-038 carrier, read black-box with pypdf - no source read):
//! a cropped image draws the WHOLE source in the enlarged frame
//! `extent / (1 - crop%)` CLIPPED to the extent box, the reference
//! emission
//! `q 57 269.35 407.25 171.8 re W* n q 446 0 0 248.9 57 226.35 cm
//! /Im20 Do Q` - the visible region is the declared extent, the
//! cropped bands never ink (they may run off the page).
//!
//! RED stage: compile-time - the `ImageCrop` type and the `crop`
//! field of `RenderImage` do not exist yet.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, ImageCrop, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderImage,
    RenderImagePixels, RenderImageXObject, RenderLine, RenderPage, render,
};

use support::{Emitted, FaceSpec, face_bytes, glyph_id, to_unicode, widths};

/// The probe face: 'H' advances 330 units at 1000 units per em (the
/// `images.rs` fixture - one text line keeps the content stream
/// recognizable as such).
fn face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// The passthrough IDAT payload: arbitrary bytes, opaque to the
/// renderer (the law copies them verbatim; nothing here parses PNG).
fn idat() -> Vec<u8> {
    (0..40u8).collect()
}

/// One image line at baseline 896 (44.8 pt) carrying `crop`: the
/// visible box is 4000 x 2000 tw (200 x 100 pt) at x 2000 tw.
fn image_line(crop: Option<ImageCrop>) -> RenderLine {
    RenderLine {
        rotated: false,
        downward: false,
        math: Vec::new(),
        baseline_tw: Twips::new(896),
        runs: Vec::new(),
        images: vec![RenderImage {
            floating: false,
            behind_doc: false,
            y_tw: Twips::new(0),
            image: 0,
            x_tw: Twips::new(2000),
            width_tw: Twips::new(4000),
            height_tw: Twips::new(2000),
            crop,
        }],
        checkboxes: Vec::new(),
    }
}

/// One text line with a single 'H' run at 11 pt.
fn text_line(baseline: i32) -> RenderLine {
    let spec = face();
    RenderLine {
        rotated: false,
        downward: false,
        math: Vec::new(),
        baseline_tw: Twips::new(baseline),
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
        images: Vec::new(),
        checkboxes: Vec::new(),
    }
}

/// One A4 page with the given lines.
fn page(lines: Vec<RenderLine>) -> RenderPage {
    RenderPage {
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
    }
}

/// A one-font document with the given pages and image table.
fn document(pages: Vec<RenderPage>) -> RenderDocument {
    let spec = face();
    RenderDocument {
        pages,
        images: vec![RenderImageXObject {
            width_px: 2,
            height_px: 1,
            pixels: RenderImagePixels::PassthroughIdat(idat()),
        }],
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

/// The `cm` matrices of a content stream (the `images.rs` local:
/// tokens are whitespace-separated; a `cm` operator consumes the
/// six numbers before it).
fn cm_matrices(stream: &[u8]) -> Vec<[f64; 6]> {
    let text = String::from_utf8_lossy(stream);
    let mut pending: Vec<f64> = Vec::new();
    let mut matrices = Vec::new();
    for token in text.split_whitespace() {
        if token == "cm" {
            if pending.len() >= 6 {
                let matrix: [f64; 6] = pending[pending.len() - 6..].try_into().unwrap();
                matrices.push(matrix);
            }
            pending.clear();
        } else if let Ok(value) = token.parse::<f64>() {
            pending.push(value);
        } else {
            pending.clear();
        }
    }
    matrices
}

/// The clip rects of a content stream: the four numbers of every
/// `x y w h re W* n` sequence (the L-SRCRECT clip; a fill `re`
/// never follows with `W*`).
fn clip_rects(stream: &[u8]) -> Vec<[f64; 4]> {
    let text = String::from_utf8_lossy(stream);
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut pending: Vec<f64> = Vec::new();
    let mut rects = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        if token == &"re" && tokens.get(index + 1) == Some(&"W*") && pending.len() >= 4 {
            let rect: [f64; 4] = pending[pending.len() - 4..].try_into().unwrap();
            rects.push(rect);
            pending.clear();
        } else if let Ok(value) = token.parse::<f64>() {
            pending.push(value);
        } else {
            pending.clear();
        }
    }
    rects
}

#[test]
fn a_cropped_image_draws_the_full_frame_inside_an_extent_clip() {
    // The visible box: 200 x 100 pt at x 100, its bottom on the
    // 44.8 pt baseline -> the clip rect y = trunc3(797.1 -
    // 0.0102...) = 797.089 (the T22h residue, the `images.rs` pin).
    // The crop extends the drawn frame 50 pt above, 100 pt right
    // and 25 pt below the visible box: the cm carries the FULL
    // frame (300 x 175 pt at x 100, y trunc3(772.1 - 0.0102...) =
    // 772.089), the clip keeps the extent - the LibreOffice
    // emission shape.
    let doc = document(vec![page(vec![
        image_line(Some(ImageCrop {
            left_tw: Twips::new(0),
            top_tw: Twips::new(1000),
            right_tw: Twips::new(2000),
            bottom_tw: Twips::new(500),
        })),
        text_line(3061),
    ])]);
    let bytes = render(&doc).expect("render succeeds");
    let streams = Emitted::new(bytes).content_streams();
    assert_eq!(streams.len(), 1);
    assert_eq!(
        clip_rects(&streams[0]),
        vec![[100.0, 797.089, 200.0, 100.0]],
        "the clip is the extent box, bottom on the baseline"
    );
    assert_eq!(
        cm_matrices(&streams[0]),
        vec![[300.0, 0.0, 0.0, 175.0, 100.0, 772.089]],
        "the transform is the full frame around the visible region"
    );
}

#[test]
fn the_clip_path_is_terminated_before_the_image_draws() {
    // Errata L-SRCRECT (`TMP\g3\diag-c3\verbale.md` §1): a clip
    // `W`/`W*` only becomes effective when the path ENDS - the `n`
    // operator or a painting op. Emitted without the terminator the
    // clip does not engage: poppler and mupdf ignore it and the
    // cropped frame - whose `cm` scales it over the whole page -
    // paints above the page text (L5-197: the text stays in the
    // channel but the raster shows 11898 vs 42141 ink px). The
    // reference emission closes the path: `re W* n`.
    let doc = document(vec![page(vec![
        image_line(Some(ImageCrop {
            left_tw: Twips::new(0),
            top_tw: Twips::new(1000),
            right_tw: Twips::new(2000),
            bottom_tw: Twips::new(500),
        })),
        text_line(3061),
    ])]);
    let bytes = render(&doc).expect("render succeeds");
    let streams = Emitted::new(bytes).content_streams();
    assert_eq!(streams.len(), 1);
    let stream = String::from_utf8_lossy(&streams[0]);
    let tokens: Vec<&str> = stream.split_whitespace().collect();
    let terminated: Vec<bool> = tokens
        .iter()
        .enumerate()
        .filter(|(_, token)| **token == "W" || **token == "W*")
        .map(|(index, _)| tokens.get(index + 1) == Some(&"n"))
        .collect();
    assert_eq!(
        terminated,
        vec![true],
        "the clip operator is terminated by `n` before the image draws"
    );
}

#[test]
fn an_uncropped_image_keeps_the_plain_emission() {
    // The zero variant of the law: without a crop there is NO clip
    // operator in the stream and the cm is the plain extent - the
    // T19 emission, byte-identical to the pre-law output (the
    // certified corpus is immune by construction, census
    // `TMP\g3\srcrect\census_srcrect.py`: 0/128).
    let doc = document(vec![page(vec![image_line(None), text_line(3061)])]);
    let bytes = render(&doc).expect("render succeeds");
    let streams = Emitted::new(bytes).content_streams();
    assert_eq!(streams.len(), 1);
    assert!(
        !String::from_utf8_lossy(&streams[0]).contains("W*"),
        "no clip operator without a crop"
    );
    assert_eq!(
        cm_matrices(&streams[0]),
        vec![[200.0, 0.0, 0.0, 100.0, 100.0, 797.089]],
        "the plain extent transform"
    );
}

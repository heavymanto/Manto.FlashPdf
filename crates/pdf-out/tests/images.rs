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

//! L1 tests of the image XObject emission (task T19, campaign «50
//! uguali», cause C4; I-07 amendment, ratifica differita alla
//! chiusura campagna): the composition's interned PNG becomes one
//! PDF image XObject - the IDAT chunks concatenated verbatim as a
//! `/FlateDecode` stream with the PNG predictors, zero new
//! dependencies - and every placed image paints as
//! `q w 0 0 h x y cm /ImN Do Q`, the image bottom on the baseline,
//! outside the text objects. The reference re-encodes the stream
//! instead (pixel-identical output, declared difference).
//!
//! RED stage: compile-time - `RenderImage`/`RenderImageXObject` and
//! the `images` fields of the I-07 amendment do not exist yet.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PdfOutError, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderImage,
    RenderImagePixels, RenderImageXObject, RenderLine, RenderPage, merge, render,
};

use support::{Emitted, FaceSpec, face_bytes, glyph_id, to_unicode, widths};

/// The probe face: 'H' advances 330 units at 1000 units per em (the
/// rules.rs fixture - one text line keeps the content streams
/// recognizable as such).
fn face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// The passthrough IDAT payload: arbitrary bytes, opaque to the
/// renderer (the law copies them verbatim; nothing here parses PNG).
fn idat() -> Vec<u8> {
    (0..40u8).collect()
}

/// One image line at baseline 896 (44.8 pt): `image` indexes the
/// document table, the geometry in twips.
fn image_line(image: usize, x: i32, width: i32, height: i32) -> RenderLine {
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
            image,
            x_tw: Twips::new(x),
            width_tw: Twips::new(width),
            height_tw: Twips::new(height),
            crop: None,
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
fn document(pages: Vec<RenderPage>, images: Vec<RenderImageXObject>) -> RenderDocument {
    let spec = face();
    RenderDocument {
        pages,
        images,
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

/// How many times `needle` occurs in `bytes`.
fn count(bytes: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() || bytes.len() < needle.len() {
        return 0;
    }
    bytes.windows(needle.len()).filter(|w| *w == needle).count()
}

/// The `cm` matrices of a content stream (local: the shared reader
/// has no `cm` interpreter). Tokens are whitespace-separated; a
/// `cm` operator consumes the six numbers before it.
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

/// How many times the XObject `name` is drawn (`/ImN Do`).
fn count_do(stream: &[u8], name: &[u8]) -> usize {
    let mut needle = Vec::with_capacity(name.len() + 3);
    needle.extend_from_slice(name);
    needle.extend_from_slice(b" Do");
    count(stream, &needle)
}

/// Whether `needle` first occurs after the closing `ET` of the text
/// objects (XObjects paint outside BT/ET, like the path operators).
fn after_et(stream: &[u8], needle: &[u8]) -> bool {
    let et = stream.windows(2).position(|w| w == b"ET");
    let at = stream.windows(needle.len()).position(|w| w == needle);
    matches!((et, at), (Some(et), Some(at)) if at > et)
}

#[test]
fn the_image_xobject_is_a_verbatim_idat_passthrough() {
    // The campaign figure: 3000 x 1500 tw at x 4453, baseline 896,
    // on an A4 page (841.9 pt tall) - the bottom sits on the
    // baseline: y = 841.9 - 44.8 = 797.1.
    let doc = document(
        vec![page(vec![image_line(0, 4453, 3000, 1500), text_line(3061)])],
        vec![RenderImageXObject {
            width_px: 2,
            height_px: 1,
            pixels: RenderImagePixels::PassthroughIdat(idat()),
        }],
    );
    let bytes = render(&doc).expect("render succeeds");
    let emitted = Emitted::new(bytes);

    // The XObject stream dict: a 2 x 1 RGB 8-bit flate image with
    // the PNG predictors (the passthrough keeps the IDAT encoding).
    assert_eq!(emitted.numbers_after(b"/Width", 1), vec![2.0]);
    assert_eq!(emitted.numbers_after(b"/Height", 1), vec![1.0]);
    assert_eq!(emitted.numbers_after(b"/Predictor", 1), vec![15.0]);
    assert_eq!(emitted.numbers_after(b"/Colors", 1), vec![3.0]);
    assert_eq!(emitted.numbers_after(b"/Columns", 1), vec![2.0]);
    let bits = emitted.numbers_after(b"/BitsPerComponent", 1);
    assert_eq!(
        bits,
        vec![8.0, 8.0],
        "the image dict and the DecodeParms both carry the bit depth"
    );
    assert_eq!(count(&emitted.bytes, b"/DeviceRGB"), 1);
    // C3c (the content compression): the page content stream adds
    // one more FlateDecode to the file.
    assert_eq!(count(&emitted.bytes, b"/FlateDecode"), 2);

    // The stream payload is the IDAT bytes, verbatim.
    assert!(
        emitted.raw_streams().iter().any(|stream| stream == &idat()),
        "the XObject stream is the IDAT passthrough"
    );

    // The placement: q w 0 0 h x y cm /Im0 Do Q, painted after the
    // text objects. T22h: the y operand carries the trunc3 residue
    // (trunc3(797.1 - 0.0102...) = 797.089).
    let streams = emitted.content_streams();
    assert_eq!(streams.len(), 1, "one page, one content stream");
    assert_eq!(
        cm_matrices(&streams[0]),
        vec![[150.0, 0.0, 0.0, 75.0, 222.65, 797.089]],
        "the campaign geometry from the bottom, on the baseline"
    );
    assert_eq!(count_do(&streams[0], b"/Im0"), 1);
    assert!(
        after_et(&streams[0], b"/Im0 Do"),
        "the XObject paints outside the text objects"
    );
}

#[test]
fn two_pages_share_one_xobject() {
    // The same image on two pages: one XObject object, two `Do`
    // draws - the resource dedup the font table already follows.
    let doc = document(
        vec![
            page(vec![image_line(0, 720, 3000, 1500), text_line(3061)]),
            page(vec![image_line(0, 720, 3000, 1500), text_line(3061)]),
        ],
        vec![RenderImageXObject {
            width_px: 2,
            height_px: 1,
            pixels: RenderImagePixels::PassthroughIdat(idat()),
        }],
    );
    let bytes = render(&doc).expect("render succeeds");
    let emitted = Emitted::new(bytes);
    assert_eq!(
        count(&emitted.bytes, b"/DeviceRGB"),
        1,
        "the XObject object is written once"
    );
    let streams = emitted.content_streams();
    assert_eq!(streams.len(), 2);
    assert_eq!(count_do(&streams[0], b"/Im0"), 1);
    assert_eq!(count_do(&streams[1], b"/Im0"), 1);
}

#[test]
fn a_dangling_image_index_is_a_typed_error() {
    // Index 3 into a one-entry table: a typed error, never a panic.
    let doc = document(
        vec![page(vec![image_line(3, 4453, 3000, 1500), text_line(3061)])],
        vec![RenderImageXObject {
            width_px: 2,
            height_px: 1,
            pixels: RenderImagePixels::PassthroughIdat(idat()),
        }],
    );
    let error = render(&doc).expect_err("a dangling image index does not render");
    assert!(
        matches!(error, PdfOutError::InvalidDocument(_)),
        "typed error, got {error:?}"
    );
}

// --- T28e: the split-planes SMask emission ------------------------------------

/// The zlib-inflated payload of a stream, `None` when the stream is
/// not a zlib one (the content streams are not compressed: only the
/// T28e image streams are).
fn inflated(stream: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    match flate2::read::ZlibDecoder::new(stream).read_to_end(&mut out) {
        Ok(_) => Some(out),
        Err(_) => None,
    }
}

/// One 2 x 1 RGBA split-planes XObject: raw RGB rows and a partial
/// alpha plane.
fn split_image(rgb: Vec<u8>, alpha: Option<Vec<u8>>) -> RenderImageXObject {
    RenderImageXObject {
        width_px: 2,
        height_px: 1,
        pixels: RenderImagePixels::SplitPlanes { rgb, alpha },
    }
}

#[test]
fn split_planes_image_emits_an_smask_xobject() {
    // T28e L3: an RGBA image renders as a DeviceRGB XObject plus a
    // DeviceGray /SMask of the same dimensions, both FlateDecode of
    // the RAW planes (no predictors - our own streams; the reference
    // re-encodes DCT instead: declared difference).
    let doc = document(
        vec![page(vec![image_line(0, 4453, 3000, 1500), text_line(3061)])],
        vec![split_image(vec![1, 2, 3, 4, 5, 6], Some(vec![200, 150]))],
    );
    let bytes = render(&doc).expect("render succeeds");
    let emitted = Emitted::new(bytes);

    // The dicts: two image XObjects (the RGB main and the gray
    // SMask), both flate, no predictors anywhere.
    assert_eq!(count(&emitted.bytes, b"/DeviceRGB"), 1);
    assert_eq!(count(&emitted.bytes, b"/DeviceGray"), 1);
    assert_eq!(count(&emitted.bytes, b"/SMask"), 1);
    // C3c (the content compression): the page content stream adds
    // one more FlateDecode to the file.
    assert_eq!(count(&emitted.bytes, b"/FlateDecode"), 3);
    assert_eq!(
        count(&emitted.bytes, b"/Predictor"),
        0,
        "the split planes are our own streams: no PNG predictors"
    );
    assert_eq!(emitted.numbers_after(b"/Width", 1), vec![2.0, 2.0]);
    assert_eq!(emitted.numbers_after(b"/Height", 1), vec![1.0, 1.0]);

    // The streams are the deflated planes: inflate them back.
    let streams = emitted.raw_streams();
    assert!(
        streams
            .iter()
            .any(|stream| inflated(stream).as_deref() == Some(&[1, 2, 3, 4, 5, 6][..])),
        "the main stream is the deflated RGB plane"
    );
    assert!(
        streams
            .iter()
            .any(|stream| inflated(stream).as_deref() == Some(&[200, 150][..])),
        "the SMask stream is the deflated alpha plane"
    );
}

#[test]
fn a_uniformly_opaque_split_planes_image_emits_no_smask() {
    // T28e L4: a `None` alpha (uniform 255 upstream) carries no SMask
    // at all - a plain RGB image XObject (the reference keeps one:
    // declared difference, zero visual impact).
    let doc = document(
        vec![page(vec![image_line(0, 4453, 3000, 1500), text_line(3061)])],
        vec![split_image(vec![1, 2, 3, 4, 5, 6], None)],
    );
    let bytes = render(&doc).expect("render succeeds");
    let emitted = Emitted::new(bytes);
    assert_eq!(count(&emitted.bytes, b"/SMask"), 0);
    assert_eq!(count(&emitted.bytes, b"/DeviceGray"), 0);
    assert_eq!(count(&emitted.bytes, b"/DeviceRGB"), 1);
    // C3c (the content compression): the page content stream adds
    // one more FlateDecode to the file.
    assert_eq!(count(&emitted.bytes, b"/FlateDecode"), 2);
    assert_eq!(count(&emitted.bytes, b"/Predictor"), 0);
}

#[test]
fn split_planes_emission_is_deterministic() {
    // The merge parity of the batch pins byte-determinism: the same
    // split-planes document rendered twice must be byte-identical
    // (fixed deflate level, miniz_oxide backend).
    let doc = document(
        vec![page(vec![image_line(0, 4453, 3000, 1500), text_line(3061)])],
        vec![split_image(vec![1, 2, 3, 4, 5, 6], Some(vec![200, 150]))],
    );
    let first = render(&doc).expect("render succeeds");
    let second = render(&doc).expect("render succeeds");
    assert_eq!(first, second, "the emission is byte-deterministic");
}

#[test]
fn merge_dedups_identical_xobjects_and_remaps_distinct() {
    // The font law, mirrored: an identical XObject (same bytes and
    // dimensions) dedups across documents, a distinct one survives
    // with its references remapped.
    let a = document(
        vec![page(vec![image_line(0, 720, 3000, 1500), text_line(3061)])],
        vec![RenderImageXObject {
            width_px: 2,
            height_px: 1,
            pixels: RenderImagePixels::PassthroughIdat(idat()),
        }],
    );
    let mut b = document(
        vec![page(vec![image_line(0, 720, 3000, 1500), text_line(3061)])],
        vec![
            RenderImageXObject {
                width_px: 2,
                height_px: 1,
                pixels: RenderImagePixels::PassthroughIdat(idat()),
            },
            RenderImageXObject {
                width_px: 4,
                height_px: 4,
                pixels: RenderImagePixels::PassthroughIdat(vec![9; 11]),
            },
        ],
    );
    b.pages[0].lines.push(image_line(1, 720, 1000, 1000));

    let merged = merge(&[a, b]).expect("merge succeeds");
    assert_eq!(
        merged.images.len(),
        2,
        "the identical XObject dedups, the distinct one survives"
    );
    assert_eq!(merged.pages[0].lines[0].images[0].image, 0);
    assert_eq!(
        merged.pages[1].lines[0].images[0].image, 0,
        "remapped onto the deduped entry"
    );
    assert_eq!(
        merged.pages[1].lines[2].images[0].image, 1,
        "the distinct XObject keeps its own index"
    );

    // The merged document renders with both XObjects in play.
    let bytes = render(&merged).expect("render succeeds");
    let emitted = Emitted::new(bytes);
    assert_eq!(count(&emitted.bytes, b"/DeviceRGB"), 2);
}

#[test]
fn merge_dedups_identical_split_planes_images() {
    // The font law mirrored onto the T28e variant: identical split
    // planes (same raw planes and dimensions) dedup across documents,
    // a distinct alpha survives with its references remapped.
    let a = document(
        vec![page(vec![image_line(0, 720, 3000, 1500), text_line(3061)])],
        vec![split_image(vec![1, 2, 3, 4, 5, 6], Some(vec![9, 9]))],
    );
    let mut b = document(
        vec![page(vec![image_line(0, 720, 3000, 1500), text_line(3061)])],
        vec![
            split_image(vec![1, 2, 3, 4, 5, 6], Some(vec![9, 9])),
            split_image(vec![1, 2, 3, 4, 5, 6], Some(vec![1, 2])),
        ],
    );
    b.pages[0].lines.push(image_line(1, 720, 1000, 1000));

    let merged = merge(&[a, b]).expect("merge succeeds");
    assert_eq!(
        merged.images.len(),
        2,
        "the identical split-planes image dedups, the distinct alpha survives"
    );
    assert_eq!(merged.pages[0].lines[0].images[0].image, 0);
    assert_eq!(
        merged.pages[1].lines[0].images[0].image, 0,
        "remapped onto the deduped entry"
    );
    assert_eq!(
        merged.pages[1].lines[2].images[0].image, 1,
        "the distinct alpha keeps its own index"
    );

    let bytes = render(&merged).expect("render succeeds");
    let emitted = Emitted::new(bytes);
    assert_eq!(count(&emitted.bytes, b"/SMask"), 2);
}

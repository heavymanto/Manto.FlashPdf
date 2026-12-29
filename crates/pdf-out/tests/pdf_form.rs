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

//! L1 tests of the embedded-PDF image import (T31h, laws L3/L4 of
//! the passo-0 verbale `TMP\t31\imgpdf\verbale-passo0.md`, ratifica
//! differita): a media part carrying a single-page vector PDF
//! becomes one Form XObject - the page content decoded and
//! concatenated, the `/Resources` deep-copied with the references
//! remapped (the streams keep their own filters, only `/Length` is
//! rewritten), the BBox the page MediaBox - and every placement
//! paints `q sx 0 0 sy x y cm /ImN Do Q` scaled by BBox -> drawn
//! box (the image law of T19).
//!
//! RED stage: compile-time - the `Pdf` variant of the I-07
//! amendment does not exist yet.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderImage,
    RenderImagePixels, RenderImageXObject, RenderLine, RenderPage, render,
};

use support::{Emitted, FaceSpec, face_bytes, glyph_id, to_unicode, widths};

/// One minimal single-page vector PDF, hand-rolled with a computed
/// classic xref (deterministic): a stroked rectangle and one
/// Helvetica text run, `/F1` in the page resources, MediaBox
/// `[0 0 200 100]`.
fn minimal_pdf() -> Vec<u8> {
    let stream = b"1 0 0 RG\n10 10 180 80 re S\nBT /F1 12 Tf 20 50 Td (Chart) Tj ET\n";
    let stream_text = String::from_utf8_lossy(stream)
        .trim_end_matches('\n')
        .to_string();
    let objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
            .to_string(),
        format!(
            "<< /Length {} >>\nstream\n{stream_text}\nendstream",
            stream_text.len()
        ),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{}\nendobj\n", index + 1, body));
    }
    let xref_at = pdf.len();
    pdf.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in &offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    ));
    pdf.into_bytes()
}

/// The probe face (one 'H' glyph) of the shared fixtures.
fn face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

/// One image line at baseline 896: the figure box 3000 x 1500 tw
/// at x 720 (the campaign geometry).
fn image_line(image: usize) -> RenderLine {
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
            x_tw: Twips::new(720),
            width_tw: Twips::new(3000),
            height_tw: Twips::new(1500),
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

/// One object of the emitted document, references resolved.
fn deref<'a>(doc: &'a lopdf::Document, object: &'a lopdf::Object) -> &'a lopdf::Object {
    match object {
        lopdf::Object::Reference(id) => doc.objects.get(id).expect("the referenced object"),
        other => other,
    }
}

/// The numeric value of an object (Integer or Real).
fn num(object: &lopdf::Object) -> Option<f64> {
    match object {
        lopdf::Object::Integer(i) => Some(*i as f64),
        lopdf::Object::Real(r) => Some(f64::from(*r)),
        _ => None,
    }
}

/// The dictionary of an object, references resolved.
fn dict_of<'a>(doc: &'a lopdf::Document, object: &'a lopdf::Object) -> &'a lopdf::Dictionary {
    match deref(doc, object) {
        lopdf::Object::Dictionary(dict) => dict,
        other => panic!("expected a dictionary, got {other:?}"),
    }
}

/// The first form XObject of the emitted document, parsed back
/// with lopdf: `(the form dict, the content - inflated when the
/// stream is deflated)`.
fn first_form(bytes: &[u8]) -> (lopdf::Dictionary, Vec<u8>) {
    use std::io::Read;
    let doc = lopdf::Document::load_from(bytes).expect("the output parses");
    for object in doc.objects.values() {
        let lopdf::Object::Stream(stream) = object else {
            continue;
        };
        let is_form = matches!(
            stream.dict.get(b"Subtype").ok(),
            Some(lopdf::Object::Name(name)) if name.as_slice() == b"Form"
        );
        if is_form {
            let deflated = matches!(
                stream.dict.get(b"Filter").ok(),
                Some(lopdf::Object::Name(name)) if name.as_slice() == b"FlateDecode"
            );
            let content = if deflated {
                let mut out = Vec::new();
                let mut z = flate2::read::ZlibDecoder::new(&stream.content[..]);
                z.read_to_end(&mut out).expect("the form stream inflates");
                out
            } else {
                stream.content.clone()
            };
            return (stream.dict.clone(), content);
        }
    }
    panic!("no Form XObject in the output");
}

/// The decoded content of the first page of the emitted document
/// (our page streams are deflated; the naive reader cannot see
/// through them).
fn page_content_of(bytes: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let doc = lopdf::Document::load_from(bytes).expect("the output parses");
    let pages = doc.get_pages();
    let (_number, page) = pages.iter().next().expect("one page");
    let page = *page;
    let mut out = Vec::new();
    for stream_id in doc.get_page_contents(page) {
        let lopdf::Object::Stream(stream) = doc.objects.get(&stream_id).expect("the stream") else {
            continue;
        };
        let deflated = matches!(
            stream.dict.get(b"Filter").ok(),
            Some(lopdf::Object::Name(name)) if name.as_slice() == b"FlateDecode"
        );
        if deflated {
            let mut inflater = flate2::read::ZlibDecoder::new(&stream.content[..]);
            inflater.read_to_end(&mut out).expect("the page inflates");
        } else {
            out.extend_from_slice(&stream.content);
        }
    }
    out
}

#[test]
fn the_embedded_pdf_becomes_a_form_xobject() {
    // Law L3: the first page of the embedded PDF becomes one Form
    // XObject - BBox the MediaBox, the content stream carried, the
    // page resources deep-copied (the /F1 Helvetica font travels).
    let bytes = render(&document(
        vec![page(vec![text_line(896), image_line(0)])],
        vec![RenderImageXObject {
            width_px: 0,
            height_px: 0,
            pixels: RenderImagePixels::Pdf(minimal_pdf()),
        }],
    ))
    .expect("the document renders");
    let emitted = Emitted::new(bytes);
    // The page content draws the form: /Im0 Do (law L4 - the image
    // placement channel).
    let page_stream = page_content_of(&emitted.bytes);
    assert!(
        page_stream.windows(3).any(|w| w == b" Do"),
        "the page paints the form: {}",
        String::from_utf8_lossy(&page_stream)
    );
    let (dict, content) = first_form(&emitted.bytes);
    // The BBox is the page MediaBox.
    let bbox: Vec<f64> = match dict.get(b"BBox").expect("the BBox") {
        lopdf::Object::Array(items) => items.iter().filter_map(num).collect(),
        other => panic!("expected a BBox array, got {other:?}"),
    };
    assert_eq!(bbox, vec![0.0, 0.0, 200.0, 100.0], "the MediaBox BBox");
    // The imported content carries the figure's own operators.
    let text = String::from_utf8_lossy(&content).to_string();
    assert!(text.contains(" re"), "the rectangle: {text}");
    assert!(text.contains("Tj"), "the text run: {text}");
    // The resources carry the fixture's font, deep-copied (the
    // references resolved through the emitted document).
    let doc = lopdf::Document::load_from(&emitted.bytes[..]).expect("the output parses");
    let resources = dict_of(&doc, dict.get(b"Resources").expect("the resources"));
    let fonts = dict_of(&doc, resources.get(b"Font").expect("the font dict"));
    let f1 = dict_of(&doc, fonts.get(b"F1").expect("the F1 font"));
    let base = match f1.get(b"BaseFont").expect("the base font") {
        lopdf::Object::Name(name) => String::from_utf8_lossy(name).to_string(),
        other => panic!("expected a name, got {other:?}"),
    };
    assert_eq!(base, "Helvetica", "the font traveled with the form");
}

#[test]
fn the_form_scales_the_bbox_into_the_drawn_box() {
    // Law L4: the `cm` of the placement scales BBox -> drawn box:
    // 3000 tw = 150 pt wide over BBox 200, 1500 tw = 75 pt over
    // BBox 100 - both factors 0.75.
    let bytes = render(&document(
        vec![page(vec![image_line(0)])],
        vec![RenderImageXObject {
            width_px: 0,
            height_px: 0,
            pixels: RenderImagePixels::Pdf(minimal_pdf()),
        }],
    ))
    .expect("the document renders");
    let page_stream = page_content_of(&bytes);
    let text = String::from_utf8_lossy(&page_stream).to_string();
    let mut matrices: Vec<[f64; 6]> = Vec::new();
    let mut pending: Vec<f64> = Vec::new();
    for token in text.split_whitespace() {
        if token == "cm" {
            if pending.len() >= 6 {
                matrices.push(pending[pending.len() - 6..].try_into().unwrap());
            }
            pending.clear();
        } else if let Ok(value) = token.parse::<f64>() {
            pending.push(value);
        } else {
            pending.clear();
        }
    }
    assert_eq!(matrices.len(), 1, "one cm for one placement");
    let [sx, _a, _b, sy, _x, _y] = matrices[0];
    assert!((sx - 0.75).abs() < 1e-6, "the x scale 150/200: {sx}");
    assert!((sy - 0.75).abs() < 1e-6, "the y scale 75/100: {sy}");
}

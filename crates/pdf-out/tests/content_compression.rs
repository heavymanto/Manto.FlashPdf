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

//! C3c (G3, the 18x bloat of com-long, verbale
//! `TMP\g3\verbale-c3c-gonfiore.md`): the page content streams
//! DEFLATE - our output was the only uncompressed one in the park
//! (16.2 MB for com-long where LibreOffice makes 879 KB, and even
//! the corpus pages carry their 68 KB raw). The law: the page
//! content stream carries `/Filter /FlateDecode` and the INFLATED
//! payload keeps the emission dialect (the naive reader of the
//! support inflates transparently, so every existing assertion
//! keeps reading the same bytes).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    render,
};

use support::{Emitted, FaceSpec, face_bytes, glyph_id, text_shows, to_unicode, widths};

fn doc_face() -> FaceSpec {
    FaceSpec::new().with_units_per_em(1000).with_glyph('H', 330)
}

fn one_line_document() -> RenderDocument {
    let spec = doc_face();
    let page = RenderPage {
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
        textboxes: Vec::new(),
        freeforms: Vec::new(),
        anchored_images: Vec::new(),
        change_bars: Vec::new(),
        frame: None,
    };
    RenderDocument {
        pages: vec![page],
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

fn find_sub(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

#[test]
fn the_page_content_stream_carries_flate_decode() {
    // The law: the page content stream is a `/FlateDecode` stream -
    // the object whose INFLATED payload carries the text dialect
    // must declare the filter.
    let bytes = render(&one_line_document()).expect("the document renders");
    let emitted = Emitted::new(bytes);
    let mut found_content = false;
    for (_, body) in &emitted.objects() {
        let Some(at) = position_of(body, b"stream") else {
            continue;
        };
        let dict = &body[..at];
        let is_flate = find_sub(dict, b"/FlateDecode");
        // The payload after `stream` (line skip, up to endstream).
        let start = at + b"stream".len();
        let start = start + line_break_len(&body[start..]);
        let Some(end_rel) = position_of(&body[start..], b"endstream") else {
            continue;
        };
        let payload = &body[start..start + end_rel];
        let inflated = inflate_zlib(payload);
        if inflated.windows(2).any(|w| w == b"BT") {
            found_content = true;
            assert!(is_flate, "the page content stream declares /FlateDecode");
        }
    }
    assert!(found_content, "the page content object exists");
}

fn position_of(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn line_break_len(bytes: &[u8]) -> usize {
    if bytes.starts_with(b"\r\n") {
        2
    } else if bytes.starts_with(b"\n") || bytes.starts_with(b"\r") {
        1
    } else {
        0
    }
}

fn inflate_zlib(payload: &[u8]) -> Vec<u8> {
    use std::io::Read;
    let mut decoder = flate2::read::ZlibDecoder::new(payload);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).ok();
    out
}

#[test]
fn the_inflated_content_keeps_the_emission_dialect() {
    // The transparency: the naive reader inflates the filtered
    // streams, so the text-show interpreter keeps reading the very
    // same shows as before the compression.
    let bytes = render(&one_line_document()).expect("the document renders");
    let emitted = Emitted::new(bytes);
    let contents = emitted.content_streams();
    assert!(!contents.is_empty(), "the page content renders");
    let shows = text_shows(&contents[0]);
    assert!(!shows.is_empty(), "the text shows survive the filter");
}

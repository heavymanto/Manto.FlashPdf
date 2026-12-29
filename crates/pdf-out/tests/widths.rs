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

//! L1 tests of the per-glyph widths (task T12, I-07 amendment
//! ratified 11 Nov 2026): the CIDFont declares `/W` so the text
//! channel - word segmentation of `pdftotext`, copy and paste -
//! sees the real glyph metrics instead of the `/DW 1000` default
//! (the smoke test on f-01 showed the default fragments every
//! word). The widths live in the render font, keyed by the
//! original glyph id in the 1000-unit glyph space; the renderer
//! translates them to the subset ids, exactly like the ToUnicode
//! map.
//!
//! RED stage: compile-time (the `RenderFont::widths` field does
//! not exist yet).

mod support;

use std::collections::BTreeMap;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    render,
};

use support::{FaceSpec, face_bytes, glyph_id, to_unicode, widths};

fn document_on(spec: &FaceSpec, name: &str, used: &[char]) -> RenderDocument {
    let glyphs: Vec<PlacedGlyph> = used
        .iter()
        .map(|character| PlacedGlyph {
            id: glyph_id(spec, *character),
            advance_pt: 3.0,
            x_offset_pt: 0.0,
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
                    glyphs,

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
            name: name.to_string(),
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
        }],
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
}

/// Parses the `/W` array of the emitted CIDFont into a
/// subset-cid -> width map, accepting both entry forms the PDF
/// spec allows: `c [w1 w2 ...]` (consecutive from `c`) and
/// `c last w` (the same width over a range).
fn widths_map(pdf: &[u8]) -> BTreeMap<u16, f64> {
    let emitted = support::Emitted::new(pdf.to_vec());
    let cid_font = emitted
        .objects()
        .into_iter()
        .map(|(_, body)| body)
        .find(|body| body.windows(13).any(|w| w == b"/CIDFontType2"))
        .expect("the output carries a CIDFont object");
    let at = cid_font
        .windows(2)
        .position(|w| w == b"/W")
        .expect("the CIDFont declares a /W array");
    let bytes = &cid_font[at + 2..];
    fn skip_whitespace(bytes: &[u8], cursor: &mut usize) {
        while *cursor < bytes.len() && bytes[*cursor].is_ascii_whitespace() {
            *cursor += 1;
        }
    }

    fn read_number(bytes: &[u8], cursor: &mut usize) -> Option<f64> {
        skip_whitespace(bytes, cursor);
        let start = *cursor;
        while *cursor < bytes.len()
            && (bytes[*cursor].is_ascii_digit()
                || bytes[*cursor] == b'.'
                || (bytes[*cursor] == b'-' && *cursor == start))
        {
            *cursor += 1;
        }
        if start == *cursor {
            return None;
        }
        std::str::from_utf8(&bytes[start..*cursor])
            .ok()?
            .parse()
            .ok()
    }

    let mut map = BTreeMap::new();
    let mut cursor = 0usize;
    skip_whitespace(bytes, &mut cursor);
    if bytes.get(cursor) == Some(&b'[') {
        cursor += 1; // the outer /W array opening (compact emission)
    }
    loop {
        skip_whitespace(bytes, &mut cursor);
        if cursor >= bytes.len() || !bytes[cursor].is_ascii_digit() {
            break; // the array and the dict close (`]]`, `>>`)
        }
        let Some(first) = read_number(bytes, &mut cursor) else {
            break;
        };
        skip_whitespace(bytes, &mut cursor);
        if bytes.get(cursor) == Some(&b'[') {
            // Consecutive widths from `first`.
            cursor += 1;
            let mut cid = first as u16;
            loop {
                skip_whitespace(bytes, &mut cursor);
                if bytes.get(cursor) == Some(&b']') {
                    cursor += 1;
                    break;
                }
                match read_number(bytes, &mut cursor) {
                    Some(width) => {
                        map.insert(cid, width);
                        cid += 1;
                    }
                    None => break,
                }
            }
        } else {
            // `first last width`: the same width over the range.
            let Some(last) = read_number(bytes, &mut cursor) else {
                break;
            };
            let Some(width) = read_number(bytes, &mut cursor) else {
                break;
            };
            for cid in first as u16..=last as u16 {
                map.insert(cid, width);
            }
        }
    }
    map
}

#[test]
fn the_cidfont_declares_the_widths_of_the_used_glyphs() {
    // Both glyphs used: 'H' is glyph 1 (330 units), 'i' is glyph 2
    // (220) at 1000 units per em - the widths normalize unchanged.
    // The subset keeps the ascending order, so both keep their id.
    let spec = FaceSpec::new().with_glyph('H', 330).with_glyph('i', 220);
    let bytes = render(&document_on(&spec, "ProbeFace", &['H', 'i'])).expect("render must succeed");
    let map = widths_map(&bytes);
    let expected = BTreeMap::from([(1u16, 330.0), (2, 220.0)]);
    assert_eq!(map, expected, "the used glyphs carry their widths");
}

#[test]
fn the_widths_are_translated_to_the_subset_ids() {
    // Only 'i' (glyph 2) is used: the subset assigns it id 1, and
    // the /W entry must speak the subset id, like the ToUnicode
    // map. The unused 'H' width must not reach the subset.
    let spec = FaceSpec::new().with_glyph('H', 330).with_glyph('i', 220);
    let bytes = render(&document_on(&spec, "ProbeFace", &['i'])).expect("render must succeed");
    let map = widths_map(&bytes);
    let expected = BTreeMap::from([(1u16, 220.0)]);
    assert_eq!(map, expected, "the width follows the subset id");
}

#[test]
fn the_widths_normalize_to_the_thousand_unit_glyph_space() {
    // 500 units at 2000 units per em: 250 in the 1000-unit space.
    let spec = FaceSpec::new().with_units_per_em(2000).with_glyph('H', 500);
    let bytes = render(&document_on(&spec, "ProbeFace", &['H'])).expect("render must succeed");
    let map = widths_map(&bytes);
    assert_eq!(map, BTreeMap::from([(1u16, 250.0)]));
}

#[test]
fn a_used_glyph_without_a_width_entry_is_a_typed_error() {
    // The face knows both glyphs; the width map is missing the
    // entry for the second one. A silent /DW fallback would
    // reintroduce the fragmented-text defect, so the gap is
    // incoherent - the same severity as the ToUnicode coverage.
    let spec = FaceSpec::new().with_glyph('H', 330).with_glyph('i', 220);
    let mut doc = document_on(&spec, "ProbeFace", &['H', 'i']);
    let removed = doc.fonts[0].widths.remove(&2);
    assert_eq!(removed, Some(220), "fixture: entry 2 existed");
    let error = render(&doc).expect_err("a used glyph without a width is incoherent");
    assert!(
        matches!(error, pdf_out::PdfOutError::InvalidDocument(_)),
        "unexpected error: {error:?}"
    );
}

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

//! L1 tests of the font embedding (task T12, interface I-07 Q2):
//! every used face is embedded as a Type0/CID Identity-H subset with
//! a ToUnicode CMap built from the composition map.
//!
//! RED stage: compile-time (the contract types do not exist yet).

mod support;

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

#[test]
fn fonts_are_embedded_as_type0_cid_identity_h() {
    let spec = FaceSpec::new().with_glyph('H', 330);
    let bytes = render(&document_on(&spec, "ProbeFace", &['H'])).expect("render must succeed");

    // Fixture correction, documented at GREEN: `render` serializes
    // compactly (no pretty padding), so the key is followed directly
    // by the value - `/Subtype/Type0`, not `/Subtype /Type0`.
    for needle in [
        &b"/Subtype/Type0"[..],
        b"/Encoding/Identity-H",
        b"/CIDFontType2",
        b"/ToUnicode",
        b"/FontFile2",
    ] {
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle),
            "the output must contain {needle:?}"
        );
    }
}

#[test]
fn the_base_font_carries_the_subset_tag() {
    let spec = FaceSpec::new().with_glyph('H', 330);
    let bytes = render(&document_on(&spec, "ProbeFace", &['H'])).expect("render must succeed");
    let needle = b"/BaseFont/AAAAAA+ProbeFace";
    assert!(
        bytes.windows(needle.len()).any(|w| w == needle),
        "the embedded face must be named with the deterministic subset tag"
    );
}

#[test]
fn the_embedded_program_is_a_subset_of_the_face() {
    // Ten mapped glyphs, two used: the embedded FontFile2 must be a
    // smaller sfnt program than the original face bytes.
    let mut spec = FaceSpec::new();
    for character in "abcdefghij".chars() {
        spec = spec.with_glyph(character, 300);
    }
    let original = support::ttf(&spec);
    let bytes = render(&document_on(&spec, "ProbeFace", &['a', 'b'])).expect("render must succeed");

    let embedded = support::Emitted::new(bytes);
    let programs: Vec<Vec<u8>> = embedded
        .objects()
        .into_iter()
        .filter(|(_, body)| body.windows(8).any(|w| w == b"/Length1"))
        .map(|(_, body)| {
            let at = body
                .windows(6)
                .position(|w| w == b"stream")
                .expect("a /Length1 object carries a stream");
            let start = at + 6;
            let start = start
                + if body[start..].starts_with(b"\r\n") {
                    2
                } else {
                    1
                };
            let end = body
                .windows(9)
                .position(|w| w == b"endstream")
                .expect("the stream ends");
            body[start..end].to_vec()
        })
        .collect();
    assert_eq!(programs.len(), 1, "exactly one embedded font program");
    let program = &programs[0];
    assert_eq!(&program[..4], &0x0001_0000u32.to_be_bytes(), "sfnt magic");
    assert!(
        program.len() < original.len(),
        "the subset ({}) must be smaller than the face ({})",
        program.len(),
        original.len()
    );
}

#[test]
fn the_to_unicode_cmap_maps_the_used_glyphs() {
    let spec = FaceSpec::new().with_glyph('H', 330).with_glyph('i', 220);
    let bytes = render(&document_on(&spec, "ProbeFace", &['H', 'i'])).expect("render must succeed");

    // bfchar entries: <glyph id> <unicode, UTF-16BE>. 'H' is glyph 1
    // -> U+0048, 'i' is glyph 2 -> U+0069.
    for needle in [
        &b"beginbfchar"[..],
        b"<0001> <0048>",
        b"<0002> <0069>",
        b"endbfchar",
    ] {
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle),
            "the ToUnicode CMap must map the used glyphs: {needle:?}"
        );
    }
}

#[test]
fn a_used_glyph_without_a_to_unicode_entry_is_a_typed_error() {
    // C1 (G3, L5-213): the law CHANGED - the spanless orphan fills
    // with U+FFFD instead of failing the render (the Indic shaping
    // substitutions of the real documents). The face knows both
    // glyphs; the composition map is missing the entry for the
    // second one: the render succeeds and the CMap maps the orphan
    // to the replacement character.
    let spec = FaceSpec::new().with_glyph('H', 330).with_glyph('i', 220);
    let mut doc = document_on(&spec, "ProbeFace", &['H', 'i']);
    let removed = doc.fonts[0].to_unicode.remove(&2);
    assert_eq!(removed.as_deref(), Some("i"), "fixture: entry 2 existed");
    let bytes = render(&doc).expect("the orphan glyph renders with U+FFFD");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.to_lowercase().contains("fffd"),
        "the ToUnicode CMap maps the orphan to U+FFFD"
    );
    for needle in [&b"beginbfchar"[..], b"<0002> <FFFD>", b"endbfchar"] {
        assert!(
            bytes.windows(needle.len()).any(|w| w == needle),
            "the CMap maps the orphan to the replacement: {needle:?}"
        );
    }
}

/// The table `tag` of an sfnt program and its directory checksum.
fn table<'a>(program: &'a [u8], tag: &[u8; 4]) -> (&'a [u8], u32) {
    let long = |at: usize| u32::from_be_bytes(program[at..at + 4].try_into().unwrap());
    let record = (12..)
        .step_by(16)
        .find(|at| &program[*at..at + 4] == tag)
        .expect("the table exists");
    let (start, length) = (long(record + 8) as usize, long(record + 12) as usize);
    (&program[start..start + length], long(record + 4))
}

/// The sum of the big-endian words of `bytes`.
fn checksum(bytes: &[u8]) -> u32 {
    bytes.chunks(4).fold(0, |sum: u32, chunk| {
        let mut word = [0; 4];
        word[..chunk.len()].copy_from_slice(chunk);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

#[test]
fn the_font_box_covers_only_the_embedded_glyphs() {
    // L-FONTBOX (R-10): the box of the whole face makes a viewer give
    // up the fine placement of the letters.
    let spec = FaceSpec::new()
        .with_glyph(' ', 250)
        .with_glyph('a', 500)
        .with_glyph('b', 500)
        .with_glyph('z', 500)
        .with_outline('a', [-20, 0, 480, 510])
        .with_outline('b', [30, -210, 470, 700])
        .with_outline('z', [-3000, -5000, 5800, 6300]);
    let bytes = render(&document_on(&spec, "ProbeFace", &[' ', 'a', 'b'])).expect("it renders");
    let program = support::Emitted::new(bytes)
        .streams()
        .into_iter()
        .find(|stream| stream.starts_with(&[0, 1, 0, 0]))
        .expect("the font program");
    let (head, sum) = table(&program, b"head");
    let bounds: Vec<i16> = head[36..44]
        .chunks(2)
        .map(|pair| i16::from_be_bytes([pair[0], pair[1]]))
        .collect();
    assert_eq!(bounds, [-20, -210, 480, 700]);
    // The sums of the file still hold.
    let mut bare = head.to_vec();
    bare[8..12].fill(0);
    assert_eq!(checksum(&bare), sum);
    assert_eq!(checksum(&program), 0xB1B0_AFBA);
}

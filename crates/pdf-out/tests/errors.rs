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

//! L1 tests of the typed error paths (task T12, interface I-07):
//! `render` fails only on incoherent composition — a run without
//! its font, a glyph the face does not carry, a face index the file
//! does not have — never as a panic, never on a valid document.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PdfOutError, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine,
    RenderPage, render,
};

use support::{FaceSpec, face_bytes, to_unicode, widths};

fn probe_document(font: RenderFont, glyph_ids: &[u16]) -> RenderDocument {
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
                    glyphs: glyph_ids
                        .iter()
                        .map(|id| PlacedGlyph {
                            id: *id,
                            advance_pt: 3.0,
                            x_offset_pt: 0.0,
                        })
                        .collect(),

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
        fonts: vec![font],
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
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

#[test]
fn a_glyph_the_face_does_not_carry_is_a_typed_error() {
    // The face has three glyphs (0..=2); the run asks for 900.
    let spec = FaceSpec::new().with_glyph('a', 300).with_glyph('b', 300);
    let doc = probe_document(probe_font(&spec), &[900]);
    let error = render(&doc).expect_err("an out-of-range glyph is incoherent");
    assert!(
        matches!(error, pdf_out::PdfOutError::InvalidDocument(_)),
        "unexpected error: {error:?}"
    );
}

#[test]
fn a_face_index_the_file_does_not_have_is_a_typed_error() {
    // Single-face file, index 3.
    let spec = FaceSpec::new().with_glyph('a', 300);
    let mut font = probe_font(&spec);
    font.face_index = 3;
    let doc = probe_document(font, &[1]);
    let error = render(&doc).expect_err("a missing face index is incoherent");
    assert!(
        matches!(error, pdf_out::PdfOutError::InvalidDocument(_)),
        "unexpected error: {error:?}"
    );
}

#[test]
fn the_error_message_names_the_cause() {
    let spec = FaceSpec::new().with_glyph('a', 300);
    let mut doc = probe_document(probe_font(&spec), &[1]);
    doc.fonts.clear();
    let error = render(&doc).expect_err("a run without its font is incoherent");
    let message = match &error {
        PdfOutError::InvalidDocument(message) => message,
        _ => panic!("unexpected error: {error:?}"),
    };
    assert!(
        !message.is_empty(),
        "the message must say what is incoherent: {error:?}"
    );
}

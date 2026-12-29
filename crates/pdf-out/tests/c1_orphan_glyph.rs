// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C1 (G3 stability, L5-213 - the NirmalaUI Indic substitution): a
//! used glyph the cluster map does not cover - a shaping
//! substitution with no cmap entry of its own - renders with the
//! U+FFFD replacement as its ToUnicode text instead of failing the
//! render. The glyph itself still draws (the face carries it, the
//! width is known); the extraction reads the replacement character.
//! The T22g decomposition glyphs keep their deliberate no-entry
//! (the ActualText span owns their extraction) - only the SPANLESS
//! orphans fill.

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    render,
};

use support::{FaceSpec, face_bytes, to_unicode, widths};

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

fn orphan_document(font: RenderFont) -> RenderDocument {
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
                    // Glyph 71 lives in the face and in the widths
                    // table but NOT in the cluster map - the orphan
                    // substitution shape.
                    glyphs: vec![PlacedGlyph {
                        id: 71,
                        advance_pt: 3.0,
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
        fonts: vec![font],
        metadata: Metadata {
            title: None,
            author: None,
            subject: None,
            producer: "MantoFlashPdf test".to_string(),
        },
    }
}

#[test]
fn a_spanless_orphan_glyph_renders_with_the_replacement() {
    // The face: 80 mapped characters (glyph ids 1..80 in codepoint
    // order); the cluster map then drops id 71's entry - the orphan
    // substitution shape (the width table keeps it).
    let mut spec = FaceSpec::new();
    for c in 'a'.. {
        spec = spec.with_glyph(c, 500);
        if spec.glyphs.len() == 80 {
            break;
        }
    }
    let mut font = probe_font(&spec);
    font.to_unicode.retain(|id, _| *id != 71);
    let document = orphan_document(font);
    let bytes = render(&document);
    assert!(
        bytes.is_ok(),
        "the orphan glyph renders with U+FFFD: {:?}",
        bytes.err()
    );
    // The CMap carries the replacement for the orphan (pdf_writer
    // writes the hex uppercase: <FFFD>).
    let bytes = bytes.expect("checked above");
    let text = String::from_utf8_lossy(&bytes);
    assert!(
        text.to_lowercase().contains("fffd"),
        "the ToUnicode CMap maps the orphan to U+FFFD"
    );
}

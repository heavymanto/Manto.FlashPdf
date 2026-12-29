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

//! L1 tests of the vertAlign baseline emission (task T12d, I-07
//! amendment ratified 12 Nov 2026): `PlacedRun::baseline_offset_tw`
//! shifts the run's text matrix - positive raises the run
//! (superscript), negative lowers it (subscript), zero stays on the
//! line baseline. The size and the glyphs arrive already reduced
//! from the composition (the law lives in `engine::compose`).
//!
//! RED stage: compile-time (`PlacedRun::baseline_offset_tw`).

mod support;

use mantoconvert_units::Twips;
use pdf_out::{
    Color, Metadata, PlacedGlyph, PlacedRun, RenderDocument, RenderFont, RenderLine, RenderPage,
    render,
};

use support::{FaceSpec, face_bytes, glyph_id, text_shows, to_unicode, widths};

/// One A4 page, one line at baseline 100 pt from the top, three
/// single-glyph runs: a body run (11 pt, no offset), a superscript
/// (6.4 pt, +4.4 pt) and a subscript (6.4 pt, -0.9 pt) - the frozen
/// sci-03 offsets of the Cambria 11 corpus point.
fn va_document() -> RenderDocument {
    let spec = FaceSpec::new()
        .with_glyph('H', 676)
        .with_glyph('i', 451)
        .with_glyph('j', 210);
    let run = |character: char, size: f64, offset: i32| PlacedRun {
        font: 0,
        size_pt: size,
        x_tw: Twips::new(1440),
        color: Color::default(),
        underline: false,
        highlight: None,
        baseline_offset_tw: Twips::new(offset),
        glyphs: vec![PlacedGlyph {
            id: glyph_id(&spec, character),
            advance_pt: 3.2,
            x_offset_pt: 0.0,
        }],

        spans: Vec::new(),
        revision: None,
        text_scale: 1.0,
    };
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
                runs: vec![run('H', 11.0, 0), run('i', 6.4, 88), run('j', 6.4, -18)],
                checkboxes: Vec::new(),
            }],
            rules: Vec::new(),
            tables: Vec::new(),
        }],
        images: Vec::new(),
        fonts: vec![RenderFont {
            name: "Probe".to_string(),
            bytes: face_bytes(&spec),
            face_index: 0,
            units_per_em: spec.units_per_em,
            underline: pdf_out::PostUnderline {
                position_units: -100,
                thickness_units: 50,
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

#[test]
fn an_offset_run_emits_at_the_shifted_baseline() {
    // A4 height through the mm100 round-trip (T22h): the body
    // emits at trunc3(841.889763 - 100) = 741.889; the superscript
    // rises by 4.4 pt to 746.289; the subscript drops by 0.9 pt to
    // 740.989. The sizes ride along on the `Tf` of each run.
    let bytes = render(&va_document()).expect("render must succeed");
    let content = support::Emitted::new(bytes)
        .content_streams()
        .first()
        .expect("one content stream")
        .clone();
    let shows = text_shows(&content);
    assert_eq!(shows.len(), 3, "one show per glyph");

    let expected = [(11.0, 741.889), (6.4, 746.289), (6.4, 740.989)];
    for (show, (want_size, want_y)) in shows.iter().zip(expected) {
        assert!(
            (show.size - want_size).abs() < 1e-6,
            "size: got {}, want {want_size}",
            show.size
        );
        assert!(
            (show.y - want_y).abs() < 1e-6,
            "y: got {}, want {want_y}",
            show.y
        );
    }
}

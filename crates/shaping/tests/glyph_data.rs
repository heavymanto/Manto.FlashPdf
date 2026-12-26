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

//! L1 tests of the per-glyph and per-run exposure (task T12,
//! interface I-05 amendment, ratified 11 Nov 2026): the composition
//! builds the ToUnicode map and the placed runs of I-07 from the
//! glyph data this crate computes — glyph id, offsets, cluster,
//! advance, run face and run size.
//!
//! RED stage: compile-time. `GlyphData` and the accessors
//! `ShapedText::glyph`, `run_face`, `run_size_pt` do not exist yet
//! (E0432/E0599). The amendment is additive: shaping, the R-03 line
//! law and the R-02 metrics stay intact.

mod support;

use shaping::{ShapeRun, Shaper};

use support::{FaceSpec, face};

/// Shapes one run of `text` at `size_pt` on a face built from `spec`.
fn shape_one(spec: &FaceSpec, text: &str, size_pt: f64) -> shaping::ShapedText {
    let shaper = Shaper::new();
    shaper
        .shape(&[ShapeRun {
            text: text.to_string(),
            face: face(spec),
            size_pt,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])
        .expect("shape must succeed on a valid fixture face")
}

#[test]
fn glyph_data_exposes_id_advance_and_cluster() {
    // Glyph ids ascend with the codepoint from 1 (fixture law), one
    // glyph per character, advances in font units scaled by the size.
    let spec = FaceSpec::new()
        .with_units_per_em(1000)
        .with_glyph('a', 300)
        .with_glyph('b', 500)
        .with_glyph('c', 200);
    let text = shape_one(&spec, "abc", 10.0);

    let g0 = text.glyph(0);
    assert_eq!(g0.run, 0, "the only run is run 0");
    assert_eq!(g0.id, 1, "fixture law: 'a' maps to glyph 1");
    assert_eq!(g0.cluster, "a");
    assert!(
        (g0.advance_pt - 3.0).abs() < 1e-9,
        "300 units at 1000 upem and 10 pt = 3 pt, got {}",
        g0.advance_pt
    );

    let g1 = text.glyph(1);
    assert_eq!(g1.id, 2);
    assert_eq!(g1.cluster, "b");
    assert!((g1.advance_pt - 5.0).abs() < 1e-9);

    let g2 = text.glyph(2);
    assert_eq!(g2.id, 3);
    assert_eq!(g2.cluster, "c");
    assert!((g2.advance_pt - 2.0).abs() < 1e-9);
}

#[test]
fn glyph_offsets_are_zero_without_positioning() {
    // The fixture faces carry no GPOS: mark positioning is absent,
    // so the glyph offsets read back as zero.
    let spec = FaceSpec::new().with_glyph('x', 400);
    let text = shape_one(&spec, "xx", 12.0);
    for i in 0..2 {
        let g = text.glyph(i);
        assert_eq!(g.x_offset_pt, 0.0);
        assert_eq!(g.y_offset_pt, 0.0);
    }
}

#[test]
fn glyph_data_indexes_runs_in_document_order() {
    let first = FaceSpec::new().with_glyph('a', 300);
    let second = FaceSpec::new().with_units_per_em(2000).with_glyph('b', 800);
    let shaper = Shaper::new();
    let text = shaper
        .shape(&[
            ShapeRun {
                text: "a".to_string(),
                face: face(&first),
                size_pt: 10.0,
                kern: false,
                tracking_pt: 0.0,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
            ShapeRun {
                text: "b".to_string(),
                face: face(&second),
                size_pt: 10.0,
                kern: false,
                tracking_pt: 0.0,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
        ])
        .expect("shape must succeed");

    let g0 = text.glyph(0);
    assert_eq!(g0.run, 0);
    assert_eq!(g0.cluster, "a");
    assert!((g0.advance_pt - 3.0).abs() < 1e-9);

    let g1 = text.glyph(1);
    assert_eq!(g1.run, 1, "the second glyph belongs to run 1");
    assert_eq!(g1.cluster, "b");
    // 800 units at 2000 upem and 10 pt = 4 pt.
    assert!((g1.advance_pt - 4.0).abs() < 1e-9);
}

#[test]
fn run_accessors_expose_face_and_size() {
    let first = FaceSpec::new().with_glyph('a', 300);
    let second = FaceSpec::new().with_units_per_em(2000).with_glyph('b', 800);
    let face_first = face(&first);
    let face_second = face(&second);
    let shaper = Shaper::new();
    let text = shaper
        .shape(&[
            ShapeRun {
                text: "a".to_string(),
                face: face_first.clone(),
                size_pt: 11.0,
                kern: false,
                tracking_pt: 0.0,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
            ShapeRun {
                text: "b".to_string(),
                face: face_second.clone(),
                size_pt: 26.0,
                kern: false,
                tracking_pt: 0.0,
                scale_percent: 100,
                advance_tw: None,
                raise_tw: 0,
                box_size_pt: None,
                space_advance_em: None,
                compression_space_pt: None,
            },
        ])
        .expect("shape must succeed");

    assert_eq!(text.run_size_pt(0), 11.0);
    assert_eq!(text.run_size_pt(1), 26.0);

    let returned_first = text.run_face(0);
    assert_eq!(
        returned_first.bytes, face_first.bytes,
        "run_face returns the very face bytes of the run"
    );
    assert_eq!(returned_first.face_index, face_first.face_index);
    let returned_second = text.run_face(1);
    assert_eq!(returned_second.bytes, face_second.bytes);
}

#[test]
fn line_ranges_read_the_same_glyph_stream() {
    // `Line::glyph_start/glyph_end` are the read key of the
    // amendment: the glyphs of a line are exactly the range the
    // existing contract already exposes. Fixture correction
    // (documented at GREEN): the breaking space is excluded from the
    // line's glyph range, exactly as it is from its width (T10,
    // lines.rs Space case: `end` is the space carrier itself).
    let spec = FaceSpec::new().with_glyph('a', 300).with_glyph(' ', 150);
    let text = shape_one(&spec, "a a", 10.0);
    let lines = text.break_lines(6.0); // "a a" = 7.5 pt > 6: two lines

    let line0 = &lines[0];
    let glyphs: Vec<&str> = (line0.glyph_start..line0.glyph_end)
        .map(|i| text.glyph(i).cluster)
        .collect();
    assert_eq!(glyphs.join(""), "a", "the first line holds 'a' only");
    assert_eq!(line0.glyph_end, 1, "the range stops at the space glyph");

    let line1 = &lines[1];
    let glyphs: Vec<&str> = (line1.glyph_start..line1.glyph_end)
        .map(|i| text.glyph(i).cluster)
        .collect();
    assert_eq!(
        glyphs.join(""),
        "a",
        "the second line starts after the space"
    );
}

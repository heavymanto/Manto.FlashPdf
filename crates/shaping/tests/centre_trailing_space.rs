// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 MantoConvertPdf contributors

//! Centring law (G3 lever, L5-178 title): LibreOffice centres a line on
//! its ink, so the trailing space glyphs of a line that ends at a break
//! do not count toward the centring width. The breaking-space fit law
//! (`width_pt`) is unchanged; the centring width is a separate measure.

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

mod support;

fn uniform_face(text: &str) -> fonts::FontFace {
    let mut spec = FaceSpec::new();
    for character in text.chars() {
        spec = spec.with_glyph(character, 100);
    }
    face(&spec)
}

fn run(text: &str) -> ShapeRun {
    ShapeRun {
        text: text.to_string(),
        face: uniform_face(text),
        size_pt: 10.0,
        kern: false,
        tracking_pt: 0.0,
        scale_percent: 100,
        advance_tw: None,
        raise_tw: 0,
        box_size_pt: None,
        space_advance_em: None,
        compression_space_pt: None,
    }
}

#[test]
fn centring_width_excludes_the_trailing_space_of_a_line() {
    let shaped = Shaper::new()
        .shape(&[run("ab ")])
        .expect("shaping must succeed");
    let lines = shaped.break_lines_with(1000.0, 1000.0);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text, "ab ");
    assert!(
        (lines[0].width_pt - 3.0).abs() < 1e-9,
        "fit width keeps the space"
    );
    assert!(
        (lines[0].centre_pt - 2.0).abs() < 1e-9,
        "centring width drops the trailing space: {}",
        lines[0].centre_pt
    );
}

#[test]
fn centring_width_keeps_internal_spaces() {
    let shaped = Shaper::new()
        .shape(&[run("a b ")])
        .expect("shaping must succeed");
    let lines = shaped.break_lines_with(1000.0, 1000.0);
    assert!(
        (lines[0].centre_pt - 3.0).abs() < 1e-9,
        "the internal space counts: {}",
        lines[0].centre_pt
    );
}

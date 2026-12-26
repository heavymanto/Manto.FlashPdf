// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 MantoConvertPdf contributors

//! R-03 amendment (general form of L-TRAILSPACE-C): the trailing space
//! glyphs of a line hang and never count in the fit check, in the body
//! and in the cell alike.

use shaping::{BreakKind, ShapeRun, Shaper};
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
fn trailing_space_hangs_when_the_word_fits() {
    let shaped = Shaper::new()
        .shape(&[run("20-29 ")])
        .expect("shaping must succeed");
    let lines = shaped.break_lines(5.5);
    assert_eq!(
        lines.len(),
        1,
        "the space hangs on the token line: {lines:?}"
    );
    assert_eq!(lines[0].text, "20-29 ");
    assert_eq!(lines[0].break_kind, BreakKind::ParagraphEnd);
}

#[test]
fn trailing_space_never_opens_its_own_line_in_a_cell() {
    let shaped = Shaper::new()
        .shape(&[run("20-29 ")])
        .expect("shaping must succeed");
    let cell = shaped.break_lines_in_cell_tail_glue_with(5.5, 5.5, 0.0, shaping::TailGlue::Off);
    assert_eq!(cell.len(), 1, "the space hangs on the token line: {cell:?}");
}

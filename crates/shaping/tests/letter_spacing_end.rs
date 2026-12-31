// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 MantoConvertPdf contributors

//! Law L-SPACINGEND (R-03, `sonda639.py`, `sonda640.py`,
//! `sonda641.py`): a line does not count the letter spacing behind its
//! last letter, neither to fit its thread nor to be placed on it.

mod support;

use shaping::{ShapeRun, ShapedText, Shaper};
use support::{FaceSpec, face};

/// Letters and spaces of 500 units at 10 pt, 5 pt each, and 1 pt between
/// them when `spaced`.
fn shaped(texts: &[(&str, bool)]) -> ShapedText {
    shaped_by(1.0, texts)
}

fn shaped_by(tracking_pt: f64, texts: &[(&str, bool)]) -> ShapedText {
    let spec = FaceSpec {
        glyphs: ('a'..='z').map(|c| (c, 500)).collect(),
        ..FaceSpec::new()
    }
    .with_glyph(' ', 500);
    let runs: Vec<ShapeRun> = texts
        .iter()
        .map(|&(text, spaced)| ShapeRun {
            text: text.to_string(),
            face: face(&spec),
            size_pt: 10.0,
            kern: false,
            tracking_pt: if spaced { tracking_pt } else { 0.0 },
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        })
        .collect();
    Shaper::new().shape(&runs).expect("the fixture face shapes")
}

fn first_line(texts: &[(&str, bool)], width_pt: f64) -> String {
    let line = shaped(texts).break_lines(width_pt).remove(0);
    line.text.trim_end().to_string()
}

#[test]
fn the_last_line_fits_without_the_space_of_its_last_letter() {
    // Five glyphs of 5 pt and four spaces of 1 pt.
    assert_eq!(first_line(&[("ab cd", true)], 29.1), "ab cd");
    assert_eq!(first_line(&[("ab cd", true)], 28.8), "ab");
}

#[test]
fn a_line_in_the_middle_fits_the_same_way() {
    assert_eq!(first_line(&[("ab cd efgh", true)], 29.1), "ab cd");
    assert_eq!(first_line(&[("ab cd efgh", true)], 28.8), "ab");
}

#[test]
fn the_last_letter_alone_decides() {
    // Without spacing at the end the inner spaces all count.
    let texts = [("ab ", true), ("cd", false)];
    assert_eq!(first_line(&texts, 28.1), "ab cd");
    assert_eq!(first_line(&texts, 27.8), "ab");
}

#[test]
fn the_placement_leaves_it_out_and_the_pen_keeps_it() {
    let line = shaped(&[("ab cd ", true)]).break_lines(100.0).remove(0);
    assert!((line.centre_pt - 29.0).abs() < 1e-9, "{}", line.centre_pt);
    assert!((line.width_pt - 36.0).abs() < 1e-9, "{}", line.width_pt);
}

#[test]
fn a_negative_spacing_gives_its_last_part_back_to_the_placement() {
    // Five glyphs squeezed by half a point: the last one already keeps its
    // width at the end of the text (L-TRACKEND), 23 pt.
    let text = shaped_by(-0.5, &[("ab cd", true)]);
    let line = text.break_lines(100.0).remove(0);
    assert!((line.width_pt - 23.0).abs() < 1e-9, "{}", line.width_pt);
    assert!((line.centre_pt - 23.5).abs() < 1e-9, "{}", line.centre_pt);
}

#[test]
fn a_line_of_blanks_has_no_last_letter() {
    let text = shaped(&[("ab", true), ("   ", true)]);
    let line = text.break_lines_from(2, 100.0, 0.0).remove(0);
    assert!(line.centre_pt.abs() < 1e-9, "{}", line.centre_pt);
}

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

//! L1 tests of the eastAsia space advance (L-SSIM-037-QUATER,
//! `ShapeRun::space_advance_em`, additive I-05 amendment, ratifica
//! differita).
//!
//! Law (evidence `TMP\l-ssim-037-quater\`, black-box on the golden
//! master): a space of a `w:hint="eastAsia"` run whose eastAsia slot
//! is absent advances 0.5 em of the body. The golden uses NSimSun
//! (/Widths 500); the bench lacks it and LibreOffice falls back to
//! its CJK default, measured at 5.50 pt on 11 pt and 7.00 pt on 14 pt.
//! The override touches only the space glyphs of the run.
//!
//! RED stage: compile-time (`ShapeRun::space_advance_em`).

mod support;

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

fn plain_face() -> FaceSpec {
    FaceSpec::new()
        .with_glyph('A', 500)
        .with_glyph('B', 500)
        .with_glyph(' ', 250)
}

fn shape_one(size_pt: f64, text: &str, space_advance_em: Option<f64>) -> shaping::ShapedText {
    Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
            face: face(&plain_face()),
            size_pt,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em,
            compression_space_pt: None,
        }])
        .expect("the fixture face shapes")
}

#[test]
fn eastasia_space_advances_half_the_body_on_11_pt() {
    let shaped = shape_one(11.0, "A B", Some(0.5));
    assert!(
        (shaped.glyph(1).advance_pt - 5.5).abs() < 1e-9,
        "space: 0.5 em of 11 pt = 5.50 pt, got {}",
        shaped.glyph(1).advance_pt
    );
}

#[test]
fn eastasia_space_advances_half_the_body_on_14_pt() {
    let shaped = shape_one(14.0, "A B", Some(0.5));
    assert!(
        (shaped.glyph(1).advance_pt - 7.0).abs() < 1e-9,
        "space: 0.5 em of 14 pt = 7.00 pt, got {}",
        shaped.glyph(1).advance_pt
    );
}

#[test]
fn eastasia_law_leaves_the_letters_at_their_natural_advance() {
    let shaped = shape_one(11.0, "A B", Some(0.5));
    assert!(
        (shaped.glyph(0).advance_pt - 5.5).abs() < 1e-9,
        "A: 500 units at 11 pt = 5.50 pt, got {}",
        shaped.glyph(0).advance_pt
    );
    assert!(
        (shaped.glyph(2).advance_pt - 5.5).abs() < 1e-9,
        "B: 500 units at 11 pt = 5.50 pt, got {}",
        shaped.glyph(2).advance_pt
    );
}

#[test]
fn no_override_keeps_the_natural_space_advance() {
    let shaped = shape_one(11.0, "A B", None);
    assert!(
        (shaped.glyph(1).advance_pt - 2.75).abs() < 1e-9,
        "space: 250 units at 11 pt = 2.75 pt, got {}",
        shaped.glyph(1).advance_pt
    );
}

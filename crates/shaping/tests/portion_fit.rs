// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-PORTIONFIT (R-03, `sonda174.py`): LibreOffice keeps the width of
//! a stretch of equal formatting in whole twips, rounded down. A line
//! of many stretches may exceed its thread by what they lose; the
//! last stretch of the line keeps its exact width.

mod support;

use shaping::{ShapeRun, ShapedText, Shaper};
use support::{FaceSpec, face};

/// Letters of 501 units at 10 pt: 100.2 twips each.
fn shaped(texts: &[&str], kern: bool) -> ShapedText {
    let spec = FaceSpec {
        glyphs: ('A'..='Z').map(|c| (c, 501)).collect(),
        ..FaceSpec::new()
    }
    .with_glyph(' ', 250);
    let runs: Vec<ShapeRun> = texts
        .iter()
        .map(|text| ShapeRun {
            text: text.to_string(),
            face: face(&spec),
            size_pt: 10.0,
            kern,
            tracking_pt: 0.0,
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

/// `AB ` is 250.4 twips, `CD ` too, `EF` 200.4: 701.2 in all.
const TEXTS: [&str; 4] = ["AB ", "CD ", "EF", " GH"];

fn first_line(opens: &[bool], width_tw: f64) -> String {
    let width_pt = width_tw / 20.0;
    shaped(&TEXTS, false)
        .with_portions(opens)
        .break_lines(width_pt)
        .remove(0)
        .text
}

#[test]
fn every_closed_portion_loses_its_fraction() {
    // Two closed portions lose 0.8 twips: 700.4 is needed.
    assert_eq!(first_line(&[true; 4], 700.5), "AB CD EF");
    assert_eq!(first_line(&[true; 4], 700.3), "AB CD");
}

#[test]
fn a_kerned_portion_keeps_its_width() {
    // `sonda176.py`; the letter-spaced ones are a declared lacuna.
    let line = shaped(&TEXTS, true)
        .with_portions(&[true; 4])
        .break_lines(701.0 / 20.0)
        .remove(0);
    assert_eq!(line.text, "AB CD");
}

#[test]
fn equal_runs_are_one_portion() {
    assert_eq!(first_line(&[false; 4], 701.0), "AB CD");
    assert_eq!(first_line(&[false; 4], 701.3), "AB CD EF");
    // One boundary: `AB CD ` is 500.8 and loses 0.8 too.
    assert_eq!(first_line(&[true, false, true, false], 700.5), "AB CD EF");
}

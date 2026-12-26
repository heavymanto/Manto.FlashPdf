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

//! L1 tests of the unit-domain exposure of the shaper output (task
//! T22g, I-05 amendment, ratifica differita): the glyph advances in
//! font units and the per-run units-per-em the placement law
//! consumes, plus the fold exemption for GPOS marks.
//!
//! Laws (verbale `TMP\t22\fix3\verbale-t22g-passo0.md`, sections 12
//! and 13; black-box evidence on the golden master, no LO source
//! read):
//!
//! - `GlyphData::advance_units`: the natural horizontal advance of
//!   the glyph in font units, straight from the face tables - the
//!   integer-pen and /W laws of T22g consume it;
//! - `ShapedText::run_units_per_em`: the units-per-em of the run's
//!   face, the denominator of the unit -> twip conversion;
//! - the T12e kern fold SKIPS zero-advance marks: a combining mark
//!   attached by GPOS keeps its x/y placement offsets. The golden
//!   master emits them as TJ adjustments; the fold used to absorb
//!   the x offset into the base advance, destroying it (probe
//!   `TMP\t22\fix3\gpos-probe.txt`, scratch evidence saved per the
//!   N3 rule).
//!
//! Expectations: `TMP\t22\fix3\lo-expectations.txt` SH-1/SH-2.
//!
//! RED stage: compile-time (`GlyphData::advance_units`,
//! `ShapedText::run_units_per_em`).

mod support;

use shaping::{ShapeRun, Shaper};
use support::{FaceSpec, face};

fn shape_one(spec: &FaceSpec, text: &str) -> shaping::ShapedText {
    Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
            face: face(spec),
            size_pt: 11.0,
            kern: false,
            tracking_pt: 0.0,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])
        .expect("the fixture face shapes")
}

#[test]
fn letters_expose_their_advance_in_font_units() {
    // SH-1: a 500-unit letter at 11 pt.
    let spec = FaceSpec::new().with_glyph('a', 500);
    let shaped = shape_one(&spec, "aa");
    assert_eq!(
        shaped.run_units_per_em(0),
        1000,
        "the run exposes its face's units per em"
    );
    let first = shaped.glyph(0);
    assert_eq!(first.advance_units, 500, "natural advance in font units");
    assert!(
        (first.advance_pt - 5.5).abs() < 1e-9,
        "the pt advance stays the natural one, got {}",
        first.advance_pt
    );
}

#[test]
fn gpos_marks_keep_their_placement_offsets() {
    // SH-2: base 'e' at 488 units, U+0300 a zero-advance mark the
    // fixture attaches with the LO-style offset (-94, -200) units
    // at 11 pt: -1.034 / -2.2.
    let spec = FaceSpec::new()
        .with_glyph('e', 488)
        .with_glyph('\u{0300}', 0)
        .with_mark_pair('e', '\u{0300}', -94, -200);
    let shaped = shape_one(&spec, "e\u{0300}");

    let base = shaped.glyph(0);
    assert_eq!(base.advance_units, 488, "the base keeps its units");
    assert!(
        (base.advance_pt - 5.368).abs() < 1e-9,
        "the base keeps its natural advance: the fold no longer absorbs the mark offset, got {}",
        base.advance_pt
    );
    assert!(base.x_offset_pt.abs() < 1e-9, "the base carries no offset");

    let mark = shaped.glyph(1);
    assert_eq!(mark.advance_units, 0, "the mark advances nothing");
    assert!(
        mark.advance_pt.abs() < 1e-9,
        "the mark advance is zero, got {}",
        mark.advance_pt
    );
    assert!(
        (mark.x_offset_pt - (-1.034)).abs() < 1e-9,
        "the mark keeps its GPOS x offset, got {}",
        mark.x_offset_pt
    );
    assert!(
        (mark.y_offset_pt - (-2.2)).abs() < 1e-9,
        "the mark keeps its GPOS y offset, got {}",
        mark.y_offset_pt
    );
}

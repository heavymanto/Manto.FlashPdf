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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the glyph ink law (I-04 amendment, task T27b, R-16):
//! `FontFace::glyph_ink` reads one character's cmap entry, its hmtx
//! advance and its glyf bounding box, all in em units — the raw
//! material of the math pen law (R-16 L7: the side bearings anchor
//! the pen, the ink spans close the gaps).
//!
//! - the ink box comes from the **outline** (glyf header), not from
//!   the hmtx side bearing: the fixture writes lsb 40 against a bbox
//!   starting at 128 and the law must read 128 (the engine fixtures
//!   keep lsb == ink_x0, so this suite is the only place the two
//!   come apart — the spread stays under the R-16 tolerance there);
//! - a **blank glyph** (empty outline, the space shape) has no box:
//!   its ink falls back to the [lsb, advance] span with y = 0 (the
//!   declared convention the math space atom follows);
//! - a character **off the cmap** has no ink at all: `None`, the
//!   math walk's unmapped-transparent regime;
//! - the **glyph id** is the cmap's, ascending with the codepoint.
//!
//! RED stage: compile-time — `GlyphInk` and `FontFace::glyph_ink` do
//! not exist yet (E0432/E0599).

mod support;

use fonts::{FontStore, FontStoreConfig, FontStyle, GlyphInk};
use support::{FontSpec, TempDir, ttf};

/// Opens a hermetic store (`include_system = false`) on one fixture
/// directory (the post_metrics pattern).
fn open_store(dir: &TempDir) -> FontStore {
    FontStore::open(&FontStoreConfig {
        extra_dirs: vec![dir.path().to_path_buf()],
        bundle_dir: None,
        include_system: false,
    })
    .expect("open must succeed when one valid font is indexed")
}

/// Loads the face of the single fixture family.
fn load_face(store: &FontStore) -> fonts::FontFace {
    let selected = store.select("ProbeFace", FontStyle::default());
    store
        .load(&selected)
        .expect("load must succeed on an indexed face")
}

/// The ink of an inked glyph is its outline box: the glyf header
/// bbox, not the hmtx side bearing (lsb 40 against a bbox at 128).
#[test]
fn outline_ink_reads_the_glyf_box() {
    let dir = TempDir::new("glyph-ink-outline");
    let spec = FontSpec {
        units_per_em: 2048,
        ..FontSpec::new("ProbeFace", "Regular")
    }
    .with_glyph('x', 1000, 40, 128, 896, -384, 896);
    dir.write("probe.ttf", &ttf(&spec));
    let store = open_store(&dir);
    let face = load_face(&store);

    assert_eq!(
        face.glyph_ink('x'),
        Some(GlyphInk {
            gid: 1,
            advance_em: 1000.0 / 2048.0,
            ink_x0_em: 128.0 / 2048.0,
            ink_x1_em: 896.0 / 2048.0,
            ink_y0_em: -384.0 / 2048.0,
            ink_y1_em: 896.0 / 2048.0,
        }),
        "the ink is the outline box in em units, advance from hmtx"
    );
}

/// A blank glyph (empty outline, the space shape) has no box: the
/// ink falls back to the [lsb, advance] span with a zero-height y.
#[test]
fn blank_glyph_inks_the_advance_span() {
    let dir = TempDir::new("glyph-ink-blank");
    let spec = FontSpec {
        units_per_em: 2048,
        ..FontSpec::new("ProbeFace", "Regular")
    }
    .with_blank_glyph(' ', 500, 25);
    dir.write("probe.ttf", &ttf(&spec));
    let store = open_store(&dir);
    let face = load_face(&store);

    assert_eq!(
        face.glyph_ink(' '),
        Some(GlyphInk {
            gid: 1,
            advance_em: 500.0 / 2048.0,
            ink_x0_em: 25.0 / 2048.0,
            ink_x1_em: 500.0 / 2048.0,
            ink_y0_em: 0.0,
            ink_y1_em: 0.0,
        }),
        "the blank law: ink = [lsb, advance], y = 0"
    );
}

/// A character off the cmap has no ink: `None` (the unmapped regime
/// of the math walk).
#[test]
fn unmapped_characters_return_none() {
    let dir = TempDir::new("glyph-ink-unmapped");
    let spec = FontSpec {
        units_per_em: 2048,
        ..FontSpec::new("ProbeFace", "Regular")
    }
    .with_glyph('x', 1000, 40, 128, 896, -384, 896);
    dir.write("probe.ttf", &ttf(&spec));
    let store = open_store(&dir);
    let face = load_face(&store);

    assert_eq!(face.glyph_ink('q'), None, "off the cmap, no ink");
}

/// The glyph id is the cmap's own: ascending with the codepoint, the
/// fixture builder's convention shared with the engine suite.
#[test]
fn glyph_ids_follow_the_codepoint_order() {
    let dir = TempDir::new("glyph-ink-gids");
    let spec = FontSpec {
        units_per_em: 2048,
        ..FontSpec::new("ProbeFace", "Regular")
    }
    .with_glyph('x', 1000, 40, 128, 896, -384, 896)
    .with_glyph('a', 900, 10, 100, 800, -100, 700);
    dir.write("probe.ttf", &ttf(&spec));
    let store = open_store(&dir);
    let face = load_face(&store);

    let a = face.glyph_ink('a').expect("'a' is mapped");
    let x = face.glyph_ink('x').expect("'x' is mapped");
    assert_eq!(a.gid, 1, "'a' (97) takes the first mapped id");
    assert_eq!(x.gid, 2, "'x' (120) takes the second");
    assert_eq!(a.advance_em, 900.0 / 2048.0);
}

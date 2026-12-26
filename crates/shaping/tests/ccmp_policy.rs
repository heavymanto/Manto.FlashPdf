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

//! L2 gate of the shaping feature policy (T22g, ratifica differita;
//! inverts the 11 Nov 2026 decision): the shaper keeps the golden
//! master's own GSUB defaults.
//!
//! `ccmp` stays ON: the reference decomposes the precomposed
//! letters. Cambria's `ccmp` splits "è" into the base `e` (the
//! plain-letter glyph, advance 999) plus a zero-advance combining
//! grave mark anchored by a negative x offset, exactly what every
//! LO reference of the corpus draws (black-box evidence
//! `TMP\t22\fix3\`: the probe matrix `loprobe.py` and the ToUnicode
//! census of the refs, where the mark cid is unmapped and the
//! cluster is covered by an `/Span<</ActualText>>` in the content
//! stream). The old premise ("the text channel would read eè") is
//! refuted: poppler extracts the NFC cluster from the ActualText
//! span.
//!
//! `liga` follows the reference too (same probe matrix): Calibri
//! ligates ("ti" is one glyph) but a TRACKED run (`w:spacing` != 0,
//! the corpus Title/Subtitle styles) is emitted without ligatures
//! by the reference in every face and style - so the shaper turns
//! `liga` off when the run carries tracking. Cambria never ligates
//! "ti" with or without tracking.
//!
//! Slow lane: compiled only with `--features bench` (Cambria and
//! Calibri are system fonts of the bench, not part of the repo).
//! CI runs without this feature.

#![cfg(feature = "bench")]

use fonts::{FontOrigin, FontStore, FontStoreConfig, FontStyle};
use shaping::{ShapeRun, Shaper};

const SIZE_PT: f64 = 11.0;

fn shaped(family: &str, text: &str, tracking_pt: f64) -> shaping::ShapedText {
    let store = FontStore::open(&FontStoreConfig {
        include_system: true,
        ..FontStoreConfig::default()
    })
    .expect("font store must open on the bench");
    let selected = store.select(family, FontStyle::default());
    assert!(
        !matches!(selected.origin, FontOrigin::LastResort),
        "{family} must be installed on the bench (T09 L3)"
    );
    let face = store.load(&selected).expect("the face must load");
    Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
            face,
            size_pt: SIZE_PT,
            kern: false,
            tracking_pt,
            scale_percent: 100,
            advance_tw: None,
            raise_tw: 0,
            box_size_pt: None,
            space_advance_em: None,
            compression_space_pt: None,
        }])
        .expect("shape must succeed on {family}")
}

#[test]
fn ccmp_decomposes_the_precomposed_grave_e_like_the_reference() {
    let decomposed = shaped("Cambria", "è", 0.0);
    assert_eq!(
        decomposed.glyph_count(),
        2,
        "the reference splits the precomposed letter into base plus mark"
    );
    let base = decomposed.glyph(0);
    let mark = decomposed.glyph(1);
    // The decomposition law the composition walks (compose.rs
    // `collect_glyphs`): the base carries an EMPTY cluster (no
    // ToUnicode entry of its own), the final member carries the
    // whole cluster text - the ActualText span source.
    assert_eq!(base.cluster, "", "the base shares the cluster");
    assert_eq!(mark.cluster, "è", "the final member covers the letter");
    // The mark: zero advance, anchored by its GPOS offset (the
    // pull-back the reference writes as a TJ number).
    assert!(
        mark.advance_pt.abs() < 1e-9,
        "the combining mark does not move the pen, got {}",
        mark.advance_pt
    );
    assert!(
        mark.x_offset_pt != 0.0,
        "the combining mark is anchored by a GPOS offset"
    );
    // The base reuses the plain-letter glyph: the reference's CMaps
    // map that cid to the plain "e" from its standalone uses.
    let plain = shaped("Cambria", "e", 0.0);
    assert_eq!(plain.glyph_count(), 1);
    assert_eq!(
        plain.glyph(0).id,
        base.id,
        "the base of the decomposition is the plain-letter glyph"
    );
    assert_eq!(
        plain.glyph(0).advance_pt,
        base.advance_pt,
        "the decomposition does not change the advance"
    );
}

#[test]
fn liga_ligates_calibri_but_not_a_tracked_run() {
    let untracked = shaped("Calibri", "ti", 0.0);
    assert_eq!(
        untracked.glyph_count(),
        1,
        "the reference ligates Calibri's 'ti' (gid415, the refs' own ToUnicode says 'ti')"
    );
    assert_eq!(untracked.glyph(0).cluster, "ti");

    // The Subtitle condition of the corpus: w:spacing 15 at 12 pt
    // is 0.75 pt of tracking per glyph.
    let tracked = shaped("Calibri", "ti", 0.75);
    assert_eq!(
        tracked.glyph_count(),
        2,
        "a tracked run is emitted without ligatures by the reference"
    );
    assert_eq!(tracked.glyph(0).cluster, "t");
    assert_eq!(tracked.glyph(1).cluster, "i");
}

#[test]
fn cambria_never_ligates_ti() {
    let untracked = shaped("Cambria", "ti", 0.0);
    assert_eq!(untracked.glyph_count(), 2);
    let tracked = shaped("Cambria", "ti", 0.75);
    assert_eq!(
        tracked.glyph_count(),
        2,
        "tracking only turns ligatures off, never on"
    );
}

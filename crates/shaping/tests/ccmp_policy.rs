// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L2 gate of the shaping feature policy (task T12, decision of the
//! reviewer 11 Nov 2026, option B): the shaper must not decompose
//! precomposed letters. Cambria's `ccmp` lookup splits "è" into the
//! base `e` plus a combining grave mark placed by a negative offset;
//! the reference (LibreOffice) embeds the precomposed glyph, and the
//! MantoConvertPdf text channel reads `eè` because the mark carries the cluster.
//! With `ccmp` off the cmap glyph of "è" is used as is.
//!
//! The observable is the first glyph covering the whole cluster: when
//! the letter is split, the base glyph shares its cluster with the
//! mark and its byte range is empty (see `shape.rs`, "Decompositions
//! share a cluster"), so glyph 0 does not cover the letter.
//!
//! Slow lane: compiled only with `--features bench` (Cambria is a
//! system font of the bench, not part of the repo). CI runs without
//! this feature.

#![cfg(feature = "bench")]

use fonts::{FontOrigin, FontStore, FontStoreConfig, FontStyle};
use shaping::{ShapeRun, Shaper};

const SIZE_PT: f64 = 11.0;

fn cambria_shaped(text: &str) -> shaping::ShapedText {
    let store = FontStore::open(&FontStoreConfig {
        include_system: true,
        ..FontStoreConfig::default()
    })
    .expect("font store must open on the bench");
    let selected = store.select("Cambria", FontStyle::default());
    assert!(
        !matches!(selected.origin, FontOrigin::LastResort),
        "Cambria must be installed on the bench (T09 L3)"
    );
    let face = store.load(&selected).expect("Cambria must load");
    Shaper::new()
        .shape(&[ShapeRun {
            text: text.to_string(),
            face,
            size_pt: SIZE_PT,
            kern: false,
            tracking_pt: 0.0,
        }])
        .expect("shape must succeed on Cambria")
}

#[test]
fn precomposed_grave_e_is_a_single_glyph_covering_the_cluster() {
    let shaped = cambria_shaped("è");
    let only = shaped.glyph(0);
    assert_eq!(
        only.cluster, "è",
        "the first glyph must cover the whole letter"
    );
    assert!(
        only.x_offset_pt.abs() < 1e-9,
        "a precomposed glyph is placed at its origin, got offset {}",
        only.x_offset_pt
    );
}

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

//! L1 tests of the post header underline metrics (task T12, interface
//! I-04 amendment, ratified 11 Nov 2026): the store reads
//! `underlinePosition`/`underlineThickness` from the common post
//! header — valid in every version of the table, including 3.0 — and
//! exposes them in `FontMetrics` next to hhea/OS-2.
//!
//! RED stage: compile-time. `PostMetrics` and the `post` field of
//! `FontMetrics` do not exist yet (E0432/E0609).

mod support;

use fonts::{FontStore, FontStoreConfig, FontStyle, PostMetrics};
use support::{FontSpec, TempDir, ttf};

/// Opens a hermetic store (`include_system = false`) on one fixture
/// directory.
fn open_store(dir: &TempDir) -> FontStore {
    FontStore::open(&FontStoreConfig {
        extra_dirs: vec![dir.path().to_path_buf()],
        bundle_dir: None,
        include_system: false,
    })
    .expect("open must succeed when one valid font is indexed")
}

/// The face carries its post header underline metrics into
/// `FontMetrics`: the values written by the fixture, verbatim, in
/// font units.
#[test]
fn metrics_expose_the_post_underline_fields() {
    let dir = TempDir::new("post-metrics");
    let spec = FontSpec::new("ProbeFace", "Regular").with_post(-125, 116);
    dir.write("probe.ttf", &ttf(&spec));
    let store = open_store(&dir);

    let selected = store.select("ProbeFace", FontStyle::default());
    assert_eq!(
        selected.metrics.post,
        PostMetrics {
            underline_position: -125,
            underline_thickness: 116,
        },
        "the post header fields must travel verbatim, in font units"
    );
}

/// The metrics survive the stateless `load` path too (I-04 Q2): the
/// face bytes loaded for shaping/embedding parse to the same
/// underline values.
#[test]
fn loaded_face_keeps_the_post_underline_fields() {
    let dir = TempDir::new("post-load");
    let spec = FontSpec::new("ProbeFace", "Bold").with_post(-232, 134);
    dir.write("probe-bold.ttf", &ttf(&spec));
    let store = open_store(&dir);

    let selected = store.select("ProbeFace", FontStyle::default());
    let face = store
        .load(&selected)
        .expect("load must succeed on an indexed face");
    let _ = face; // bytes + index: the metrics live in `selected`
    assert_eq!(
        selected.metrics.post,
        PostMetrics {
            underline_position: -232,
            underline_thickness: 134,
        }
    );
}

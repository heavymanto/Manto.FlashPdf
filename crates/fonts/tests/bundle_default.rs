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

//! T31a RED — the product bundle directory law (ADR-0018): the
//! production default binds the `fonts` subdirectory next to the
//! executable — the package layout that carries OpenSymbol (MPL-2.0)
//! — at the lowest precedence of the R-10 cascade. Pure directory
//! law; the end-to-end wiring lives in the `cli` suite
//! (`product_bundle.rs`).

// The support module carries builders the other fonts suites use;
// this suite only needs the temp-dir guard (the lint allowance is
// scoped to this binary, not the shared module).
#[allow(dead_code)]
mod support;

use fonts::{bundle_dir_under, default_bundle_dir};
use support::TempDir;

/// The `fonts` subdirectory of a base directory binds when present.
#[test]
fn bundle_dir_under_is_the_fonts_subdir_when_present() {
    let base = TempDir::new("bundle-under");
    std::fs::create_dir(base.path().join("fonts")).expect("create the fonts subdir");
    let bound = bundle_dir_under(base.path()).expect("the fonts subdir binds");
    assert_eq!(bound, base.path().join("fonts"));
}

/// Without the subdirectory nothing binds: the production cascade
/// stays exactly the pre-bundle one.
#[test]
fn bundle_dir_under_is_none_without_the_subdir() {
    let base = TempDir::new("bundle-none");
    assert!(
        bundle_dir_under(base.path()).is_none(),
        "no fonts subdir, no bundle"
    );
}

/// The production default is exe-relative whenever it binds: the
/// bound directory is always `<exe_dir>/fonts` and it exists.
#[test]
fn the_default_bundle_dir_is_exe_relative_when_bound() {
    if let Some(dir) = default_bundle_dir() {
        let exe_dir = std::env::current_exe()
            .expect("current exe")
            .parent()
            .expect("exe has a parent")
            .to_path_buf();
        assert_eq!(dir, exe_dir.join("fonts"));
        assert!(dir.is_dir(), "a bound bundle dir exists");
    }
}

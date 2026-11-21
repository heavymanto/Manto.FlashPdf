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

//! L3 corpus check of `ooxml-pkg` (task T05 — verify): open every
//! `.docx` of the testbench corpus and confirm the package layer
//! accepts it, finds its main document part and serves its bytes.
//!
//! Slow lane (plan §5): compiled only with `--features bench`, run
//! on the local bench only — the testbench tree lives outside the
//! repository (AGENTS.md). CI runs the workspace without this
//! feature.

#![cfg(feature = "bench")]

use std::path::{Path, PathBuf};

use ooxml_pkg::Package;

/// The four corpus tiers certified at T04 (manifest per tier).
const TIERS: &[&str] = &["features", "synthetic", "laundered", "stress"];

/// The testbench corpus: `<repo>/../../../testbench/corpus`.
fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench/corpus")
        .canonicalize()
        .expect("testbench corpus not found: expected the repo-inside-root layout")
}

fn docx_files(tier: &str) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(corpus_root().join(tier))
        .unwrap_or_else(|err| panic!("cannot read tier '{tier}': {err}"))
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
        })
        .collect();
    files.sort();
    files
}

#[test]
fn corpus_opens_and_exposes_the_document_part() {
    let mut opened = 0usize;
    for tier in TIERS {
        let files = docx_files(tier);
        assert!(
            !files.is_empty(),
            "tier '{tier}' has no .docx files: corpus not initialized?"
        );
        for path in files {
            let package = Package::open(&path)
                .unwrap_or_else(|err| panic!("{}: failed to open: {err}", path.display()));
            let document = package
                .document_part()
                .unwrap_or_else(|| panic!("{}: no document part", path.display()));
            let bytes = package.read_part(&document.name).unwrap_or_else(|err| {
                panic!("{}: cannot read '{}': {err}", path.display(), document.name)
            });
            assert!(
                !bytes.is_empty(),
                "{}: document part is empty",
                path.display()
            );
            opened += 1;
        }
    }
    // T04 certified 78 documents across the four tiers (15 + 50 +
    // 10 + 3). A smaller count means the corpus moved: re-base this
    // check together with the bench, never silently (Sacra 5).
    assert!(
        opened >= 78,
        "expected at least 78 corpus documents, opened {opened}"
    );
}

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

//! License surface of the product (ADR-0016): the whole workspace is
//! AGPL-3.0-only. The guarantee is mechanical, not conventional: every
//! Rust source in `crates/` carries the AGPL header, the workspace
//! manifest declares the SPDX expression, the official license text
//! ships as `LICENSE` in the repository root, and both READMEs (EN/IT)
//! carry the AGPL badge. Born with the T14c-style relicense sweep:
//! RED = the old MPL-2.0 world, GREEN = the swept tree.

use std::fs;
use std::path::{Path, PathBuf};

/// The SPDX line every source file must carry.
const AGPL_SPDX: &str = "SPDX-License-Identifier: AGPL-3.0-only";

fn git_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .expect("crate manifest sits two levels below the workspace root")
        .to_path_buf()
}

/// Deterministic walk of every `.rs` under `crates/` (sorted, no
/// target/ can appear there: the build cache lives outside the repo).
fn rust_sources(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.join("crates")];
    while let Some(dir) = stack.pop() {
        let mut entries: Vec<PathBuf> = fs::read_dir(&dir)
            .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
            .map(|e| e.unwrap().path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }
    out
}

#[test]
fn every_rust_source_carries_the_agpl_header() {
    let sources = rust_sources(&git_root());
    assert!(
        !sources.is_empty(),
        "no Rust sources found: the walk root is wrong"
    );
    let missing: Vec<String> = sources
        .iter()
        .filter_map(|path| {
            let text =
                fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            (!text.contains(AGPL_SPDX)).then(|| path.display().to_string())
        })
        .collect();
    assert!(
        missing.is_empty(),
        "{} of {} Rust sources without the AGPL-3.0-only header (ADR-0016):\n{}",
        missing.len(),
        sources.len(),
        missing.join("\n")
    );
}

#[test]
fn workspace_manifest_declares_agpl_only() {
    let text = fs::read_to_string(git_root().join("Cargo.toml")).expect("workspace Cargo.toml");
    assert!(
        text.contains("license = \"AGPL-3.0-only\""),
        "the workspace license field must be AGPL-3.0-only (ADR-0016)"
    );
}

#[test]
fn official_agpl_license_text_ships_in_the_repository_root() {
    let text = fs::read_to_string(git_root().join("LICENSE"))
        .expect("LICENSE file in the repository root (ADR-0016)");
    assert!(
        text.trim_start()
            .starts_with("GNU AFFERO GENERAL PUBLIC LICENSE"),
        "LICENSE must be the official AGPL text, not a summary"
    );
    assert!(
        text.contains("Version 3, 19 November 2007"),
        "LICENSE must be AGPL version 3"
    );
    assert!(
        text.contains("13. Remote Network Interaction"),
        "LICENSE must carry the network clause of the AGPL"
    );
}

#[test]
fn both_readmes_carry_the_agpl_badge() {
    // The README punch-up (3 Dec 2026, `75da563`) replaced the
    // shields.io badges with the local `docs/img/badges/*.svg` set:
    // the license badge is now `license.svg` and the declaration
    // lives in the prose ("AGPL-3.0-only", both languages) beside
    // the LICENSE link. The law is unchanged - both READMEs declare
    // the AGPL license - only the badge format moved.
    for name in ["README.md", "README.it.md"] {
        let text = fs::read_to_string(git_root().join(name))
            .unwrap_or_else(|e| panic!("read {name}: {e}"));
        assert!(
            text.contains("AGPL-3.0"),
            "{name} must declare the AGPL-3.0 license"
        );
        assert!(
            !text.contains("MPL--2.0"),
            "{name} still carries the old MPL-2.0 badge"
        );
    }
}

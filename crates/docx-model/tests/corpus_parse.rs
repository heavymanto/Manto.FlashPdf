// This Source Code Form is subject to the terms of the Mozilla Public
// License, as v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L3 corpus robustness of the parser (task T07): every `.docx`
//! of the testbench corpus parses without error and without panic
//! (plan par. 13.2-5: a valid file is never refused; what is not
//! supported becomes an `UnsupportedFeature`, not an error).
//!
//! Slow lane: `--features bench`, local bench only, like the T05
//! corpus check of `ooxml-pkg`.

#![cfg(feature = "bench")]

use std::path::{Path, PathBuf};

use docx_model::parse;
use ooxml_pkg::Package;

const TIERS: &[&str] = &["features", "synthetic", "laundered", "stress", "real"];

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench/corpus")
        .canonicalize()
        .expect("testbench corpus not found")
}

#[test]
fn whole_corpus_parses_without_error() {
    let mut parsed = 0usize;
    let mut unsupported_total = 0usize;
    for tier in TIERS {
        let directory = corpus_root().join(tier);
        let Ok(entries) = fs_err_read_dir(&directory) else {
            continue;
        };
        for path in entries {
            if path
                .extension()
                .is_none_or(|ext| !ext.eq_ignore_ascii_case("docx"))
            {
                continue;
            }
            let package = Package::open(&path)
                .unwrap_or_else(|err| panic!("{}: open failed: {err}", path.display()));
            let document = parse(&package).unwrap_or_else(|err| {
                panic!(
                    "{}: parse failed (a valid file is never refused): {err}",
                    path.display()
                )
            });
            assert!(
                !document.sections.is_empty(),
                "{}: sections must never be empty",
                path.display()
            );
            unsupported_total += document.unsupported_features().len();
            parsed += 1;
        }
    }
    // T04 certified 78 documents (15 + 50 + 10 + 3); the real tier
    // may add more. Fewer than 78 means the corpus moved: re-base
    // together with the bench, never silently (Sacra 5).
    assert!(
        parsed >= 78,
        "expected at least 78 corpus documents, parsed {parsed}"
    );
    eprintln!("corpus robustness: {parsed} documents, {unsupported_total} unsupported features");
}

fn fs_err_read_dir(directory: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        files.push(entry?.path());
    }
    files.sort();
    Ok(files)
}

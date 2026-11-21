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

//! L3 corpus robustness of the style resolution (task T08): every
//! `.docx` of the testbench corpus opens its styles, resolves every
//! paragraph and every run without error and without panic (plan
//! par. 13.2-5; I-03: a valid file is never refused - what cannot
//! resolve becomes a note in the report, never an error).
//!
//! The runs nested in hyperlinks are resolved too: I-03 keeps the
//! resolver pure, the caller walks the content tree.
//!
//! Slow lane: `--features bench`, local bench only, like the T07
//! corpus check of `docx-model`.

#![cfg(feature = "bench")]

use std::path::{Path, PathBuf};

use docx_model::parse;
use docx_model::{Block, Document, Paragraph, Run, RunContent};
use docx_styles::Styles;
use ooxml_pkg::Package;

const TIERS: &[&str] = &["features", "synthetic", "laundered", "stress", "real"];

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench/corpus")
        .canonicalize()
        .expect("testbench corpus not found")
}

#[test]
fn whole_corpus_resolves_without_error() {
    let mut resolved = 0usize;
    let mut paragraphs = 0usize;
    let mut runs = 0usize;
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
            let document = parse(&package)
                .unwrap_or_else(|err| panic!("{}: parse failed: {err}", path.display()));
            let styles = Styles::from_package(&package).unwrap_or_else(|err| {
                panic!(
                    "{}: styles failed (a valid file is never refused): {err}",
                    path.display()
                )
            });
            resolve_document(&document, &styles);
            paragraphs += document
                .sections
                .iter()
                .flat_map(|section| &section.body)
                .filter(|block| matches!(block, Block::Paragraph(_)))
                .count();
            runs += count_runs(&document);
            resolved += 1;
        }
    }
    // T04 certified 78 documents (15 + 50 + 10 + 3); the real tier
    // may add more. Fewer than 78 means the corpus moved: re-base
    // together with the bench, never silently (Sacra 5).
    assert!(
        resolved >= 78,
        "expected at least 78 corpus documents, resolved {resolved}"
    );
    eprintln!("corpus resolution: {resolved} documents, {paragraphs} paragraphs, {runs} runs");
}

/// Resolve every paragraph and run of a document: never panics,
/// never errors (I-03 - the notes live in the report).
fn resolve_document(document: &Document, styles: &Styles) {
    for block in document.sections.iter().flat_map(|s| &s.body) {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        let _props = styles.resolve_paragraph(paragraph);
        for run in &paragraph.runs {
            resolve_run_tree(styles, paragraph, run);
        }
    }
}

/// One run, then the runs nested in its hyperlinks (the caller
/// walks the tree, I-03).
fn resolve_run_tree(styles: &Styles, paragraph: &Paragraph, run: &Run) {
    let _resolved = styles.resolve_run(paragraph, run);
    for content in &run.content {
        if let RunContent::Hyperlink(hyperlink) = content {
            for nested in &hyperlink.runs {
                resolve_run_tree(styles, paragraph, nested);
            }
        }
    }
}

fn count_runs(document: &Document) -> usize {
    document
        .sections
        .iter()
        .flat_map(|section| &section.body)
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph),
            _ => None,
        })
        .flat_map(|paragraph| &paragraph.runs)
        .map(run_tree_size)
        .sum()
}

fn run_tree_size(run: &Run) -> usize {
    1 + run
        .content
        .iter()
        .filter_map(|content| match content {
            RunContent::Hyperlink(hyperlink) => Some(&hyperlink.runs),
            _ => None,
        })
        .flat_map(|runs| runs.iter().map(run_tree_size))
        .sum::<usize>()
}

fn fs_err_read_dir(directory: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(directory)? {
        files.push(entry?.path());
    }
    files.sort();
    Ok(files)
}

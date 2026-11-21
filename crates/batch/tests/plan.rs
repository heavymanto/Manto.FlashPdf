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

//! L1 tests of the discovery and planning side of the batch (task
//! T13, interface I-09; realigned to the contract by the micro-task
//! T13a after the review finding M1): only `.docx` files
//! (case-insensitive extension), zero results as an empty plan, the
//! missing root as a typed error, lexicographic ordering for
//! directories versus caller order for explicit files, opt-in
//! recursion, name patterns, the separate-file output paths, the
//! skip/overwrite planning and the output mode carried by the plan.
//!
//! RED stage: compile-time. The `batch` contract types do not exist
//! yet (E0432).

use std::fs;
use std::path::PathBuf;

use batch::{BatchOptions, ExistingFiles, FileAction, InputSpec, OutputMode, Pattern, plan};

// The fixture helpers of the engine L1 suite (TempDir side only
// here): shared via #[path], Sacra 8.
#[path = "../../engine/tests/support/mod.rs"]
mod support;

use support::TempDir;

fn directory_options(root: PathBuf) -> BatchOptions {
    BatchOptions {
        input: InputSpec::Directory {
            root,
            pattern: None,
            recursive: false,
        },
        output: OutputMode::SeparateFiles {
            dir: PathBuf::from("pdf"),
        },
        existing: ExistingFiles::Overwrite,
        dry_run: false,
    }
}

fn touch(dir: &TempDir, name: &str) {
    dir.write(name, b"fixture bytes");
}

#[test]
fn discovery_finds_only_docx_files() {
    let dir = TempDir::new("only-docx");
    touch(&dir, "a.docx");
    touch(&dir, "b.txt");
    touch(&dir, "c.DOCX");
    touch(&dir, "d.pdf");

    let planned = plan(&directory_options(dir.path().to_path_buf())).expect("the plan builds");
    let names: Vec<String> = planned
        .entries
        .iter()
        .map(|entry| {
            entry
                .input
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        names,
        vec!["a.docx", "c.DOCX"],
        "the .docx filter is case-insensitive"
    );
}

#[test]
fn zero_matches_yield_an_empty_plan() {
    let dir = TempDir::new("zero");
    touch(&dir, "notes.txt");

    let planned = plan(&directory_options(dir.path().to_path_buf())).expect("an empty plan is Ok");
    assert!(planned.entries.is_empty(), "no error, no entries");
}

#[test]
fn a_missing_root_is_a_typed_error() {
    let dir = TempDir::new("missing-root");
    let missing = dir.path().join("nowhere");
    let error = plan(&directory_options(missing.clone())).expect_err("a missing root fails");
    match error {
        batch::BatchError::InvalidRoot(path) => assert_eq!(
            path, missing,
            "the typed error carries the offending path (I-09)"
        ),
        other => panic!("unexpected error: {other:?}"),
    }
}

#[test]
fn directory_discovery_sorts_lexicographically() {
    let dir = TempDir::new("sorted");
    // Created in non-alphabetical order on purpose: the plan order
    // must not depend on the filesystem readdir order.
    touch(&dir, "zeta.docx");
    touch(&dir, "alpha.docx");
    touch(&dir, "mid.docx");

    let planned = plan(&directory_options(dir.path().to_path_buf())).expect("the plan builds");
    let names: Vec<String> = planned
        .entries
        .iter()
        .map(|entry| {
            entry
                .input
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, vec!["alpha.docx", "mid.docx", "zeta.docx"]);
}

#[test]
fn explicit_files_keep_the_caller_order() {
    let dir = TempDir::new("explicit");
    touch(&dir, "zeta.docx");
    touch(&dir, "alpha.docx");

    let options = BatchOptions {
        input: InputSpec::Files(vec![
            dir.path().join("zeta.docx"),
            dir.path().join("alpha.docx"),
        ]),
        output: OutputMode::SeparateFiles {
            dir: PathBuf::from("pdf"),
        },
        existing: ExistingFiles::Overwrite,
        dry_run: false,
    };
    let planned = plan(&options).expect("the plan builds");
    let names: Vec<String> = planned
        .entries
        .iter()
        .map(|entry| {
            entry
                .input
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(
        names,
        vec!["zeta.docx", "alpha.docx"],
        "the drag&drop order is the merge order"
    );
}

#[test]
fn recursion_is_opt_in() {
    let dir = TempDir::new("recursion");
    touch(&dir, "top.docx");
    let nested = dir.path().join("nested");
    fs::create_dir_all(&nested).expect("create nested dir");
    fs::write(nested.join("deep.docx"), b"fixture bytes").expect("write nested fixture");

    let flat = plan(&directory_options(dir.path().to_path_buf())).expect("flat plan");
    assert_eq!(flat.entries.len(), 1, "no recursion by default");

    let mut options = directory_options(dir.path().to_path_buf());
    options.input = InputSpec::Directory {
        root: dir.path().to_path_buf(),
        pattern: None,
        recursive: true,
    };
    let deep = plan(&options).expect("recursive plan");
    assert_eq!(deep.entries.len(), 2, "recursion descends");
}

#[test]
fn patterns_filter_by_file_name() {
    let dir = TempDir::new("pattern");
    touch(&dir, "weekly-report.docx");
    touch(&dir, "report1.docx");
    touch(&dir, "notes.docx");

    let mut options = directory_options(dir.path().to_path_buf());
    options.input = InputSpec::Directory {
        root: dir.path().to_path_buf(),
        pattern: Some(Pattern::new("*report*").expect("valid pattern")),
        recursive: false,
    };
    let planned = plan(&options).expect("the plan builds");
    let names: Vec<String> = planned
        .entries
        .iter()
        .map(|entry| {
            entry
                .input
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(names, vec!["report1.docx", "weekly-report.docx"]);
}

#[test]
fn separate_files_target_the_pdf_stem_in_the_output_dir() {
    let dir = TempDir::new("stems");
    touch(&dir, "a.docx");
    let out = dir.path().join("out");

    let mut options = directory_options(dir.path().to_path_buf());
    options.output = OutputMode::SeparateFiles { dir: out.clone() };
    let planned = plan(&options).expect("the plan builds");
    assert_eq!(planned.entries.len(), 1);
    assert_eq!(planned.entries[0].output, out.join("a.pdf"));
}

#[test]
fn existing_outputs_are_planned_as_skip_or_overwrite() {
    let dir = TempDir::new("existing");
    touch(&dir, "a.docx");
    touch(&dir, "a.pdf");
    let out = dir.path().to_path_buf();

    let mut skip = directory_options(dir.path().to_path_buf());
    skip.output = OutputMode::SeparateFiles { dir: out.clone() };
    skip.existing = ExistingFiles::Skip;
    let planned = plan(&skip).expect("the skip plan builds");
    assert!(matches!(
        planned.entries[0].action,
        FileAction::SkipExisting
    ));

    let mut overwrite = directory_options(dir.path().to_path_buf());
    overwrite.output = OutputMode::SeparateFiles { dir: out };
    overwrite.existing = ExistingFiles::Overwrite;
    let planned = plan(&overwrite).expect("the overwrite plan builds");
    assert!(matches!(
        planned.entries[0].action,
        FileAction::OverwriteExisting
    ));

    // A missing output is a plain write either way.
    touch(&dir, "b.docx");
    let planned = plan(&skip).expect("the skip plan builds");
    let b = planned
        .entries
        .iter()
        .find(|entry| entry.input.file_name().unwrap() == "b.docx")
        .expect("b is planned");
    assert!(matches!(b.action, FileAction::Write));
}

#[test]
fn the_plan_records_the_dry_run_flag() {
    let dir = TempDir::new("dryflag");
    touch(&dir, "a.docx");

    let mut options = directory_options(dir.path().to_path_buf());
    options.dry_run = true;
    let planned = plan(&options).expect("the plan builds");
    assert!(planned.dry_run, "the plan carries the dry-run flag");
}

/// The plan carries the whole `OutputMode` (I-09), not a bare merge
/// path: `run` must be able to tell "one shared output" from the
/// separate-file mode on the plan alone.
#[test]
fn the_plan_carries_the_output_mode() {
    let dir = TempDir::new("plan-output");
    touch(&dir, "a.docx");

    let mut options = directory_options(dir.path().to_path_buf());
    options.output = OutputMode::Merge {
        file: PathBuf::from("out/merged.pdf"),
    };
    let planned: batch::BatchPlan = plan(&options).expect("the plan builds");
    assert!(matches!(planned.output, OutputMode::Merge { .. }));
}

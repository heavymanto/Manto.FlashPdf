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

//! L1 tests of the execution side of the batch (task T13, interface
//! I-09; realigned to the contract by the micro-task T13a after the
//! review finding M1): one PDF per file, the merged PDF in plan
//! order with the summed page count, the dry-run that touches
//! nothing, the per-file failure that does not abort, the skipped
//! output left alone, the progress events and the per-row fallback
//! decision.
//!
//! RED stage: compile-time. The `batch` contract types do not exist
//! yet (E0432).
//!
//! Hermetic by construction: the injected engine sees only the
//! fixture font directory (no system fonts).

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;

use batch::{
    BatchEvent, BatchOptions, ExistingFiles, FileStatus, InputSpec, OutputMode, Pattern, plan, run,
};
use docx_model::Feature;
use engine::{Engine, EngineOptions, FallbackDecision};

#[path = "../../engine/tests/support/mod.rs"]
mod support;

use support::{
    TABLE_BODY, TempDir, font_config, write_docx, write_docx_with_body, write_probe_font,
};

/// A fixture directory with the probe font and `names.len()` docx
/// files, plus the engine over it.
fn batch_fixture(tag: &str, names: &[&str], paragraphs: &[&str]) -> (TempDir, Engine) {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    for name in names {
        write_docx(&dir, name, paragraphs);
    }
    let options = EngineOptions {
        fonts: font_config(&dir),
    };
    let engine = Engine::new(&options).expect("the hermetic engine builds");
    (dir, engine)
}

fn separate_options(root: PathBuf, out: PathBuf) -> BatchOptions {
    BatchOptions {
        input: InputSpec::Directory {
            root,
            pattern: None,
            recursive: false,
        },
        output: OutputMode::SeparateFiles { dir: out },
        existing: ExistingFiles::Overwrite,
        dry_run: false,
    }
}

fn merge_options(root: PathBuf, file: PathBuf) -> BatchOptions {
    BatchOptions {
        input: InputSpec::Directory {
            root,
            pattern: None,
            recursive: false,
        },
        output: OutputMode::Merge { file },
        existing: ExistingFiles::Overwrite,
        dry_run: false,
    }
}

/// Records the event kinds, in order (single-threaded recorder).
#[derive(Default)]
struct Recorder {
    seen: RefCell<Vec<String>>,
}

impl batch::Progress for Recorder {
    fn event(&self, event: BatchEvent) {
        let label = match event {
            // `total` is the plan size (I-09): the GUI progress bar
            // needs the denominator on the very first event.
            BatchEvent::Started { index, total, .. } => format!("started:{index}/{total}"),
            BatchEvent::Converted { index, .. } => format!("converted:{index}"),
            BatchEvent::Failed { index, .. } => format!("failed:{index}"),
            BatchEvent::Skipped { index } => format!("skipped:{index}"),
            BatchEvent::Merged { .. } => "merged".to_string(),
        };
        self.seen.borrow_mut().push(label);
    }
}

/// Records the rendered error of every `Failed` event: pins that the
/// event carries the typed `EngineError` (I-09), not a pre-formatted
/// string.
#[derive(Default)]
struct FailureRecorder {
    failures: RefCell<Vec<String>>,
}

impl batch::Progress for FailureRecorder {
    fn event(&self, event: BatchEvent) {
        if let BatchEvent::Failed { error, .. } = event {
            self.failures.borrow_mut().push(error.to_string());
        }
    }
}

fn pages_of(report: &batch::BatchReport, name: &str) -> usize {
    let row = report
        .rows
        .iter()
        .find(|row| row.input.file_name().unwrap() == name)
        .unwrap_or_else(|| panic!("no row for {name}"));
    match &row.status {
        FileStatus::Converted { pages, .. } => *pages,
        other => panic!("{name} did not convert: {other:?}"),
    }
}

#[test]
fn run_writes_one_pdf_per_file() {
    let (dir, engine) = batch_fixture("separate", &["a.docx", "b.docx"], &["Hello world"]);
    let out = dir.path().join("pdf");
    let planned =
        plan(&separate_options(dir.path().to_path_buf(), out.clone())).expect("the plan builds");

    let report = run(&engine, &planned, &Recorder::default()).expect("the batch runs");
    assert_eq!(report.rows.len(), 2);
    for name in ["a.pdf", "b.pdf"] {
        let bytes = fs::read(out.join(name)).unwrap_or_else(|_| panic!("{name} must exist"));
        assert!(bytes.starts_with(b"%PDF-"), "{name} must be a PDF");
    }
    assert!(pages_of(&report, "a.docx") >= 1);
    assert!(pages_of(&report, "b.docx") >= 1);
    assert!(report.merged.is_none());
}

#[test]
fn run_merges_into_a_single_pdf_in_plan_order() {
    let (dir, engine) = batch_fixture(
        "merge",
        &["a.docx", "b.docx"],
        &["Hello world", "Second paragraph", "Third paragraph"],
    );
    let merged_path = dir.path().join("merged.pdf");
    let planned = plan(&merge_options(
        dir.path().to_path_buf(),
        merged_path.clone(),
    ))
    .expect("the plan builds");

    let report = run(&engine, &planned, &Recorder::default()).expect("the batch runs");
    let summary = report
        .merged
        .as_ref()
        .expect("the merge summary is present");
    assert_eq!(summary.file, merged_path);
    assert_eq!(summary.files, 2);
    let bytes = fs::read(&merged_path).expect("the merged PDF is written");
    assert!(bytes.starts_with(b"%PDF-"));
    assert_eq!(
        summary.pages,
        pages_of(&report, "a.docx") + pages_of(&report, "b.docx"),
        "the merged page count is the sum, in plan order"
    );
}

#[test]
fn dry_run_converts_and_writes_nothing() {
    let (dir, engine) = batch_fixture("dry", &["a.docx"], &["Hello world"]);
    let out = dir.path().join("pdf");
    let mut options = separate_options(dir.path().to_path_buf(), out.clone());
    options.dry_run = true;
    let planned = plan(&options).expect("the dry plan builds");

    let recorder = Recorder::default();
    let report = run(&engine, &planned, &recorder).expect("the dry batch runs");
    assert!(!out.join("a.pdf").is_file(), "nothing is written");
    assert!(matches!(report.rows[0].status, FileStatus::Planned));
    // A dry-run row never composes: the decision stays the default
    // (I-09 errata, clarification 3).
    assert!(matches!(report.rows[0].decision, FallbackDecision::Convert));
    assert!(
        recorder.seen.borrow().is_empty(),
        "a dry run emits no progress events"
    );
}

#[test]
fn a_failing_file_does_not_abort_the_batch() {
    let dir = TempDir::new("failing");
    write_probe_font(&dir);
    let good = write_docx(&dir, "good.docx", &["Hello world"]);
    let corrupt = dir.write("corrupt.docx", b"not a zip at all");
    let options = EngineOptions {
        fonts: font_config(&dir),
    };
    let engine = Engine::new(&options).expect("the hermetic engine builds");

    // Explicit order: the corrupt file comes first.
    let options = BatchOptions {
        input: InputSpec::Files(vec![corrupt, good]),
        output: OutputMode::SeparateFiles {
            dir: dir.path().join("pdf"),
        },
        existing: ExistingFiles::Overwrite,
        dry_run: false,
    };
    let planned = plan(&options).expect("the plan builds");
    let recorder = FailureRecorder::default();
    let report = run(&engine, &planned, &recorder).expect("the batch still runs");

    assert!(matches!(report.rows[0].status, FileStatus::Failed(_)));
    assert!(matches!(
        report.rows[1].status,
        FileStatus::Converted { .. }
    ));
    // A failed row has no composed document: the decision stays the
    // default (I-09 errata, clarification 3).
    assert!(matches!(report.rows[0].decision, FallbackDecision::Convert));
    // The event carries the typed EngineError (I-09): its Display
    // names the failing stage, not a bare string.
    let failures = recorder.failures.borrow().clone();
    assert_eq!(failures.len(), 1, "one failed event");
    assert!(
        failures[0].contains("does not open"),
        "the typed error speaks: {}",
        failures[0]
    );
    assert!(
        dir.path().join("pdf").join("good.pdf").is_file(),
        "the good file is converted after the failure"
    );
}

#[test]
fn skipped_outputs_are_left_alone() {
    let (dir, engine) = batch_fixture("skip", &["a.docx"], &["Hello world"]);
    let out = dir.path().join("pdf");
    fs::create_dir_all(&out).expect("create the output dir");
    fs::write(out.join("a.pdf"), b"OLD CONTENT").expect("seed the existing output");

    let mut options = separate_options(dir.path().to_path_buf(), out.clone());
    options.existing = ExistingFiles::Skip;
    let planned = plan(&options).expect("the plan builds");
    let recorder = Recorder::default();
    let report = run(&engine, &planned, &recorder).expect("the batch runs");

    assert_eq!(
        fs::read(out.join("a.pdf")).expect("the old file is still there"),
        b"OLD CONTENT",
        "a skipped output is not touched"
    );
    assert!(matches!(report.rows[0].status, FileStatus::Skipped));
    assert_eq!(recorder.seen.borrow().clone(), vec!["skipped:0"]);
}

#[test]
fn progress_sees_every_file_in_order() {
    let (dir, engine) = batch_fixture("progress", &["a.docx", "b.docx"], &["Hello world"]);
    let out = dir.path().join("pdf");
    let planned = plan(&separate_options(dir.path().to_path_buf(), out)).expect("the plan builds");

    let recorder = Recorder::default();
    run(&engine, &planned, &recorder).expect("the batch runs");
    assert_eq!(
        recorder.seen.borrow().clone(),
        vec!["started:0/2", "converted:0", "started:1/2", "converted:1"],
        "one start (with the plan total) and one outcome per entry, in plan order"
    );
}

#[test]
fn an_empty_plan_runs_to_an_empty_report() {
    let (dir, engine) = batch_fixture("empty", &[], &["Hello world"]);
    let out = dir.path().join("pdf");
    let planned = plan(&separate_options(dir.path().to_path_buf(), out)).expect("the plan builds");
    assert!(planned.entries.is_empty());

    let report = run(&engine, &planned, &Recorder::default()).expect("the empty batch runs");
    assert!(report.rows.is_empty());
    assert!(report.merged.is_none());
}

/// The pattern filter reaches the run too: only the matching files
/// are converted (here the plan side already froze the semantics;
/// this pins the end-to-end wiring).
#[test]
fn the_pattern_filter_reaches_the_run() {
    let (dir, engine) = batch_fixture(
        "filtered",
        &["keep-report.docx", "drop-notes.docx"],
        &["Hello world"],
    );
    let out = dir.path().join("pdf");
    let options = BatchOptions {
        input: InputSpec::Directory {
            root: dir.path().to_path_buf(),
            pattern: Some(Pattern::new("*report*").expect("valid pattern")),
            recursive: false,
        },
        output: OutputMode::SeparateFiles { dir: out.clone() },
        existing: ExistingFiles::Overwrite,
        dry_run: false,
    };
    let planned = plan(&options).expect("the plan builds");
    run(&engine, &planned, &Recorder::default()).expect("the batch runs");

    assert!(out.join("keep-report.pdf").is_file());
    assert!(!out.join("drop-notes.pdf").is_file());
}

/// The report carries the fallback decision of every row (I-09,
/// `FileReport.decision`): a plain document converts, a document
/// with a table reports the fallback with its reasons. The decision
/// produced by `engine.compose` is not discarded.
#[test]
fn the_report_carries_the_fallback_decision_per_row() {
    let dir = TempDir::new("decision");
    write_probe_font(&dir);
    write_docx(&dir, "plain.docx", &["Hello world"]);
    write_docx_with_body(&dir, "table.docx", TABLE_BODY);
    let options = EngineOptions {
        fonts: font_config(&dir),
    };
    let engine = Engine::new(&options).expect("the hermetic engine builds");

    let options = BatchOptions {
        input: InputSpec::Files(vec![
            dir.path().join("plain.docx"),
            dir.path().join("table.docx"),
        ]),
        output: OutputMode::SeparateFiles {
            dir: dir.path().join("pdf"),
        },
        existing: ExistingFiles::Overwrite,
        dry_run: false,
    };
    let planned = plan(&options).expect("the plan builds");
    let report = run(&engine, &planned, &Recorder::default()).expect("the batch runs");

    assert_eq!(report.rows.len(), 2);
    assert!(matches!(report.rows[0].decision, FallbackDecision::Convert,));
    match &report.rows[1].decision {
        FallbackDecision::Fallback(reasons) => assert!(
            reasons
                .iter()
                .any(|reason| matches!(reason.feature, Feature::Table)),
            "the table shows in the reasons: {reasons:?}"
        ),
        other => panic!("the table document must recommend the fallback: {other:?}"),
    }
}

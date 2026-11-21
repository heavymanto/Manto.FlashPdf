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

//! L1 regression pins of the parallel batch (task T14b, ADR-0011):
//! the invariants the ratified design keeps while `run` draws its
//! workers from the rayon pool. They pass on the sequential run of
//! T13/T14 and MUST stay green through the parallel rewrite:
//!
//! - the progress events arrive in plan order, one Started + one
//!   outcome per entry, exactly like the sequential run (D2);
//! - every event is emitted from one thread - the caller's: the
//!   trait carries no Send + Sync bound and no GUI marshalling
//!   burden (D2, I-13 untouched);
//! - rows, merged pages and failure isolation keep the I-09
//!   contract (D3, D4);
//! - the entries that need no engine work interleave in order with
//!   the converted ones (D6).
//!
//! These are characterization pins, not a RED: the parallel rewrite
//! is a behavior-preserving refactor on this surface, certified by
//! these tests plus the byte-identity gate over the corpus.

use std::cell::RefCell;
use std::fs;
use std::path::PathBuf;
use std::thread::ThreadId;

use batch::{
    BatchError, BatchEvent, BatchOptions, ExistingFiles, FileStatus, InputSpec, OutputMode, plan,
    run,
};
use engine::{Engine, EngineOptions, FallbackDecision};

#[path = "../../engine/tests/support/mod.rs"]
mod support;

use support::{TempDir, font_config, write_docx, write_probe_font};

// ------------------------------------------------------------- helpers

/// A fixture directory with the probe font, `names.len()` docx files
/// (one paragraph each, named after the file) and the engine over it.
fn parallel_fixture(tag: &str, names: &[&str]) -> (TempDir, Engine) {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    for name in names {
        write_docx(&dir, name, &[&format!("paragraph of {name}")]);
    }
    let options = EngineOptions {
        fonts: font_config(&dir),
    };
    let engine = Engine::new(&options).expect("the hermetic engine builds");
    (dir, engine)
}

/// Files-first options over an explicit, ordered input list.
fn files_options(files: Vec<PathBuf>, out: PathBuf) -> BatchOptions {
    BatchOptions {
        input: InputSpec::Files(files),
        output: OutputMode::SeparateFiles { dir: out },
        existing: ExistingFiles::Overwrite,
        dry_run: false,
    }
}

/// Records the event labels in order (the run.rs Recorder, with the
/// total kept: the interleaving is the point here).
#[derive(Default)]
struct Recorder {
    seen: RefCell<Vec<String>>,
}

impl batch::Progress for Recorder {
    fn event(&self, event: BatchEvent) {
        let label = match event {
            BatchEvent::Started { index, total, .. } => format!("started:{index}/{total}"),
            BatchEvent::Converted { index, .. } => format!("converted:{index}"),
            BatchEvent::Failed { index, .. } => format!("failed:{index}"),
            BatchEvent::Skipped { index } => format!("skipped:{index}"),
            BatchEvent::Merged { .. } => "merged".to_string(),
        };
        self.seen.borrow_mut().push(label);
    }
}

/// Records the thread every event arrives on.
#[derive(Default)]
struct ThreadRecorder {
    threads: RefCell<Vec<ThreadId>>,
}

impl batch::Progress for ThreadRecorder {
    fn event(&self, _event: BatchEvent) {
        self.threads.borrow_mut().push(std::thread::current().id());
    }
}

fn docx_paths(dir: &TempDir, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| dir.path().join(name)).collect()
}

// ------------------------------------------------------------- events

/// One Started + one outcome per entry, strictly in plan order - the
/// sequence the sequential run produces and the parallel one must
/// reproduce exactly (D2: the coordinator emits in plan order).
#[test]
fn events_arrive_in_plan_order() {
    let names: Vec<String> = (0..8).map(|i| format!("doc{i}.docx")).collect();
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let (dir, engine) = parallel_fixture("par-order", &name_refs);
    let out = dir.path().join("pdf");
    let planned = plan(&files_options(docx_paths(&dir, &name_refs), out)).expect("the plan builds");

    let recorder = Recorder::default();
    run(&engine, &planned, &recorder).expect("the batch runs");
    let mut expected = Vec::new();
    for i in 0..8 {
        expected.push(format!("started:{i}/8"));
        expected.push(format!("converted:{i}"));
    }
    assert_eq!(recorder.seen.borrow().as_slice(), expected.as_slice());
}

/// Every progress event arrives on one thread - the caller's (D2):
/// the trait keeps its shape, the GUI keeps its single consumer.
#[test]
fn progress_events_come_from_one_thread() {
    let names: Vec<String> = (0..8).map(|i| format!("doc{i}.docx")).collect();
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let (dir, engine) = parallel_fixture("par-thread", &name_refs);
    let out = dir.path().join("pdf");
    let planned = plan(&files_options(docx_paths(&dir, &name_refs), out)).expect("the plan builds");

    let recorder = ThreadRecorder::default();
    run(&engine, &planned, &recorder).expect("the batch runs");
    let threads = recorder.threads.borrow().clone();
    assert_eq!(threads.len(), 16, "one Started and one outcome per entry");
    assert_eq!(
        threads
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        1,
        "all events come from one thread"
    );
}

/// A failing entry keeps its place in the event sequence: the batch
/// isolates the failure and the next entries go on (I-09, D4).
#[test]
fn a_failure_keeps_its_place_in_the_event_sequence() {
    let (dir, engine) = parallel_fixture("par-fail", &["good.docx"]);
    let corrupt = dir.write("corrupt.docx", b"not a zip at all");
    let good = dir.path().join("good.docx");
    let last = write_docx(&dir, "last.docx", &["last paragraph"]);
    let out = dir.path().join("pdf");
    let planned = plan(&files_options(vec![good, corrupt, last], out)).expect("the plan builds");

    let recorder = Recorder::default();
    let report = run(&engine, &planned, &recorder).expect("the batch still runs");
    assert_eq!(
        recorder.seen.borrow().as_slice(),
        &[
            "started:0/3".to_string(),
            "converted:0".to_string(),
            "started:1/3".to_string(),
            "failed:1".to_string(),
            "started:2/3".to_string(),
            "converted:2".to_string(),
        ]
    );
    assert!(matches!(report.rows[1].status, FileStatus::Failed(_)));
    assert!(matches!(
        report.rows[2].status,
        FileStatus::Converted { .. }
    ));
}

/// The entries that need no engine work (a honored skip) interleave
/// in plan order with the converted ones (D6).
#[test]
fn skipped_entries_interleave_in_plan_order() {
    let (dir, engine) = parallel_fixture("par-skip", &["a.docx", "b.docx", "c.docx"]);
    let out = dir.path().join("pdf");
    fs::create_dir_all(&out).expect("create the output dir");
    fs::write(out.join("a.pdf"), b"OLD").expect("seed the first existing output");
    fs::write(out.join("c.pdf"), b"OLD").expect("seed the third existing output");

    let mut options = files_options(docx_paths(&dir, &["a.docx", "b.docx", "c.docx"]), out);
    options.existing = ExistingFiles::Skip;
    let planned = plan(&options).expect("the plan builds");

    let recorder = Recorder::default();
    let report = run(&engine, &planned, &recorder).expect("the batch runs");
    assert_eq!(
        recorder.seen.borrow().as_slice(),
        &[
            "skipped:0".to_string(),
            "started:1/3".to_string(),
            "converted:1".to_string(),
            "skipped:2".to_string(),
        ]
    );
    assert!(matches!(report.rows[0].status, FileStatus::Skipped));
    assert!(matches!(report.rows[2].status, FileStatus::Skipped));
    assert!(matches!(
        report.rows[1].status,
        FileStatus::Converted { .. }
    ));
}

// --------------------------------------------------- rows and merge

/// The rows stay in plan order with their decisions (I-09).
#[test]
fn rows_stay_in_plan_order() {
    let names: Vec<String> = (0..6).map(|i| format!("doc{i}.docx")).collect();
    let name_refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let (dir, engine) = parallel_fixture("par-rows", &name_refs);
    let out = dir.path().join("pdf");
    let planned = plan(&files_options(docx_paths(&dir, &name_refs), out)).expect("the plan builds");

    let report = run(&engine, &planned, &Recorder::default()).expect("the batch runs");
    let inputs: Vec<String> = report
        .rows
        .iter()
        .map(|row| row.input.file_name().unwrap().to_string_lossy().to_string())
        .collect();
    assert_eq!(inputs, names);
    for row in &report.rows {
        assert!(
            matches!(row.status, FileStatus::Converted { .. }),
            "{:?}",
            row.status
        );
        assert!(matches!(row.decision, FallbackDecision::Convert));
    }
}

/// The merged PDF keeps the plan order and the summed page count
/// (I-09, D3), with the Merged event after every outcome.
#[test]
fn merged_pdf_preserves_plan_order() {
    let (dir, engine) = parallel_fixture("par-merge", &["a.docx", "b.docx", "c.docx"]);
    let merged = dir.path().join("merged.pdf");
    let options = BatchOptions {
        input: InputSpec::Files(docx_paths(&dir, &["a.docx", "b.docx", "c.docx"])),
        output: OutputMode::Merge {
            file: merged.clone(),
        },
        existing: ExistingFiles::Overwrite,
        dry_run: false,
    };
    let planned = plan(&options).expect("the plan builds");

    let recorder = Recorder::default();
    let report = run(&engine, &planned, &recorder).expect("the batch runs");
    let summary = report
        .merged
        .as_ref()
        .expect("the merge summary is present");
    assert_eq!(summary.files, 3);
    let sum: usize = report
        .rows
        .iter()
        .map(|row| match &row.status {
            FileStatus::Converted { pages, .. } => *pages,
            other => panic!("every row converted: {other:?}"),
        })
        .sum();
    assert_eq!(summary.pages, sum, "the merged pages are the sum");
    let mut expected = Vec::new();
    for i in 0..3 {
        expected.push(format!("started:{i}/3"));
        expected.push(format!("converted:{i}"));
    }
    expected.push("merged".to_string());
    assert_eq!(recorder.seen.borrow().as_slice(), expected.as_slice());
    let bytes = fs::read(&merged).expect("the merged PDF is written");
    assert!(bytes.starts_with(b"%PDF-"));
}

/// A write failure fails the run naming the first failing output in
/// plan order (D4: the return value is the sequential one).
#[test]
fn write_failure_names_the_first_failing_output() {
    let (dir, engine) = parallel_fixture("par-write", &["a.docx", "b.docx", "c.docx"]);
    let out = dir.path().join("pdf");
    fs::create_dir_all(&out).expect("create the output dir");
    // A directory where the first PDF should land: the write fails
    // without any permission trick (platform-stable).
    fs::create_dir_all(out.join("a.pdf")).expect("block the first output");

    let planned = plan(&files_options(
        docx_paths(&dir, &["a.docx", "b.docx", "c.docx"]),
        out,
    ))
    .expect("the plan builds");
    let err = run(&engine, &planned, &Recorder::default()).expect_err("the write fails");
    let message = match &err {
        BatchError::Write(message) => message.clone(),
        other => panic!("a write error, not {other:?}"),
    };
    assert!(
        message.contains("a.pdf"),
        "the first output is named: {message}"
    );
}

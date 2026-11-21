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

//! L4 parity gate of T15 (I-13 invariant 1): the headless session
//! core, driven exactly like the shell drives it (folder add, chosen
//! output, live event application, final report), converts the
//! features tier through the injected production engine. The bytes
//! are compared against the CLI batch by `tools/bench/parity_t15_l4.py`,
//! which writes `testbench/reports/t15-parity.txt`.
//!
//! Slow lane: this test reaches the testbench tree outside the repo
//! (AGENTS.md) and builds the real font cascade.

#![cfg(feature = "bench")]

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use batch::{BatchEvent, ExistingFiles, Progress, run};
use engine::{Engine, EngineOptions};
use gui::core::{OutputChoice, RowStatus, RunState, Session, SessionOptions};

/// The testbench root: `<repo>/../testbench`.
fn testbench_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench")
        .canonicalize()
        .expect("testbench root not found: expected the repo-inside-root layout")
}

/// The tier under parity: the 15 feature documents.
fn features_dir() -> PathBuf {
    testbench_root().join("corpus").join("features")
}

/// The render directory of this gate (both sides land under it; the
/// CLI side is written by the gate script).
fn render_dir() -> PathBuf {
    testbench_root().join("render").join("t15-parity")
}

/// Runs one plan through the engine while applying every event to
/// the session live (the same order the shell's timer drain sees),
/// then applies the report and returns it.
fn run_plan(engine: &Engine, session: &RefCell<Session>) -> batch::BatchReport {
    let plan = session
        .borrow()
        .plan()
        .expect("the session carries a plan")
        .clone();
    let live = LiveSession { session };
    let report = run(engine, &plan, &live).expect("the run succeeds");
    session.borrow_mut().apply_report(&report);
    report
}

/// The progress side of the live session: every batch event lands
/// in the session the moment it is emitted.
struct LiveSession<'a> {
    session: &'a RefCell<Session>,
}

impl Progress for LiveSession<'_> {
    fn event(&self, event: BatchEvent) {
        self.session.borrow_mut().apply(event);
    }
}

#[test]
fn core_headless_converts_the_features_tier() {
    let engine = Engine::new(&EngineOptions::default()).expect("the engine builds");
    let render = render_dir();
    let separate_dir = render.join("gui-separate");
    let merge_file = render.join("gui-merged.pdf");
    let _ = fs::remove_dir_all(&separate_dir);
    let _ = fs::remove_file(&merge_file);
    fs::create_dir_all(&separate_dir).expect("the separate directory builds");

    // The session the shell would build: a folder drop with the
    // default options (no pattern, no recursion, overwrite).
    let mut session = Session::new(SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    session
        .add_paths(&[features_dir()])
        .expect("the features tier adds");
    assert_eq!(
        session.rows().len(),
        15,
        "the features tier carries 15 documents"
    );

    // --- separate run
    session.set_output(OutputChoice::Separate {
        dir: separate_dir.clone(),
        existing: ExistingFiles::Overwrite,
    });
    let session = RefCell::new(session);
    let report = run_plan(&engine, &session);

    let progress = session.borrow().progress();
    assert_eq!(
        progress.state,
        RunState::Finished,
        "the separate run closes"
    );
    assert_eq!(progress.total, 15);
    assert_eq!(progress.done, 15);
    assert_eq!(progress.converted, 15);
    assert_eq!(
        progress.failed,
        0,
        "no failures: {:?}",
        report
            .rows
            .iter()
            .filter(|r| !matches!(r.status, batch::FileStatus::Converted { .. }))
            .collect::<Vec<_>>()
    );
    assert_eq!(progress.skipped, 0);
    assert!(
        session
            .borrow()
            .rows()
            .iter()
            .all(|row| matches!(row.status, RowStatus::Done)),
        "every row is done"
    );
    let pdfs: Vec<_> = fs::read_dir(&separate_dir)
        .expect("the separate directory reads")
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("pdf"))
        })
        .collect();
    assert_eq!(pdfs.len(), 15, "one PDF per document");
    assert!(progress.pages > 0, "the pages are counted");

    // --- merge run (the second progression of the same session)
    session.borrow_mut().start_run();
    session.borrow_mut().set_output(OutputChoice::Merge {
        file: merge_file.clone(),
    });
    run_plan(&engine, &session);

    let progress = session.borrow().progress();
    assert_eq!(
        progress.state,
        RunState::Finished,
        "the merged event closes the run"
    );
    let (files, pages) = progress.merged.expect("the merge summary");
    assert_eq!(files, 15);
    assert_eq!(pages, progress.pages);
    let merged_len = fs::metadata(&merge_file)
        .expect("the merged PDF is written")
        .len();
    assert!(merged_len > 0);
}

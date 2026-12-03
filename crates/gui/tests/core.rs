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

//! Test L1 del core di sessione della GUI (task T15, interfaccia I-13
//! strato 1). RED: compile-time, i tipi di `gui::core` non esistono
//! ancora (E0432).
//!
//! Eretici per costruzione: le fixture di planning sono file `.docx`
//! segnaposto (la discovery guarda l'estensione, la sessione non parsa
//! mai), gli eventi del batch sono sintetizzati, niente engine e
//! nessuna finestra. La parità col motore vero è il gate L4 sul banco.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use batch::{BatchEvent, BatchReport, ExistingFiles, FileReport, FileStatus, OutputMode};
use docx_model::Feature;
use engine::{EngineError, FallbackDecision, FallbackReason};

use gui::core::{
    GuiError, OutputChoice, RowStatus, RunState, Session, SessionOptions, StatusState, feature_name,
};

#[test]
fn the_gui_binary_is_named_after_the_product() {
    // Micro-task T15c (family naming, reviser decision 19 nov 2026):
    // the GUI binary is `MantoConvertPdf-GUI`, side by side with
    // `MantoConvertPdf-CLI` - the declaration-test precedent of T14c.
    let manifest = include_str!("../Cargo.toml");
    assert!(
        manifest.contains("[[bin]]"),
        "the gui crate must declare its binary"
    );
    assert!(
        manifest.contains("name = \"MantoConvertPdf-GUI\""),
        "the product binary must be MantoConvertPdf-GUI (family naming), \
         not the old MantoConvertPdf"
    );
}

/// Una directory di prova che si ripulisce da sola (Sacra 2: nessun
/// effetto collaterale sopravvive al test).
struct Scratch {
    root: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Scratch {
        static N: AtomicUsize = AtomicUsize::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("gui-core-{}-{}-{}", tag, std::process::id(), n));
        fs::create_dir_all(&root).expect("the scratch directory builds");
        Scratch { root }
    }

    /// Un file `.docx` segnaposto al percorso relativo dato.
    fn docx(&self, rel: &str) -> PathBuf {
        let path = self.root.join(rel);
        fs::create_dir_all(path.parent().expect("a parent")).expect("the parent builds");
        fs::write(&path, b"docx placeholder").expect("the placeholder docx writes");
        path
    }

    /// Una sottodirectory esistente.
    fn dir(&self, rel: &str) -> PathBuf {
        let path = self.root.join(rel);
        fs::create_dir_all(&path).expect("the subdirectory builds");
        path
    }

    /// Un percorso che non esiste.
    fn missing(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    /// La radice come input da aggiungere (la cartella «droppata»).
    fn as_input(&self) -> PathBuf {
        self.root.clone()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn options() -> SessionOptions {
    SessionOptions {
        pattern: None,
        recursive: false,
        existing: ExistingFiles::Overwrite,
    }
}

/// Una sessione in modalità merge pronta a correre.
fn merge_session(paths: &[PathBuf]) -> Session {
    let mut session = Session::new(options());
    session.add_paths(paths).expect("the paths add");
    let out = paths[0].parent().expect("a parent").join("merged.pdf");
    session.set_output(OutputChoice::Merge { file: out });
    session
}

#[test]
fn new_session_is_empty_and_idle() {
    let session = Session::new(options());
    assert!(session.rows().is_empty());
    assert!(session.plan().is_none());
    assert!(session.output().is_none());
    let progress = session.progress();
    assert!(matches!(progress.state, RunState::Idle));
    assert_eq!((progress.done, progress.total), (0, 0));
    assert!(
        session.status_text().contains("Ready"),
        "the idle line says so: {}",
        session.status_text()
    );
}

#[test]
fn added_files_become_rows_in_drop_order() {
    let d = Scratch::new("order");
    let b = d.docx("b.docx");
    let a = d.docx("a.docx");
    let mut session = Session::new(options());
    session.add_paths(&[b, a]).expect("the files add");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["b.docx", "a.docx"]);
    assert!(matches!(session.rows()[0].status, RowStatus::Pending));
    assert_eq!(session.progress().total, 2);
}

#[test]
fn non_docx_files_are_not_documents() {
    let d = Scratch::new("non-docx");
    let note = d.root.join("notes.txt");
    fs::write(&note, b"not a document").expect("the note writes");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[note, a, b]).expect("the drop adds");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a.docx", "b.docx"]);
}

#[test]
fn docx_match_is_case_insensitive() {
    let d = Scratch::new("upper");
    let upper = d.docx("REPORT.DOCX");
    let mut session = Session::new(options());
    session.add_paths(&[upper]).expect("the file adds");
    assert_eq!(session.rows().len(), 1);
    assert_eq!(session.rows()[0].name, "REPORT.DOCX");
}

#[test]
fn folder_add_discovers_docx_lexicographically() {
    let d = Scratch::new("folder");
    d.docx("c.docx");
    d.docx("a.docx");
    let note = d.root.join("b.txt");
    fs::write(&note, b"not a document").expect("the note writes");
    d.docx("sub/d.docx");
    let mut session = Session::new(options());
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a.docx", "c.docx"], "no recursion, no txt");
}

#[test]
fn folder_pattern_filters_discovery() {
    let d = Scratch::new("pattern");
    d.docx("a1.docx");
    d.docx("a2.docx");
    d.docx("c.docx");
    let mut session = Session::new(SessionOptions {
        pattern: Some("a*".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a1.docx", "a2.docx"]);
}

#[test]
fn folder_recursion_walks_subdirectories() {
    let d = Scratch::new("recursive");
    d.docx("a.docx");
    d.docx("c.docx");
    d.docx("sub/d.docx");
    let mut session = Session::new(SessionOptions {
        pattern: None,
        recursive: true,
        existing: ExistingFiles::Overwrite,
    });
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a.docx", "c.docx", "d.docx"]);
}

// --- T15d: the live folder re-scan (the filter as a view, not a gate) ---

// --- T15l: the status state the theme colors follow ---

#[test]
fn the_status_state_ranks_the_failure_first() {
    // Fixture correction (GREEN, documented): the stale hint only
    // exists for a folder input scanned with a different discovery
    // key - the first draft added a bare file, which is never stale.
    let d = Scratch::new("status-state");
    d.docx("a.docx");
    let mut session = Session::new(options());
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    // Nothing failed and the filter is fresh: Ok.
    assert_eq!(session.status_state(), StatusState::Ok);
    // The filter goes stale: Stale.
    session.set_options(SessionOptions {
        pattern: Some("z*".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    assert_eq!(
        session.status_state(),
        StatusState::Stale,
        "the stale hint speaks before any failure"
    );
    // A failed row outranks the stale hint (the D5 law, as a state).
    session.apply(BatchEvent::Started {
        index: 0,
        total: 1,
        input: d.root.join("a.docx"),
    });
    session.apply(BatchEvent::Failed {
        index: 0,
        error: EngineError::Io("the disk is full".to_owned()),
    });
    assert_eq!(
        session.status_state(),
        StatusState::Failed,
        "the failure outranks the stale hint"
    );
}

#[test]
fn refresh_rescans_folder_rows_with_the_new_filter() {
    let d = Scratch::new("rescan-filter");
    d.docx("a1.docx");
    d.docx("a2.docx");
    d.docx("c.docx");
    let mut session = Session::new(options());
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    session.set_options(SessionOptions {
        pattern: Some("a*".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    assert!(
        session.is_stale(),
        "the pattern changed after the last scan"
    );
    session.refresh().expect("the refresh re-scans");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a1.docx", "a2.docx"], "the view follows the filter");
    assert!(!session.is_stale(), "the refresh caught up");
}

#[test]
fn refresh_walks_subfolders_when_recursion_turns_on() {
    let d = Scratch::new("rescan-recursive");
    d.docx("a.docx");
    d.docx("sub/d.docx");
    let mut session = Session::new(options());
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    session.set_options(SessionOptions {
        pattern: None,
        recursive: true,
        existing: ExistingFiles::Overwrite,
    });
    session.refresh().expect("the refresh re-scans");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a.docx", "d.docx"]);
}

#[test]
fn manual_files_survive_a_refresh_untouched() {
    let d = Scratch::new("rescan-manual");
    let manual = d.docx("m.docx");
    d.docx("folder/a1.docx");
    d.docx("folder/c1.docx");
    let folder = d.root.join("folder");
    let mut session = Session::new(options());
    session
        .add_paths(&[manual, folder])
        .expect("the mixed drop adds");
    session.set_options(SessionOptions {
        pattern: Some("a*".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    session.refresh().expect("the refresh re-scans");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        names,
        ["m.docx", "a1.docx"],
        "the manual file never re-scans, the folder row follows the filter"
    );
}

#[test]
fn refresh_preserves_the_state_of_surviving_rows() {
    let d = Scratch::new("rescan-keep-state");
    d.docx("a1.docx");
    d.docx("a2.docx");
    let mut session = Session::new(options());
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    session.apply(BatchEvent::Started {
        index: 0,
        total: 2,
        input: d.root.join("a1.docx"),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 2,
        ms: 90,
    });
    session.set_options(SessionOptions {
        pattern: Some("a*".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    session.refresh().expect("the refresh re-scans");
    assert_eq!(session.rows().len(), 2);
    assert!(
        matches!(session.rows()[0].status, RowStatus::Done),
        "a surviving row keeps its outcome"
    );
    assert_eq!(session.rows()[0].ms, Some(90));
    assert!(matches!(session.rows()[1].status, RowStatus::Pending));
}

#[test]
fn refresh_with_an_invalid_pattern_is_a_typed_error_and_changes_nothing() {
    let d = Scratch::new("rescan-bad-pattern");
    d.docx("a1.docx");
    let mut session = Session::new(options());
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    session.set_options(SessionOptions {
        pattern: Some("a/b".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    match session.refresh() {
        Err(GuiError::InvalidPattern(_)) => {}
        other => panic!("a typed InvalidPattern, not {other:?}"),
    }
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a1.docx"], "the failed refresh is atomic");
    assert!(session.is_stale(), "still stale after the failure");
}

#[test]
fn a_vanished_folder_at_refresh_is_a_typed_invalid_root() {
    let d = Scratch::new("rescan-missing-root");
    d.docx("a1.docx");
    let mut session = Session::new(options());
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    fs::remove_dir_all(&d.root).expect("the scratch folder goes away");
    match session.refresh() {
        Err(GuiError::InvalidRoot(path)) => assert_eq!(path, d.root),
        other => panic!("a typed InvalidRoot, not {other:?}"),
    }
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a1.docx"], "the failed refresh is atomic");
}

#[test]
fn refresh_without_folder_entries_is_a_noop() {
    let d = Scratch::new("rescan-noop");
    let a = d.docx("a.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a]).expect("the file adds");
    session.set_options(SessionOptions {
        pattern: Some("zzz*".to_owned()),
        recursive: true,
        existing: ExistingFiles::Skip,
    });
    session.refresh().expect("the refresh is a no-op");
    assert_eq!(session.rows().len(), 1, "manual files never re-scan");
    assert!(!session.is_stale(), "nothing left to catch up");
}

// --- T15d: the status line speaks Italian and tells a stale filter ---

#[test]
fn the_idle_line_counts_the_queue_in_italian() {
    let d = Scratch::new("italian-idle");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a, b]).expect("the files add");
    let text = session.status_text();
    assert!(text.contains("Queued"), "the line counts the queue: {text}");
    assert!(
        text.contains("2 documents"),
        "the plural is English (the default language, T15k): {text}"
    );
}

#[test]
fn a_stale_filter_tints_the_status_line_with_a_hint() {
    let d = Scratch::new("italian-stale");
    d.docx("a1.docx");
    let mut session = Session::new(options());
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    let clean = session.status_text();
    assert!(
        !clean.contains("filter"),
        "a caught-up line carries no hint: {clean}"
    );
    session.set_options(SessionOptions {
        pattern: Some("a*".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    let stale = session.status_text();
    assert!(
        stale.contains("filter changed"),
        "the stale line asks for the refresh: {stale}"
    );
    session.refresh().expect("the refresh catches up");
    let caught = session.status_text();
    assert!(
        !caught.contains("filter"),
        "the hint leaves with the refresh: {caught}"
    );
}

// --- T15e D10: the elapsed time of the run in the status line ---

#[test]
fn the_finished_line_carries_the_elapsed_time() {
    let d = Scratch::new("elapsed");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a, b]).expect("the files add");
    session.apply(BatchEvent::Started {
        index: 0,
        total: 2,
        input: d.root.join("a.docx"),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 2,
        ms: 120,
    });
    session.apply(BatchEvent::Converted {
        index: 1,
        pages: 3,
        ms: 30,
    });
    assert!(matches!(session.progress().state, RunState::Finished));
    session.set_run_elapsed(1450);
    let text = session.status_text();
    assert!(
        text.contains("in 1.45 s"),
        "the finished line carries the elapsed time: {text}"
    );
    // A new run starts clean: no stale seconds from the previous one.
    session.start_run();
    session.apply(BatchEvent::Started {
        index: 0,
        total: 2,
        input: d.root.join("a.docx"),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 2,
        ms: 120,
    });
    session.apply(BatchEvent::Converted {
        index: 1,
        pages: 3,
        ms: 30,
    });
    let fresh = session.status_text();
    assert!(
        !fresh.contains("in 1.4 s"),
        "a fresh run carries no stale elapsed time: {fresh}"
    );
}

#[test]
fn missing_folder_is_a_typed_invalid_root() {
    let d = Scratch::new("missing-root");
    let missing = d.missing("nope");
    let mut session = Session::new(options());
    match session.add_paths(std::slice::from_ref(&missing)) {
        Err(GuiError::InvalidRoot(path)) => assert_eq!(path, missing),
        other => panic!("a typed InvalidRoot, not {other:?}"),
    }
}

#[test]
fn invalid_pattern_is_a_typed_error() {
    let d = Scratch::new("bad-pattern");
    d.docx("a.docx");
    let mut session = Session::new(SessionOptions {
        pattern: Some("a/b".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    match session.add_paths(&[d.as_input()]) {
        Err(GuiError::InvalidPattern(_)) => {}
        other => panic!("a typed InvalidPattern, not {other:?}"),
    }
}

#[test]
fn mixed_paths_keep_the_drop_order() {
    let d = Scratch::new("mixed");
    let f1 = d.docx("f1.docx");
    let folder = d.dir("folder");
    d.docx("folder/a2.docx");
    d.docx("folder/c2.docx");
    let f2 = d.docx("f2.docx");
    let mut session = Session::new(options());
    session
        .add_paths(&[f1, folder, f2])
        .expect("the mixed drop adds");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["f1.docx", "a2.docx", "c2.docx", "f2.docx"]);
}

#[test]
fn duplicate_paths_are_kept_verbatim() {
    let d = Scratch::new("dupes");
    let a = d.docx("a.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a.clone(), a]).expect("the drop adds");
    assert_eq!(session.rows().len(), 2, "I-09 Files keeps the caller order");
}

#[test]
fn failed_add_leaves_the_session_unchanged() {
    let d = Scratch::new("atomic");
    let good = d.docx("good.docx");
    let missing = d.missing("nope");
    let mut session = Session::new(options());
    let outcome = session.add_paths(&[good, missing]);
    assert!(matches!(outcome, Err(GuiError::InvalidRoot(_))));
    assert!(session.rows().is_empty(), "the add is atomic");
    assert!(session.output().is_none());
}

#[test]
fn default_output_anchors_at_the_first_input_parent() {
    let d = Scratch::new("anchor");
    let a = d.docx("sub/a.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a]).expect("the file adds");
    match session.output() {
        Some(OutputChoice::Separate { dir, existing }) => {
            assert_eq!(dir, &d.root.join("sub"));
            assert!(matches!(existing, ExistingFiles::Overwrite));
        }
        _ => panic!("the default output is separate at the anchor"),
    }
}

#[test]
fn set_output_merge_switches_the_plan() {
    let d = Scratch::new("merge-plan");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a, b]).expect("the files add");
    let out = d.root.join("merged.pdf");
    session.set_output(OutputChoice::Merge { file: out.clone() });
    match session.output() {
        Some(OutputChoice::Merge { file }) => assert_eq!(file, &out),
        _ => panic!("the output switched to merge"),
    }
    let plan = session.plan().expect("a plan exists");
    let OutputMode::Merge { file } = &plan.output else {
        panic!("the plan carries the merge output");
    };
    assert_eq!(file.as_path(), out.as_path());
    assert_eq!(plan.entries.len(), 2);
}

#[test]
fn apply_started_marks_the_row_working() {
    let d = Scratch::new("started");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a, b]).expect("the files add");
    session.apply(BatchEvent::Started {
        index: 1,
        total: 2,
        input: d.root.join("b.docx"),
    });
    assert!(matches!(session.rows()[1].status, RowStatus::Working));
    assert!(matches!(session.rows()[0].status, RowStatus::Pending));
    let progress = session.progress();
    assert!(matches!(progress.state, RunState::Running));
    assert_eq!((progress.done, progress.total), (0, 2));
    let text = session.status_text();
    assert!(text.contains("2/2"), "the line counts the entry: {text}");
    assert!(text.contains("b.docx"), "the line names the file: {text}");
}

#[test]
fn apply_converted_completes_the_row() {
    let d = Scratch::new("converted");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a, b]).expect("the files add");
    session.apply(BatchEvent::Started {
        index: 0,
        total: 2,
        input: d.root.join("a.docx"),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 3,
        ms: 145,
    });
    assert!(matches!(session.rows()[0].status, RowStatus::Done));
    assert_eq!(session.rows()[0].ms, Some(145));
    let progress = session.progress();
    assert_eq!(
        (progress.done, progress.converted, progress.pages),
        (1, 1, 3)
    );
    let text = session.status_text();
    assert!(text.contains("Done 1/2"), "the line counts: {text}");
    assert!(text.contains("3 pages"), "the line carries pages: {text}");
    assert!(text.contains("145 ms"), "the line carries time: {text}");
}

#[test]
fn apply_failed_keeps_the_message() {
    let d = Scratch::new("failed");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a, b]).expect("the files add");
    session.apply(BatchEvent::Started {
        index: 0,
        total: 2,
        input: d.root.join("a.docx"),
    });
    session.apply(BatchEvent::Failed {
        index: 0,
        error: EngineError::Io("the disk is full".to_owned()),
    });
    match &session.rows()[0].status {
        RowStatus::Failed(message) => assert!(
            message.contains("disk"),
            "the row keeps the cause: {message}"
        ),
        other => panic!("a failed row, not {other:?}"),
    }
    let progress = session.progress();
    assert_eq!((progress.done, progress.failed), (1, 1));
    assert!(
        session.status_text().contains("Failed 1/2"),
        "the line says it: {}",
        session.status_text()
    );
}

#[test]
fn apply_skipped_honors_the_skip() {
    // Fixture correction (GREEN, documented): the original one-file
    // fixture finished the run with the same event, so the transient
    // line was pinned on a Finished session - not observable. Two
    // files keep the run in flight and the skip line visible.
    let d = Scratch::new("skipped");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a, b]).expect("the files add");
    session.apply(BatchEvent::Skipped { index: 0 });
    assert!(matches!(session.rows()[0].status, RowStatus::Skipped));
    let progress = session.progress();
    assert_eq!((progress.done, progress.skipped), (1, 1));
    assert!(matches!(progress.state, RunState::Running));
    assert!(
        session.status_text().contains("Skipped 1/2"),
        "the line says it: {}",
        session.status_text()
    );
}

#[test]
fn separate_run_finishes_on_the_last_conversion() {
    let d = Scratch::new("finish-separate");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a, b]).expect("the files add");
    session.apply(BatchEvent::Started {
        index: 0,
        total: 2,
        input: d.root.join("a.docx"),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 1,
        ms: 5,
    });
    session.apply(BatchEvent::Started {
        index: 1,
        total: 2,
        input: d.root.join("b.docx"),
    });
    session.apply(BatchEvent::Converted {
        index: 1,
        pages: 4,
        ms: 7,
    });
    assert!(matches!(session.progress().state, RunState::Finished));
    let text = session.status_text();
    assert!(text.contains("Done:"), "the summary line: {text}");
    assert!(text.contains("2 converted"), "the summary counts: {text}");
}

#[test]
fn merge_phase_is_visible_before_the_merged_event() {
    let d = Scratch::new("fusing");
    let a = d.docx("a.docx");
    let mut session = merge_session(&[a]);
    session.apply(BatchEvent::Started {
        index: 0,
        total: 1,
        input: d.root.join("a.docx"),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 1,
        ms: 5,
    });
    assert!(matches!(session.progress().state, RunState::Running));
    assert!(
        session.status_text().contains("Merging"),
        "the merge phase is told: {}",
        session.status_text()
    );
}

#[test]
fn apply_merged_closes_the_run() {
    let d = Scratch::new("merged");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = merge_session(&[a, b]);
    session.apply(BatchEvent::Started {
        index: 0,
        total: 2,
        input: d.root.join("a.docx"),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 4,
        ms: 5,
    });
    session.apply(BatchEvent::Started {
        index: 1,
        total: 2,
        input: d.root.join("b.docx"),
    });
    session.apply(BatchEvent::Converted {
        index: 1,
        pages: 5,
        ms: 6,
    });
    session.apply(BatchEvent::Merged { files: 2, pages: 9 });
    assert!(matches!(session.progress().state, RunState::Finished));
    assert_eq!(session.progress().merged, Some((2, 9)));
    let text = session.status_text();
    assert!(
        text.contains("Merged PDF: 2 documents"),
        "the line says it: {text}"
    );
    assert!(text.contains("9 pages"), "the line carries pages: {text}");
}

#[test]
fn out_of_range_events_change_nothing() {
    let d = Scratch::new("out-of-range");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session.add_paths(&[a, b]).expect("the files add");
    session.apply(BatchEvent::Converted {
        index: 42,
        pages: 1,
        ms: 1,
    });
    session.apply(BatchEvent::Merged { files: 9, pages: 9 });
    assert_eq!(session.rows().len(), 2);
    assert!(
        session
            .rows()
            .iter()
            .all(|r| matches!(r.status, RowStatus::Pending))
    );
    assert_eq!(session.progress().done, 0);
    assert_eq!(session.progress().merged, None);
}

#[test]
fn rows_always_mirror_the_plan() {
    let d = Scratch::new("mirror");
    let paths = [d.docx("a.docx"), d.docx("b.docx"), d.docx("c.docx")];
    let mut session = Session::new(options());
    session.add_paths(&paths).expect("the files add");
    session.apply(BatchEvent::Started {
        index: 0,
        total: 3,
        input: paths[0].clone(),
    });
    let plan = session.plan().expect("a plan exists");
    assert_eq!(session.rows().len(), plan.entries.len());
    assert_eq!(session.progress().total, plan.entries.len());
}

#[test]
fn feature_names_match_the_cli_report() {
    let cases = [
        (Feature::MultiColumn, "MultiColumn"),
        (Feature::AnchoredImage, "AnchoredImage"),
        (Feature::TextBox, "TextBox"),
        (Feature::Field, "Field"),
        (Feature::Footnote, "Footnote"),
        (Feature::Endnote, "Endnote"),
        (Feature::Comment, "Comment"),
        (Feature::Table, "Table"),
        (Feature::Numbering, "Numbering"),
        (Feature::Other("w:magic".to_owned()), "Other(w:magic)"),
    ];
    for (feature, expected) in cases {
        assert_eq!(
            feature_name(&feature),
            expected,
            "the same source as the CLI names {expected}"
        );
    }
}

#[test]
fn fallback_reasons_format_like_the_cli_source() {
    let d = Scratch::new("reasons");
    let a = d.docx("a.docx");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&a))
        .expect("the file adds");
    session.apply(BatchEvent::Started {
        index: 0,
        total: 1,
        input: a.clone(),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 1,
        ms: 5,
    });
    let report = BatchReport {
        rows: vec![FileReport {
            input: a,
            status: FileStatus::Converted { pages: 1, ms: 5 },
            decision: FallbackDecision::Fallback(vec![
                FallbackReason {
                    feature: Feature::Table,
                    location: "body[3]".to_owned(),
                },
                FallbackReason {
                    feature: Feature::AnchoredImage,
                    location: "body[7]".to_owned(),
                },
            ]),
        }],
        merged: None,
    };
    session.apply_report(&report);
    assert_eq!(
        session.rows()[0].reason.as_deref(),
        Some("Table@body[3], AnchoredImage@body[7]"),
        "one reason per fallback, feature at location"
    );
}

#[test]
fn convert_decision_leaves_no_reason() {
    let d = Scratch::new("convert");
    let a = d.docx("a.docx");
    let mut session = Session::new(options());
    session
        .add_paths(std::slice::from_ref(&a))
        .expect("the file adds");
    session.apply(BatchEvent::Started {
        index: 0,
        total: 1,
        input: a.clone(),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 1,
        ms: 5,
    });
    let report = BatchReport {
        rows: vec![FileReport {
            input: a,
            status: FileStatus::Converted { pages: 1, ms: 5 },
            decision: FallbackDecision::Convert,
        }],
        merged: None,
    };
    session.apply_report(&report);
    assert_eq!(session.rows()[0].reason, None);
    assert!(matches!(session.rows()[0].status, RowStatus::Done));
}

#[test]
fn apply_report_closes_a_run_without_merge() {
    let d = Scratch::new("close-report");
    let a = d.docx("a.docx");
    let mut session = merge_session(&[a]);
    session.apply(BatchEvent::Started {
        index: 0,
        total: 1,
        input: d.root.join("a.docx"),
    });
    session.apply(BatchEvent::Skipped { index: 0 });
    assert!(matches!(session.progress().state, RunState::Running));
    session.apply_report(&BatchReport::default());
    assert!(
        matches!(session.progress().state, RunState::Finished),
        "the report closes a run that never merged"
    );
}

#[test]
fn start_run_resets_the_previous_run() {
    // Found while writing the T15 parity gate: the shell reuses one
    // session for consecutive runs (separate first, then merge), and
    // the counters of the previous run would pile on the new one.
    let d = Scratch::new("restart");
    let a = d.docx("a.docx");
    let b = d.docx("b.docx");
    let mut session = Session::new(options());
    session
        .add_paths(&[a.clone(), b.clone()])
        .expect("the files add");
    session.apply(BatchEvent::Started {
        index: 0,
        total: 2,
        input: a.clone(),
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 2,
        ms: 5,
    });
    session.apply(BatchEvent::Started {
        index: 1,
        total: 2,
        input: b,
    });
    session.apply(BatchEvent::Failed {
        index: 1,
        error: EngineError::Io("the disk is full".to_owned()),
    });
    assert!(matches!(session.progress().state, RunState::Finished));
    assert_eq!(session.progress().done, 2);

    session.start_run();

    let progress = session.progress();
    assert!(matches!(progress.state, RunState::Idle), "a fresh run");
    assert_eq!(progress.total, 2, "the plan is still there");
    assert_eq!(
        (
            progress.done,
            progress.converted,
            progress.failed,
            progress.skipped,
            progress.pages
        ),
        (0, 0, 0, 0, 0),
        "the counters start over"
    );
    assert_eq!(progress.merged, None, "the merge summary is cleared");
    assert!(
        session
            .rows()
            .iter()
            .all(|row| matches!(row.status, RowStatus::Pending)
                && row.reason.is_none()
                && row.ms.is_none()),
        "every row starts over"
    );

    // The second run closes again, on its own counters.
    session.apply(BatchEvent::Started {
        index: 0,
        total: 2,
        input: a,
    });
    session.apply(BatchEvent::Converted {
        index: 0,
        pages: 3,
        ms: 7,
    });
    session.apply(BatchEvent::Converted {
        index: 1,
        pages: 4,
        ms: 9,
    });
    let progress = session.progress();
    assert!(matches!(progress.state, RunState::Finished));
    assert_eq!(
        (progress.done, progress.converted, progress.pages),
        (2, 2, 7)
    );
    assert!(
        session
            .rows()
            .iter()
            .all(|row| matches!(row.status, RowStatus::Done)),
        "the rows track the second run"
    );
}

#[test]
fn set_options_shapes_future_folder_adds() {
    let d = Scratch::new("set-options");
    d.docx("a.docx");
    d.docx("c.docx");
    let mut session = Session::new(options());
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    session.set_options(SessionOptions {
        pattern: Some("a*".to_owned()),
        recursive: false,
        existing: ExistingFiles::Overwrite,
    });
    session
        .add_paths(&[d.as_input()])
        .expect("the folder adds again");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a.docx", "c.docx", "a.docx"]);
}

#[test]
fn a_row_carries_its_folder_and_its_size() {
    // UX05 (§5.2): the review table speaks Document, Folder and
    // Size. The folder is RELATIVE to the folder root that was
    // dropped ("." for a file that sits in it), the size is the byte
    // count the file carried at add time. A file added by hand
    // speaks its parent directory, and no folder input exists.
    let d = Scratch::new("folder-size");
    d.docx("plain.docx");
    d.docx("sub/nested.docx");
    let mut session = Session::new(SessionOptions {
        pattern: None,
        recursive: true,
        existing: ExistingFiles::Overwrite,
    });
    session.add_paths(&[d.as_input()]).expect("the folder adds");
    assert_eq!(session.folders_count(), 1, "one folder input");
    let plain = session
        .rows()
        .iter()
        .position(|r| r.name == "plain.docx")
        .expect("the plain file is a row");
    let nested = session
        .rows()
        .iter()
        .position(|r| r.name == "nested.docx")
        .expect("the nested file is a row");
    assert_eq!(
        session.row_folder(plain).as_deref(),
        Some(d.root.to_string_lossy().as_ref()),
        "a file in the root speaks the FULL root path (the user's review, 29 nov 2026)"
    );
    assert_eq!(
        session.row_folder(nested).as_deref(),
        Some(d.root.join("sub").to_string_lossy().as_ref()),
        "the folder speaks the FULL path of the file's directory"
    );
    assert_eq!(
        session.rows()[plain].size,
        Some(16),
        "the placeholder seed carries its 16 bytes"
    );
    // A file added by hand: no folder input, the parent speaks.
    let mano = d.docx("solo.docx");
    session
        .add_paths(std::slice::from_ref(&mano))
        .expect("the file adds");
    assert_eq!(session.folders_count(), 1, "still one folder input");
    let solo = session
        .rows()
        .iter()
        .position(|r| r.name == "solo.docx")
        .expect("the hand file is a row");
    assert_eq!(
        session.row_folder(solo).as_deref(),
        Some(d.root.to_string_lossy().as_ref()),
        "a hand file speaks its parent directory"
    );
}

#[test]
fn a_removed_row_leaves_the_list_and_the_plan() {
    // UX05 (§5.2): the × of a row removes it from the list. The
    // removal reaches the INPUT (a refresh cannot resurrect the
    // file) and the plan. An out-of-range index removes nothing.
    let d = Scratch::new("remove");
    let percorsi = [d.docx("a.docx"), d.docx("b.docx"), d.docx("c.docx")];
    let mut session = Session::new(options());
    session.add_paths(&percorsi).expect("the files add");
    assert!(session.rimuovi(1), "the middle row removes");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["a.docx", "c.docx"], "the row left the list");
    assert_eq!(
        session.plan().expect("the plan lives").entries.len(),
        2,
        "the plan follows the list"
    );
    session.refresh().expect("the refresh runs");
    let names: Vec<&str> = session.rows().iter().map(|r| r.name.as_str()).collect();
    assert_eq!(
        names,
        ["a.docx", "c.docx"],
        "the removed file does not come back with the refresh"
    );
    assert!(
        !session.rimuovi(99),
        "an out-of-range index removes nothing"
    );
    assert_eq!(session.rows().len(), 2, "the list is untouched");
}

#[test]
fn a_destination_holding_a_source_refuses_the_clear() {
    // UX06 (section 8.1): the Clear destination folder first flag is
    // disabled not only when the PDFs land next to their documents
    // but also when the chosen destination CONTAINS one of the
    // source documents - moving the bin over an input would eat the
    // sources themselves.
    let d = Scratch::new("dest-sorgente");
    let dentro = d.docx("dentro.docx");
    let fuori = d.docx("fuori.docx");
    let mut session = Session::new(options());
    session.add_paths(&[dentro, fuori]).expect("the files add");
    assert!(
        session.contiene_un_input(&d.root),
        "the destination folder holds one of the sources"
    );
    let altra = Scratch::new("dest-altra");
    assert!(
        !session.contiene_un_input(&altra.root),
        "a foreign folder holds none"
    );
}

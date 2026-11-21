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

//! The execution side of the batch (I-09, realigned to the contract
//! by the micro-task T13a, parallel since T14b): walks the plan with
//! an injected engine, writes the outputs (or the one merged PDF),
//! reports every file and tells the progress trait everything, in
//! order. Every row carries the fallback decision `engine.compose`
//! produced - the information future tasks prioritize (I-09
//! `FileReport.decision`). One failing file never aborts the run: it
//! becomes a `Failed` row and the batch goes on.
//!
//! The T14b parallelism (ADR-0011): the entries that need the engine
//! run as rayon tasks over the shared `Engine`; one coordinator - the
//! caller's own thread - drains the worker messages and emits the
//! progress events **in plan order** (`Started` when the next
//! expected entry is picked up, the outcome when it completes). The
//! event sequence is byte-for-byte the sequential one, `Progress`
//! keeps its single-threaded shape (no Send + Sync bounds, the GUI
//! I-13 untouched), and the output never depends on the worker
//! count. The price, ratified at the passo 0 (Q4): after a write
//! failure the entries behind it may already be converted and
//! written - the return value stays the sequential one (the first
//! write error in plan order, the rows discarded).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc;
use std::time::Instant;

use engine::{Engine, EngineError, FallbackDecision};
use pdf_out::{RenderDocument, merge as merge_documents, render};

use crate::{BatchError, BatchPlan, OutputMode};

/// Progress notification of the batch (I-09 Q9): typed events,
/// owned payloads, one trait method - the CLI prints, the GUI
/// updates, a test records. The events are not `Clone`: the `Failed`
/// payload owns the typed `EngineError` (I-09), which has no `Clone`.
pub trait Progress {
    /// One event, in plan order.
    fn event(&self, event: BatchEvent);
}

/// One batch event (I-09 Q9): what just happened, with the plan
/// index it happened to. All payloads are owned.
#[derive(Debug)]
pub enum BatchEvent {
    /// A conversion attempt starts, with the plan total (the GUI
    /// progress bar denominator).
    Started {
        /// The plan index of the entry.
        index: usize,
        /// How many entries the plan carries.
        total: usize,
        /// The input path.
        input: PathBuf,
    },
    /// One entry converted (its PDF is written, or its document is
    /// staged for the merge).
    Converted {
        /// The plan index of the entry.
        index: usize,
        /// The page count of the produced document.
        pages: usize,
        /// Wall-clock conversion time.
        ms: u128,
    },
    /// One entry failed; the batch continues. The error is the typed
    /// `EngineError` (I-09): the report row carries the pre-formatted
    /// message, the event carries the error itself.
    Failed {
        /// The plan index of the entry.
        index: usize,
        /// The failure, typed.
        error: EngineError,
    },
    /// A planned skip was honored (the engine was never called).
    Skipped {
        /// The plan index of the entry.
        index: usize,
    },
    /// The merged PDF was written (the path lives in the report's
    /// `MergedSummary`, not here: the event says what happened).
    Merged {
        /// How many documents were fused.
        files: usize,
        /// The summed page count.
        pages: usize,
    },
}

/// The outcome of a run: one row per planned entry plus the merge
/// summary when the batch fused its documents.
#[derive(Debug, Default)]
pub struct BatchReport {
    /// One row per entry, in plan order.
    pub rows: Vec<FileReport>,
    /// The merge summary (merge mode, not dry-run, at least one
    /// converted document).
    pub merged: Option<MergedSummary>,
}

/// One report row (I-09 `FileReport`): the input, what happened to
/// it, and the fallback decision of the conversion - the information
/// the future tasks prioritize (which documents LibreOffice should
/// take). Rows that never composed (failed, skipped, dry-run) carry
/// the default `Convert` decision: no recommendation is possible
/// without a composed document (I-09 errata, clarification 3).
#[derive(Debug)]
pub struct FileReport {
    /// The input `.docx`.
    pub input: PathBuf,
    /// What happened to it.
    pub status: FileStatus,
    /// The fallback decision (I-08) of this row.
    pub decision: FallbackDecision,
}

/// The status of one input file.
#[derive(Debug)]
pub enum FileStatus {
    /// Converted: the page count and the elapsed milliseconds.
    Converted {
        /// Pages of the produced document.
        pages: usize,
        /// Wall-clock conversion time.
        ms: u128,
    },
    /// Planned skip honored: the output was left alone.
    Skipped,
    /// The conversion failed; the batch went on. The message names
    /// the cause (formatted before the typed error moved into the
    /// progress event).
    Failed(String),
    /// A dry-run row: nothing was converted (ratified by the I-09
    /// errata of 11 Nov 2026).
    Planned,
}

/// The summary of a merged output.
#[derive(Debug)]
pub struct MergedSummary {
    /// The merged PDF path.
    pub file: PathBuf,
    /// How many documents were fused.
    pub files: usize,
    /// The summed page count.
    pub pages: usize,
}

/// What one worker sends the coordinator: the entry started, or the
/// entry finished with its outcome. Per worker the messages are
/// ordered (the same channel, sent in sequence).
enum Msg {
    Started(usize),
    Done(usize, Box<Outcome>),
}

/// The finished work of one entry, travelling from the worker to
/// the coordinator.
enum Outcome {
    /// The entry composed (and wrote, or staged for the merge).
    Converted {
        pages: usize,
        ms: u128,
        decision: FallbackDecision,
        staged: Staged,
    },
    /// The composition failed: the row keeps the pre-formatted
    /// message, the event keeps the typed error (I-09 errata,
    /// clarification 2).
    Failed { message: String, error: EngineError },
    /// The output write (or its render) failed: the run fails with
    /// this error, in plan order (D4).
    WriteFailed(BatchError),
}

/// Where a converted entry left its PDF.
enum Staged {
    /// Written by the worker (separate-files mode).
    Written,
    /// Staged for the merge, in plan order.
    Document(RenderDocument),
}

/// Runs the plan with the injected engine (I-09): converts every
/// non-skipped entry, writes the separate PDFs or stages the
/// documents and writes the one merged PDF, and reports. A dry-run
/// plan converts nothing, writes nothing and emits no events. A
/// per-file failure becomes a `Failed` row - the run only fails on
/// output writes (and the merge, which cannot fail on documents
/// this engine produced).
pub fn run(
    engine: &Engine,
    plan: &BatchPlan,
    progress: &dyn Progress,
) -> Result<BatchReport, BatchError> {
    let total = plan.entries.len();
    let merge_target = match &plan.output {
        OutputMode::Merge { file } => Some(file),
        OutputMode::SeparateFiles { .. } => None,
    };

    // The entries that need the engine: a real conversion (not a
    // skip, not a collision error, not a dry-run plan).
    let work: Vec<usize> = plan
        .entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            !plan.dry_run
                && !matches!(
                    entry.action,
                    crate::FileAction::SkipExisting | crate::FileAction::ErrorExisting
                )
        })
        .map(|(index, _)| index)
        .collect();
    let work_set: HashSet<usize> = work.iter().copied().collect();

    // The worker channel: one Mutex-wrapped sender shared by the
    // rayon tasks, one receiver drained by the coordinator below.
    let (tx, rx) = mpsc::channel::<Msg>();
    let tx = Mutex::new(tx);

    let mut rows = Vec::with_capacity(total);
    let mut documents: Vec<RenderDocument> = Vec::new();
    let mut started_seen: HashSet<usize> = HashSet::new();
    let mut outcomes: HashMap<usize, Outcome> = HashMap::new();
    let mut first_write_error: Option<BatchError> = None;
    let mut next = 0usize;
    let mut started_emitted = false;
    let mut received = 0usize;

    // The driver thread hosts the rayon scope (its closure carries
    // only Sync things: the engine, the plan, the shared sender).
    // The coordinator - the loop below, on THIS thread - keeps the
    // receiver and the progress trait, so `Progress` needs no Send
    // or Sync bound: every event still flows from the caller's own
    // thread, exactly like the sequential run.
    std::thread::scope(|thread_scope| {
        thread_scope.spawn(|| {
            rayon::scope(|pool_scope| {
                for index in &work {
                    let entry = &plan.entries[*index];
                    let tx = &tx;
                    let merge_mode = merge_target.is_some();
                    pool_scope.spawn(move |_| {
                        tx.lock()
                            .expect("the batch channel lock")
                            .send(Msg::Started(*index))
                            .expect("the coordinator outlives every worker");
                        let started = Instant::now();
                        let outcome = match engine.compose(&entry.input) {
                            Ok(composed) => {
                                let decision = composed.decision;
                                let pages = composed.document.pages.len();
                                let ms = started.elapsed().as_millis();
                                if merge_mode {
                                    Outcome::Converted {
                                        pages,
                                        ms,
                                        decision,
                                        staged: Staged::Document(composed.document),
                                    }
                                } else {
                                    match render(&composed.document) {
                                        Ok(bytes) => match write_pdf(&entry.output, &bytes) {
                                            Ok(()) => Outcome::Converted {
                                                pages,
                                                ms,
                                                decision,
                                                staged: Staged::Written,
                                            },
                                            Err(err) => Outcome::WriteFailed(err),
                                        },
                                        Err(err) => Outcome::WriteFailed(BatchError::Write(
                                            format!("{}: {err}", entry.output.display()),
                                        )),
                                    }
                                }
                            }
                            Err(err) => {
                                // The row keeps the message, the event keeps
                                // the typed error: EngineError is not Clone,
                                // so the string forms before the move.
                                let message = err.to_string();
                                Outcome::Failed {
                                    message,
                                    error: err,
                                }
                            }
                        };
                        tx.lock()
                            .expect("the batch channel lock")
                            .send(Msg::Done(*index, Box::new(outcome)))
                            .expect("the coordinator outlives every worker");
                    });
                }
            });
        });

        // The coordinator: this very thread. It drains the worker
        // messages and walks the plan in order - the inline entries
        // (skip, collision, dry-run) directly, the worked entries as
        // their messages arrive. Events only ever flow from here.
        loop {
            // Advance as far as the plan and the arrived messages
            // allow. A write failure stops the emission: the run
            // fails with it after the drain (D4).
            while first_write_error.is_none() && next < total {
                let entry = &plan.entries[next];
                if !work_set.contains(&next) {
                    let (status, decision) = match entry.action {
                        crate::FileAction::SkipExisting => {
                            progress.event(BatchEvent::Skipped { index: next });
                            (FileStatus::Skipped, FallbackDecision::Convert)
                        }
                        crate::FileAction::ErrorExisting => {
                            // I-09 amendment / I-12 Q7: the collision
                            // is a row failure, not a run abort. The
                            // engine is never called; the message
                            // names the output and the way out. No
                            // progress event exists for this - the
                            // report row and the exit code carry it.
                            let message = format!(
                                "{}: the output already exists (choose overwrite or skip)",
                                entry.output.display()
                            );
                            (FileStatus::Failed(message), FallbackDecision::Convert)
                        }
                        _ => (FileStatus::Planned, FallbackDecision::Convert),
                    };
                    rows.push(FileReport {
                        input: entry.input.clone(),
                        status,
                        decision,
                    });
                    next += 1;
                    started_emitted = false;
                    continue;
                }
                if !started_emitted && started_seen.contains(&next) {
                    progress.event(BatchEvent::Started {
                        index: next,
                        total,
                        input: entry.input.clone(),
                    });
                    started_emitted = true;
                }
                if let Some(outcome) = outcomes.remove(&next) {
                    match outcome {
                        Outcome::Converted {
                            pages,
                            ms,
                            decision,
                            staged,
                        } => {
                            if let Staged::Document(document) = staged {
                                documents.push(document);
                            }
                            progress.event(BatchEvent::Converted {
                                index: next,
                                pages,
                                ms,
                            });
                            rows.push(FileReport {
                                input: entry.input.clone(),
                                status: FileStatus::Converted { pages, ms },
                                decision,
                            });
                        }
                        Outcome::Failed { message, error } => {
                            progress.event(BatchEvent::Failed { index: next, error });
                            rows.push(FileReport {
                                input: entry.input.clone(),
                                status: FileStatus::Failed(message),
                                decision: FallbackDecision::Convert,
                            });
                        }
                        Outcome::WriteFailed(err) => {
                            first_write_error = Some(err);
                        }
                    }
                    next += 1;
                    started_emitted = false;
                } else {
                    break;
                }
            }

            // Everything received and everything emitted: done.
            if received == work.len() {
                break;
            }
            let msg = rx
                .recv()
                .expect("the workers report one outcome each, in their own order");
            match msg {
                Msg::Started(index) => {
                    started_seen.insert(index);
                }
                Msg::Done(index, outcome) => {
                    outcomes.insert(index, *outcome);
                    received += 1;
                }
            }
        }
    });

    // A write failure fails the run with the first error in plan
    // order (D4: the same return value the sequential run gave).
    if let Some(err) = first_write_error {
        return Err(err);
    }

    let merged = match (merge_target, plan.dry_run) {
        (Some(file), false) if !documents.is_empty() => {
            let document = merge_documents(&documents)
                .map_err(|err| BatchError::Write(format!("{}: {err}", file.display())))?;
            let files = documents.len();
            let pages = document.pages.len();
            let bytes = render(&document)
                .map_err(|err| BatchError::Write(format!("{}: {err}", file.display())))?;
            write_pdf(file, &bytes)?;
            progress.event(BatchEvent::Merged { files, pages });
            Some(MergedSummary {
                file: file.clone(),
                files,
                pages,
            })
        }
        _ => None,
    };

    Ok(BatchReport { rows, merged })
}

/// Writes one PDF, creating the parent directory on demand.
fn write_pdf(path: &Path, bytes: &[u8]) -> Result<(), BatchError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| BatchError::Write(format!("{}: {err}", path.display())))?;
    }
    fs::write(path, bytes).map_err(|err| BatchError::Write(format!("{}: {err}", path.display())))
}

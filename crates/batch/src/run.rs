// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! The execution side of the batch (I-09, realigned to the contract
//! by the micro-task T13a): walks the plan with an injected engine,
//! writes the outputs (or the one merged PDF), reports every file
//! and tells the progress trait everything, in order. Every row
//! carries the fallback decision `engine.compose` produced - the
//! information future tasks prioritize (I-09 `FileReport.decision`).
//! Sequential in T13 (Q12). One failing file never aborts the run:
//! it becomes a `Failed` row and the batch goes on.

use std::fs;
use std::path::{Path, PathBuf};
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
    let mut rows = Vec::with_capacity(total);
    let mut documents: Vec<RenderDocument> = Vec::new();

    for (index, entry) in plan.entries.iter().enumerate() {
        let (status, decision) = match entry.action {
            crate::FileAction::SkipExisting => {
                progress.event(BatchEvent::Skipped { index });
                (FileStatus::Skipped, FallbackDecision::Convert)
            }
            _ if plan.dry_run => (FileStatus::Planned, FallbackDecision::Convert),
            crate::FileAction::ErrorExisting => {
                // I-09 amendment / I-12 Q7: the collision is a row
                // failure, not a run abort. The engine is never
                // called; the message names the output and the way
                // out. No progress event exists for this - the
                // report row and the exit code carry it.
                let message = format!(
                    "{}: the output already exists (choose overwrite or skip)",
                    entry.output.display()
                );
                (FileStatus::Failed(message), FallbackDecision::Convert)
            }
            _ => {
                progress.event(BatchEvent::Started {
                    index,
                    total,
                    input: entry.input.clone(),
                });
                let started = Instant::now();
                match engine.compose(&entry.input) {
                    Ok(composed) => {
                        let decision = composed.decision;
                        let pages = composed.document.pages.len();
                        let ms = started.elapsed().as_millis();
                        if merge_target.is_none() {
                            let bytes = render(&composed.document).map_err(|err| {
                                BatchError::Write(format!("{}: {err}", entry.output.display()))
                            })?;
                            write_pdf(&entry.output, &bytes)?;
                        } else {
                            documents.push(composed.document);
                        }
                        progress.event(BatchEvent::Converted { index, pages, ms });
                        (FileStatus::Converted { pages, ms }, decision)
                    }
                    Err(err) => {
                        // The row keeps the message, the event keeps
                        // the typed error: EngineError is not Clone,
                        // so the string forms before the move.
                        let message = err.to_string();
                        progress.event(BatchEvent::Failed { index, error: err });
                        (FileStatus::Failed(message), FallbackDecision::Convert)
                    }
                }
            }
        };
        rows.push(FileReport {
            input: entry.input.clone(),
            status,
            decision,
        });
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

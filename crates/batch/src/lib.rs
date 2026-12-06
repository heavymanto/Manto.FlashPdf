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

//! Multi-document batch (interface I-09, ratified 11 Nov 2026):
//! discovery of the files to convert (explicit list, or directory
//! with glob filter and optional recursion), deterministic
//! ordering, separate PDFs or one merged PDF, skip/overwrite of
//! existing outputs, dry-run, typed report and a progress trait
//! that CLI and GUI each implement their own way.
//!
//! The engine is injected: `run` receives a `&Engine` and never
//! builds one. The merge fuses the `RenderDocument`s MantoFlashPdf produced
//! in the same batch (I-07 amendment) - no arbitrary PDF is ever
//! parsed. Sequential in T13 (I-09 Q12); rayon arrives at T14.
//!
//! Implemented in T13 (RED `acc23cd`); realigned to the contract
//! text by the micro-task T13a (review finding M1).

mod pattern;
mod plan;
mod run;

/// The process memory limit (the 6 dic 2026 incident: a conversion
/// may fail, never the machine).
pub mod memoria;

use std::path::PathBuf;

pub use pattern::Pattern;
pub use plan::{
    BatchOptions, BatchPlan, ExistingFiles, FileAction, InputSpec, OutputMode, PlannedFile, plan,
};
pub use run::{BatchEvent, BatchReport, FileReport, FileStatus, MergedSummary, Progress, run};

/// Sizes the worker pool the batch runs on (T14b, ADR-0011): the
/// parallel `run` draws its workers from the global rayon pool, and
/// this is the one knob that configures it. Best effort and
/// process-wide: the first call wins, later calls keep the already
/// built pool (an embedding host - tests, a long-lived GUI process -
/// may call it repeatedly; the answer stays "the pool is ready").
/// The output never depends on the count: the T14b parity gate
/// proves byte identity at 2/4/16 workers.
pub fn configure_workers(jobs: usize) {
    // A pool needs at least one worker; zero is a usage error the
    // CLI rejects before reaching here.
    debug_assert!(jobs >= 1, "a worker pool needs at least one worker");
    let _ = rayon::ThreadPoolBuilder::new()
        .num_threads(jobs)
        .build_global();
}

/// Failures of the batch (typed, never a panic): planning problems
/// and output writes. Per-file conversion failures are NOT here -
/// they become `Failed` rows of the report and the batch goes on
/// (I-09 principle: one bad file never aborts the run).
#[non_exhaustive]
#[derive(Debug)]
pub enum BatchError {
    /// The input root does not exist, is not a directory, or
    /// cannot be walked (I-09: the path, not a message).
    InvalidRoot(PathBuf),
    /// The name pattern is not valid (empty, or contains path
    /// separators). The message names the pattern.
    InvalidPattern(String),
    /// An output PDF could not be written (or the merged PDF could
    /// not be produced). The message names the path and the cause.
    Write(String),
}

impl std::fmt::Display for BatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BatchError::InvalidRoot(path) => {
                write!(f, "the input root is invalid: {}", path.display())
            }
            BatchError::InvalidPattern(message) => {
                write!(f, "the name pattern is invalid: {message}")
            }
            BatchError::Write(message) => write!(f, "the output does not write: {message}"),
        }
    }
}

impl std::error::Error for BatchError {}

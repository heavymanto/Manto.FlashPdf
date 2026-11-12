// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! Multi-document batch (interface I-09, ratified 11 Nov 2026):
//! discovery of the files to convert (explicit list, or directory
//! with glob filter and optional recursion), deterministic
//! ordering, separate PDFs or one merged PDF, skip/overwrite of
//! existing outputs, dry-run, typed report and a progress trait
//! that CLI and GUI each implement their own way.
//!
//! The engine is injected: `run` receives a `&Engine` and never
//! builds one. The merge fuses the `RenderDocument`s MantoConvertPdf produced
//! in the same batch (I-07 amendment) - no arbitrary PDF is ever
//! parsed. Sequential in T13 (I-09 Q12); rayon arrives at T14.
//!
//! Implemented in T13 (RED `acc23cd`); realigned to the contract
//! text by the micro-task T13a (review finding M1).

mod pattern;
mod plan;
mod run;

use std::path::PathBuf;

pub use pattern::Pattern;
pub use plan::{
    BatchOptions, BatchPlan, ExistingFiles, FileAction, InputSpec, OutputMode, PlannedFile, plan,
};
pub use run::{BatchEvent, BatchReport, FileReport, FileStatus, MergedSummary, Progress, run};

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

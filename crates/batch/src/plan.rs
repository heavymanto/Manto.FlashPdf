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

//! The planning side of the batch (I-09): discovery of the input
//! files and the output plan - which file goes where, and what
//! happens to an existing output. Pure planning: `plan` never
//! converts, never writes (the dry-run flag just travels along).

use std::fs;
use std::path::{Path, PathBuf};

use crate::{BatchError, Pattern};

/// What the batch converts and where the results go.
#[derive(Debug, Clone)]
pub struct BatchOptions {
    /// The inputs: an explicit list (the drag&drop order is the
    /// merge order) or a directory to discover.
    pub input: InputSpec,
    /// The outputs: one PDF per document, or one merged PDF.
    pub output: OutputMode,
    /// What to do when an output already exists.
    pub existing: ExistingFiles,
    /// Plan only: convert nothing, write nothing.
    pub dry_run: bool,
}

/// The input side of [`BatchOptions`].
#[derive(Debug, Clone)]
pub enum InputSpec {
    /// Discover the `.docx` files of a directory, optionally
    /// filtered by name pattern, optionally recursing into
    /// subdirectories. The result is ordered lexicographically by
    /// path (I-09 Q8) - never by filesystem order.
    Directory {
        /// The root directory.
        root: PathBuf,
        /// Optional name filter (I-09 Q7).
        pattern: Option<Pattern>,
        /// Whether subdirectories are walked too.
        recursive: bool,
    },
    /// Explicit files, in the caller's order (kept verbatim).
    Files(Vec<PathBuf>),
}

/// The output side of [`BatchOptions`].
#[derive(Debug, Clone)]
pub enum OutputMode {
    /// One PDF per input, in this directory, named after the input
    /// stem (`a.docx` -> `a.pdf`; nested inputs keep their bare
    /// stem - a documented flattening).
    SeparateFiles {
        /// The output directory (created on demand at run time).
        dir: PathBuf,
    },
    /// All the inputs fused into one PDF (I-07 amendment): pages in
    /// plan order, page count summed.
    Merge {
        /// The merged PDF path.
        file: PathBuf,
    },
}

/// What to do with an existing output (planned, then honored).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExistingFiles {
    /// Leave the existing output alone (the entry is planned as
    /// skipped and the engine is never called for it).
    Skip,
    /// Replace the existing output.
    Overwrite,
    /// The existing output is an error for this file (I-09
    /// amendment, 11 Nov 2026 - the I-12 Q7 default): the run fails
    /// the row without calling the engine, and the batch goes on.
    Error,
}

/// The planned batch: what `run` executes (I-09 `BatchPlan`). The
/// plan carries the whole `OutputMode` - not a bare merge path - so
/// `run` tells "one shared output" from the separate-file mode on
/// the plan alone, and the dry-run flag travels with it.
#[derive(Debug, Clone)]
pub struct BatchPlan {
    /// The entries, in execution order.
    pub entries: Vec<PlannedFile>,
    /// The output side: one PDF per entry, or the one merged PDF.
    pub output: OutputMode,
    /// Whether `run` should only report (convert nothing, write
    /// nothing, emit no progress).
    pub dry_run: bool,
}

/// One planned conversion.
#[derive(Debug, Clone)]
pub struct PlannedFile {
    /// The input `.docx`.
    pub input: PathBuf,
    /// The output PDF (the per-file target, or the shared merge
    /// target in merge mode - the skip/overwrite action refers to
    /// it either way).
    pub output: PathBuf,
    /// What `run` does with the output.
    pub action: FileAction,
}

/// The planned action for one output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileAction {
    /// Write a new output.
    Write,
    /// The output exists and the options say skip.
    SkipExisting,
    /// The output exists and the options say overwrite.
    OverwriteExisting,
    /// The output exists and the options say that is an error (I-09
    /// amendment): `run` fails this row without calling the engine.
    ErrorExisting,
}

/// Builds the plan (I-09): discovery, output paths, actions. Never
/// converts, never writes - a missing output directory is not an
/// error here, `run` creates it on demand.
pub fn plan(options: &BatchOptions) -> Result<BatchPlan, BatchError> {
    let inputs = discover(options)?;
    let entries = inputs
        .into_iter()
        .map(|input| {
            let output = target(&options.output, &input);
            let action = action_for(&output, options.existing);
            PlannedFile {
                input,
                output,
                action,
            }
        })
        .collect();
    Ok(BatchPlan {
        entries,
        output: options.output.clone(),
        dry_run: options.dry_run,
    })
}

/// The inputs of the plan: explicit files in caller order, or the
/// lexicographically sorted discovery of a directory.
fn discover(options: &BatchOptions) -> Result<Vec<PathBuf>, BatchError> {
    match &options.input {
        InputSpec::Files(files) => Ok(files.clone()),
        InputSpec::Directory {
            root,
            pattern,
            recursive,
        } => {
            if !root.is_dir() {
                return Err(BatchError::InvalidRoot(root.clone()));
            }
            let mut found = Vec::new();
            // A walk failure is the same typed error: the contract
            // carries the path, not the io detail (I-09).
            walk(root, *recursive, &mut found)
                .map_err(|_| BatchError::InvalidRoot(root.clone()))?;
            // I-09 Q8: lexicographic on the full path, independent
            // of the filesystem order.
            found.sort();
            Ok(found
                .into_iter()
                .filter(|path| {
                    pattern.as_ref().is_none_or(|pattern| {
                        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
                        match name {
                            Some(name) => pattern.matches(&name),
                            None => false,
                        }
                    })
                })
                .collect())
        }
    }
}

/// Collects every `.docx` file under `dir` (extension
/// case-insensitive), recursing when asked.
fn walk(dir: &Path, recursive: bool, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            if recursive {
                walk(&path, recursive, out)?;
            }
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("docx"))
        {
            out.push(path);
        }
    }
    Ok(())
}

/// The output path of one input.
fn target(output: &OutputMode, input: &Path) -> PathBuf {
    match output {
        OutputMode::SeparateFiles { dir } => {
            let stem = input.file_stem().map(|s| s.to_string_lossy().into_owned());
            match stem {
                Some(stem) => dir.join(format!("{stem}.pdf")),
                None => dir.clone(),
            }
        }
        OutputMode::Merge { file } => file.clone(),
    }
}

/// The planned action for one output: what exists and what the
/// options say about it.
fn action_for(output: &Path, existing: ExistingFiles) -> FileAction {
    if !output.exists() {
        return FileAction::Write;
    }
    match existing {
        ExistingFiles::Skip => FileAction::SkipExisting,
        ExistingFiles::Overwrite => FileAction::OverwriteExisting,
        ExistingFiles::Error => FileAction::ErrorExisting,
    }
}

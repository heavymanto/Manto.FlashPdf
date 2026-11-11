// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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
}

/// The planned batch: what `run` executes. Carries the dry-run flag
/// and, in merge mode, the merge target - the entries alone cannot
/// tell "one shared output" from a coincidence of paths.
#[derive(Debug, Clone)]
pub struct Plan {
    /// The entries, in execution order.
    pub entries: Vec<PlannedFile>,
    /// The merged-PDF target (`Some` in merge mode).
    pub merge: Option<PathBuf>,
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
}

/// Builds the plan (I-09): discovery, output paths, actions. Never
/// converts, never writes - a missing output directory is not an
/// error here, `run` creates it on demand.
pub fn plan(options: &BatchOptions) -> Result<Plan, BatchError> {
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
    Ok(Plan {
        entries,
        merge: match &options.output {
            OutputMode::Merge { file } => Some(file.clone()),
            OutputMode::SeparateFiles { .. } => None,
        },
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
                return Err(BatchError::InvalidRoot(format!(
                    "{} is not a directory",
                    root.display()
                )));
            }
            let mut found = Vec::new();
            walk(root, *recursive, &mut found)
                .map_err(|err| BatchError::InvalidRoot(format!("{}: {err}", root.display())))?;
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
    }
}

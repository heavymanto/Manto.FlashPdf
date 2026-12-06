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

//! MantoFlashPdf command line library (task T14, interface I-12): the
//! complete user surface. The single-document form (`MantoFlashPdf-CLI in.docx
//! out.pdf`) keeps the T12/T13 behavior (byte-identical gate); the
//! batch form - one polymorphic positional plus flags - drives
//! `batch` (I-09) over one engine. The CLI holds no conversion,
//! discovery or merge logic: it parses the arguments (clap 4
//! minimal, ADR-0008), composes the request, prints the progress on
//! stderr and writes the JSON report (serde_json, ADR-0008).
//!
//! Testability (I-12 amendment, 11 Nov 2026): [`parse`] and
//! [`run_with`] split the surface so the L1 suites stay hermetic -
//! the engine is injected and the machine's fonts are never
//! touched (I-04 Q4 precedent). [`run`] is the production
//! composition: parse, one engine with the production defaults,
//! `run_with`. The binary (`src/main.rs`) is one line over `run`.
//!
//! Path resolution (RED-time surface decision, reported for
//! ratification): the batch is anchored to its input root - the
//! directory of a file input, the root of a directory/glob input -
//! and every relative flag path (`--out-dir`, `--merge`,
//! `--report`) resolves against that anchor, like the report paths
//! already do (I-12 Q5: relative to the plan root).

pub use engine::{align, compose};

/// The conversion failure of the single-document form: the engine
/// error, under its historical CLI name.
pub use engine::EngineError as ConvertError;

mod report;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use batch::{
    BatchError, BatchEvent, BatchOptions, ExistingFiles, FileStatus, InputSpec, OutputMode,
    Pattern, Progress,
};
use engine::Engine;

/// The parsed command line (I-12): one of the two forms.
#[derive(Debug, Clone)]
pub struct Cli {
    /// What to do.
    pub command: Command,
}

/// One of the two forms of the command line (I-12).
#[derive(Debug, Clone)]
pub enum Command {
    /// `MantoFlashPdf-CLI in.docx out.pdf` - unchanged since T12 (the
    /// byte-identical gate): two positionals, no flags, exit 0/1.
    Single {
        /// The input `.docx`.
        input: PathBuf,
        /// The output PDF.
        output: PathBuf,
    },
    /// The batch form: one polymorphic positional plus flags.
    Batch(BatchArgs),
}

/// The batch form arguments (I-12).
#[derive(Debug, Clone)]
pub struct BatchArgs {
    /// The polymorphic input positional.
    pub input: InputArg,
    /// Where the PDFs go.
    pub output: OutputArg,
    /// The JSON report path, if asked for.
    pub report: Option<PathBuf>,
    /// What to do with an existing output.
    pub existing: Existing,
    /// Plan only: convert nothing, write nothing.
    pub dry_run: bool,
    /// The worker count of the batch pool (T14b, ADR-0011): `None`
    /// is the default pool (every logical core), `Some(1)` the
    /// one-worker flavor. The output never depends on it.
    pub jobs: Option<usize>,
    /// The process memory limit in megabytes (the 6 dic 2026
    /// incident): `None` falls back to the
    /// `MANTOFLASHPDF_MAX_MEMORY` environment variable, then to the
    /// 4 GB default. The limit is a Windows Job Object: a run-away
    /// conversion dies with the process, never with the machine.
    pub max_memory: Option<u64>,
}

/// The polymorphic input positional (I-12), classified lexically -
/// no filesystem access: a glob character anywhere wins, then the
/// `.docx` extension marks one explicit file, anything else is a
/// directory root. A non-existent path without extension therefore
/// plans (and fails) as an invalid root, exit 2.
#[derive(Debug, Clone)]
pub enum InputArg {
    /// One explicit file (I-09 `InputSpec::Files`).
    File(PathBuf),
    /// A directory to discover.
    Directory {
        /// The root directory.
        root: PathBuf,
        /// The optional name filter (`--pattern`).
        pattern: Option<String>,
        /// Whether subdirectories are walked too (`--recursive`).
        recursive: bool,
    },
    /// A glob pattern: the literal prefix directory plus the
    /// file-name pattern. Never recursive (the I-09 pattern has no
    /// `**`: `--recursive` with a glob is a usage error).
    Glob {
        /// The directory of the literal prefix (`.` for a bare
        /// pattern).
        root: PathBuf,
        /// The file-name glob.
        pattern: String,
    },
}

/// The output side of the batch form (I-12).
#[derive(Debug, Clone)]
pub enum OutputArg {
    /// `--out-dir`: one PDF per input in this directory.
    OutDir(PathBuf),
    /// `--merge`: one fused PDF, in plan order.
    Merge(PathBuf),
    /// The default: next to the source (file input), or the input
    /// root (directory/glob input).
    Default,
}

/// The collision policy of the batch form (I-12): the default is
/// the error - a failing row, not a run abort (Q7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    /// The row fails, the batch continues, exit 1 (Q7 default).
    Error,
    /// Replace the existing output.
    Overwrite,
    /// Leave the existing output alone (the row is skipped, not an
    /// error).
    Skip,
}

/// A usage error (exit 2, I-12): malformed arguments, an invalid
/// flag combination, an invalid pattern or an invalid root. The
/// binary prints the message; `--help` prints on stdout instead
/// and exits 0.
#[derive(Debug)]
pub struct UsageError {
    message: String,
    help: bool,
}

impl UsageError {
    /// A semantic usage error clap cannot see (flag combinations
    /// that depend on the resolved input kind).
    fn semantic(message: impl Into<String>) -> UsageError {
        UsageError {
            message: message.into(),
            help: false,
        }
    }

    /// Whether this "error" is the help text: it prints on stdout
    /// and exits 0.
    pub fn is_help(&self) -> bool {
        self.help
    }

    /// Prints the message where it belongs: help on stdout, errors
    /// on stderr.
    pub fn print(&self) {
        if self.help {
            println!("{}", self.message);
        } else {
            eprintln!("MantoFlashPdf-CLI: {}", self.message);
        }
    }
}

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// Parses the arguments (program name first, like
/// `std::env::args_os` yields them). Pure: no filesystem access -
/// the input positional is classified lexically.
pub fn parse<I>(args: I) -> Result<Cli, UsageError>
where
    I: IntoIterator<Item = OsString>,
{
    let matches = clap_command()
        .try_get_matches_from(args)
        .map_err(clap_usage_error)?;
    let input = matches
        .get_one::<PathBuf>("input")
        .expect("the input positional is required")
        .clone();
    let output = matches.get_one::<PathBuf>("output").cloned();
    let out_dir = matches.get_one::<PathBuf>("out-dir").cloned();
    let merge = matches.get_one::<PathBuf>("merge").cloned();
    let report = matches.get_one::<PathBuf>("report").cloned();
    let pattern = matches.get_one::<String>("pattern").cloned();
    let recursive = matches.get_flag("recursive");
    let dry_run = matches.get_flag("dry-run");
    let overwrite = matches.get_flag("overwrite");
    let skip = matches.get_flag("skip");
    let jobs = matches.get_one::<usize>("jobs").copied();
    let max_memory = matches.get_one::<u64>("max-memory").copied();

    // The single-document form: two positionals and nothing else -
    // not even --report (I-12: the certified T12/T13 shape).
    if let Some(output) = output {
        let flagged = out_dir.is_some()
            || merge.is_some()
            || report.is_some()
            || pattern.is_some()
            || recursive
            || dry_run
            || overwrite
            || skip
            || jobs.is_some()
            || max_memory.is_some();
        if flagged {
            return Err(UsageError::semantic(
                "the single-document form (MantoFlashPdf-CLI <in.docx> <out.pdf>) takes no flags",
            ));
        }
        return Ok(Cli {
            command: Command::Single { input, output },
        });
    }

    // The batch form: the flags that filter or walk only make
    // sense for a directory input - a file or glob input is
    // already exact.
    let input_arg = match classify(&input) {
        InputArg::Directory { root, .. } => InputArg::Directory {
            root,
            pattern,
            recursive,
        },
        other => {
            if pattern.is_some() {
                return Err(UsageError::semantic(
                    "--pattern filters a directory input: a file or glob input is already exact",
                ));
            }
            if recursive {
                return Err(UsageError::semantic(
                    "--recursive walks a directory input: a file or glob input is already exact",
                ));
            }
            other
        }
    };
    let output_arg = if let Some(dir) = out_dir {
        OutputArg::OutDir(dir)
    } else if let Some(file) = merge {
        OutputArg::Merge(file)
    } else {
        OutputArg::Default
    };
    let existing = if overwrite {
        Existing::Overwrite
    } else if skip {
        Existing::Skip
    } else {
        Existing::Error
    };
    Ok(Cli {
        command: Command::Batch(BatchArgs {
            input: input_arg,
            output: output_arg,
            report,
            existing,
            dry_run,
            jobs,
            max_memory,
        }),
    })
}

/// Executes a parsed command line against the injected engine
/// (I-12 amendment): the exit code is the whole outcome - 0 no
/// failed row, 1 one or more (or a write failure), 2 usage.
/// Progress goes to stderr, one line per event; the JSON report is
/// the only structured artifact.
pub fn run_with(engine: &Engine, cli: &Cli) -> ExitCode {
    match &cli.command {
        Command::Single { input, output } => run_single(engine, input, output),
        Command::Batch(args) => run_batch(engine, args),
    }
}

/// The production entry point (I-12): parse, one engine with the
/// production defaults (the font store is scanned once and shared
/// by the whole batch), execute. Usage errors print and exit 2.
pub fn run<I>(args: I) -> ExitCode
where
    I: IntoIterator<Item = OsString>,
{
    let cli = match parse(args) {
        Ok(cli) => cli,
        Err(err) => {
            if err.is_help() {
                err.print();
                return ExitCode::SUCCESS;
            }
            err.print();
            return ExitCode::from(2);
        }
    };
    // The memory wall (the 6 dic 2026 incident: a conversion may
    // fail, never the machine): the flag wins, the environment
    // speaks second, the 4 GB default stands. Applied before the
    // engine builds - before any document is touched.
    let limite = match &cli.command {
        Command::Batch(args) => args.max_memory,
        Command::Single { .. } => None,
    }
    .or_else(batch::memoria::limite_dall_ambiente)
    .unwrap_or(batch::memoria::LIMITE_PREDEFINITO_MB);
    if let Err(errore) = batch::memoria::avvia_limite(limite) {
        eprintln!("MantoFlashPdf-CLI: the memory limit does not apply: {errore}");
        return ExitCode::FAILURE;
    }
    let engine = match Engine::new(&engine::EngineOptions::default()) {
        Ok(engine) => engine,
        Err(err) => {
            eprintln!("MantoFlashPdf-CLI: {err}");
            return ExitCode::FAILURE;
        }
    };
    run_with(&engine, &cli)
}

/// The single-document form: the T12/T13 behavior, exit 0/1.
fn run_single(engine: &Engine, input: &Path, output: &Path) -> ExitCode {
    // The memory watchdog's last words name the file.
    batch::memoria::segna_file_corrente(Some(input.display().to_string()));
    match engine.convert(input) {
        Ok(conversion) => match write_file(output, &conversion.pdf) {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                eprintln!("MantoFlashPdf-CLI: the output does not write: {err}");
                ExitCode::FAILURE
            }
        },
        Err(err) => {
            eprintln!("MantoFlashPdf-CLI: {err}");
            ExitCode::FAILURE
        }
    }
}

/// The batch form: compose the `batch` options, plan, run, report.
fn run_batch(engine: &Engine, args: &BatchArgs) -> ExitCode {
    // T14b (ADR-0011): size the worker pool before the run, when
    // asked. Best effort and process-wide (first call wins); the
    // default - no flag - is every logical core.
    if let Some(jobs) = args.jobs {
        batch::configure_workers(jobs);
    }
    // The anchor of the batch: every relative flag path and every
    // report path resolves against it (see the module docs).
    let anchor = match &args.input {
        InputArg::File(path) => parent_or_dot(path),
        InputArg::Directory { root, .. } | InputArg::Glob { root, .. } => root.clone(),
    };
    let pattern = match &args.input {
        InputArg::Directory {
            pattern: Some(text),
            ..
        }
        | InputArg::Glob { pattern: text, .. } => match Pattern::new(text) {
            Ok(pattern) => Some(pattern),
            Err(err) => {
                eprintln!("MantoFlashPdf-CLI: {err}");
                return ExitCode::from(2);
            }
        },
        _ => None,
    };
    let input = match &args.input {
        InputArg::File(path) => InputSpec::Files(vec![path.clone()]),
        InputArg::Directory {
            root, recursive, ..
        } => InputSpec::Directory {
            root: root.clone(),
            pattern,
            recursive: *recursive,
        },
        InputArg::Glob { root, .. } => InputSpec::Directory {
            root: root.clone(),
            pattern,
            recursive: false,
        },
    };
    let output = match &args.output {
        OutputArg::OutDir(dir) => OutputMode::SeparateFiles {
            dir: resolve(dir, &anchor),
        },
        OutputArg::Merge(file) => OutputMode::Merge {
            file: resolve(file, &anchor),
        },
        OutputArg::Default => OutputMode::SeparateFiles {
            dir: anchor.clone(),
        },
    };
    let options = BatchOptions {
        input,
        output,
        existing: match args.existing {
            Existing::Error => ExistingFiles::Error,
            Existing::Overwrite => ExistingFiles::Overwrite,
            Existing::Skip => ExistingFiles::Skip,
        },
        dry_run: args.dry_run,
    };
    let plan = match batch::plan(&options) {
        Ok(plan) => plan,
        Err(err) => {
            // An invalid root or pattern is a usage problem (the
            // user typed the wrong thing); anything else is a
            // failure (I-12 exit-code table).
            let code = match err {
                BatchError::InvalidRoot(_) | BatchError::InvalidPattern(_) => 2,
                _ => 1,
            };
            eprintln!("MantoFlashPdf-CLI: {err}");
            return ExitCode::from(code);
        }
    };
    if plan.dry_run {
        // I-12: the dry-run prints the plan on stderr and writes
        // nothing - not even the report.
        for entry in &plan.entries {
            eprintln!(
                "would convert: {} -> {}",
                entry.input.display(),
                entry.output.display()
            );
        }
        return ExitCode::SUCCESS;
    }
    let progress = StderrProgress;
    let outcome = match batch::run(engine, &plan, &progress) {
        Ok(outcome) => outcome,
        Err(err) => {
            eprintln!("MantoFlashPdf-CLI: {err}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(report_path) = &args.report {
        let path = resolve(report_path, &anchor);
        if let Err(err) = report::write(&path, &outcome, &anchor) {
            eprintln!("MantoFlashPdf-CLI: the report does not write: {err}");
            return ExitCode::FAILURE;
        }
    }
    if outcome
        .rows
        .iter()
        .any(|row| matches!(row.status, FileStatus::Failed(_)))
    {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// The clap command (ADR-0008: Builder API, minimal features).
fn clap_command() -> clap::Command {
    use clap::Arg;
    clap::Command::new("MantoFlashPdf-CLI")
        .about("Convert DOCX to PDF: one file, or a whole batch")
        .arg(
            Arg::new("input")
                .value_parser(clap::value_parser!(PathBuf))
                .required(true)
                .index(1)
                .help("A .docx file, a directory, or a glob pattern"),
        )
        .arg(
            Arg::new("output")
                .value_parser(clap::value_parser!(PathBuf))
                .index(2)
                .help(
                    "The output PDF (single-document form: MantoFlashPdf-CLI <in.docx> <out.pdf>)",
                ),
        )
        .arg(
            Arg::new("out-dir")
                .long("out-dir")
                .value_name("DIR")
                .value_parser(clap::value_parser!(PathBuf))
                .conflicts_with("merge")
                .help("Write one PDF per input into this directory"),
        )
        .arg(
            Arg::new("merge")
                .long("merge")
                .value_name("PDF")
                .value_parser(clap::value_parser!(PathBuf))
                .conflicts_with("out-dir")
                .help("Fuse every input into one PDF, in plan order"),
        )
        .arg(
            Arg::new("report")
                .long("report")
                .value_name("JSON")
                .value_parser(clap::value_parser!(PathBuf))
                .help("Write the JSON report here"),
        )
        .arg(
            Arg::new("pattern")
                .long("pattern")
                .value_name("GLOB")
                .value_parser(clap::value_parser!(String))
                .help("Filter directory inputs by file name"),
        )
        .arg(
            Arg::new("recursive")
                .long("recursive")
                .action(clap::ArgAction::SetTrue)
                .help("Walk subdirectories too (directory inputs only)"),
        )
        .arg(
            Arg::new("dry-run")
                .long("dry-run")
                .action(clap::ArgAction::SetTrue)
                .help("Plan only: convert nothing, write nothing"),
        )
        .arg(
            Arg::new("overwrite")
                .long("overwrite")
                .action(clap::ArgAction::SetTrue)
                .conflicts_with("skip")
                .help("Replace existing outputs"),
        )
        .arg(
            Arg::new("skip")
                .long("skip")
                .action(clap::ArgAction::SetTrue)
                .conflicts_with("overwrite")
                .help("Leave existing outputs alone"),
        )
        .arg(
            Arg::new("jobs")
                .long("jobs")
                .value_name("N")
                .value_parser(clap::builder::RangedU64ValueParser::<usize>::new().range(1..))
                .help("Worker count of the batch pool (default: every logical core)"),
        )
        .arg(
            Arg::new("max-memory")
                .long("max-memory")
                .value_name("MB")
                .value_parser(clap::builder::RangedU64ValueParser::<u64>::new().range(1..))
                .help(
                    "Process memory limit in MB (default: 4096, or the \
                     MANTOFLASHPDF_MAX_MEMORY environment variable)",
                ),
        )
}

/// Converts a clap failure into the CLI usage error.
fn clap_usage_error(err: clap::Error) -> UsageError {
    // `--help` is not a failure to hide on stderr: it prints the
    // help on stdout and exits 0 (the caller decides through
    // [`UsageError::is_help`]).
    let help = matches!(
        err.kind(),
        clap::error::ErrorKind::DisplayHelp | clap::error::ErrorKind::DisplayVersion
    );
    UsageError {
        message: err.to_string(),
        help,
    }
}

/// Classifies the input positional lexically (I-12): a glob
/// character anywhere wins, then the `.docx` extension marks one
/// explicit file, anything else is a directory root.
fn classify(input: &Path) -> InputArg {
    let text = input.to_string_lossy();
    if text.contains('*') || text.contains('?') {
        return InputArg::Glob {
            root: parent_or_dot(input),
            pattern: input
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
        };
    }
    let is_docx = input
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("docx"));
    if is_docx {
        InputArg::File(input.to_path_buf())
    } else {
        InputArg::Directory {
            root: input.to_path_buf(),
            pattern: None,
            recursive: false,
        }
    }
}

/// The parent of a path, `.` when the path has no directory part.
fn parent_or_dot(path: &Path) -> PathBuf {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Resolves a flag path against the batch anchor when relative.
fn resolve(path: &Path, anchor: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        anchor.join(path)
    }
}

/// Writes a file, creating the parent directory on demand.
fn write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, bytes)
}

/// The CLI progress (I-12): one line per event on stderr - stdout
/// stays clean for scripting, the JSON report is the structured
/// channel.
struct StderrProgress;

impl Progress for StderrProgress {
    fn event(&self, event: BatchEvent) {
        match event {
            BatchEvent::Started {
                index,
                total,
                input,
            } => {
                // The memory watchdog's last words name the file (the
                // 6 dic 2026 incident order).
                batch::memoria::segna_file_corrente(Some(input.display().to_string()));
                eprintln!("[{}/{}] {}", index + 1, total, input.display())
            }
            BatchEvent::Converted { pages, ms, .. } => {
                eprintln!("    converted: {pages} pages in {ms} ms")
            }
            BatchEvent::Failed { error, .. } => eprintln!("    failed: {error}"),
            BatchEvent::Skipped { .. } => eprintln!("    skipped: the output already exists"),
            BatchEvent::Merged { files, pages } => {
                eprintln!("merged {files} documents into {pages} pages")
            }
        }
    }
}

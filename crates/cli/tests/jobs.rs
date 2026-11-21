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

//! L1 tests of the `--jobs` flag (interface I-12, task T14b, ADR-0011):
//! the batch parallelism knob ratified at the T14b passo 0 (Q3). The
//! flag takes the worker count (default: every logical core, i.e. the
//! rayon default pool), `1` means one worker, `0` is a usage error,
//! and the single-document form keeps taking no flags at all.
//!
//! RED stage: compile-time. `BatchArgs` has no `jobs` field yet
//! (E0609), and clap rejects the unknown flag.
//!
//! The flag only sizes the worker pool: the output never depends on
//! it (the parity gate of T14b proves byte identity at 2/4/16
//! threads), so these tests pin the parsing surface and the pool
//! configuration tolerance, never the timing.

use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;

use cli::{Cli, Command, UsageError, run_with};
use engine::{Engine, EngineOptions};

#[path = "../../engine/tests/support/mod.rs"]
mod support;

use support::{TempDir, font_config, write_docx, write_probe_font};

// ------------------------------------------------------------- helpers

/// Parses a literal argument vector (program name first).
fn parse(args: &[&str]) -> Result<Cli, UsageError> {
    cli::parse(args.iter().map(OsString::from))
}

/// Parses an argument vector with real paths in it.
fn parse_os(args: &[OsString]) -> Result<Cli, UsageError> {
    cli::parse(args.iter().cloned())
}

/// The hermetic engine over the fixture directory (probe font only).
fn hermetic_engine(dir: &TempDir) -> Engine {
    let options = EngineOptions {
        fonts: font_config(dir),
    };
    Engine::new(&options).expect("the hermetic engine builds")
}

/// The batch arguments of a parsed CLI (panics on the other form).
fn batch_args(cli: &Cli) -> &cli::BatchArgs {
    match &cli.command {
        Command::Batch(args) => args,
        Command::Single { .. } => panic!("expected the batch form"),
    }
}

// ------------------------------------------------------- parsing: jobs

/// `--jobs 4` parses in the batch form and lands on the arguments.
#[test]
fn jobs_flag_parses_in_batch_form() {
    let cli = parse(&["MantoConvertPdf-CLI", "--jobs", "4", "root"]).expect("parse succeeds");
    assert_eq!(batch_args(&cli).jobs, Some(4));
}

/// Without the flag the batch form defaults to `None` (the rayon
/// default pool, every logical core).
#[test]
fn jobs_defaults_to_none() {
    let cli = parse(&["MantoConvertPdf-CLI", "root"]).expect("parse succeeds");
    assert_eq!(batch_args(&cli).jobs, None);
}

/// `--jobs 1` is valid: one worker, the sequential-flavored pool.
#[test]
fn jobs_one_is_valid() {
    let cli = parse(&["MantoConvertPdf-CLI", "--jobs", "1", "root"]).expect("parse succeeds");
    assert_eq!(batch_args(&cli).jobs, Some(1));
}

/// `--jobs 0` is a usage error (a pool needs at least one worker),
/// not a silent clamp.
#[test]
fn jobs_zero_is_rejected() {
    let err = parse(&["MantoConvertPdf-CLI", "--jobs", "0", "root"]).expect_err("zero is rejected");
    assert!(!err.is_help(), "a value error is not the help text");
}

/// The single-document form keeps its certified shape: no flags, not
/// even `--jobs` (the semantic "takes no flags" error, exit 2).
#[test]
fn jobs_is_rejected_in_single_form() {
    let err = parse(&["MantoConvertPdf-CLI", "in.docx", "out.pdf", "--jobs", "2"])
        .expect_err("the single form takes no flags");
    let message = err.to_string();
    assert!(
        message.contains("no flags"),
        "the error must be the single-form semantic one: {message}"
    );
}

/// The flag composes with the other batch flags (here `--out-dir`).
#[test]
fn jobs_composes_with_out_dir() {
    let cli = parse(&[
        "MantoConvertPdf-CLI",
        "--jobs",
        "2",
        "--out-dir",
        "out",
        "root",
    ])
    .expect("parse succeeds");
    assert_eq!(batch_args(&cli).jobs, Some(2));
}

// ------------------------------------------------- pool configuration

/// `run_with` configures the global worker pool once per process:
/// calling it twice (the embedding scenario - tests, a long-lived
/// GUI host) must not fail on the second pool initialization. Both
/// runs convert the same fixture and exit 0.
#[test]
fn run_with_tolerates_repeated_pool_configuration() {
    let dir = TempDir::new("jobs-pool");
    write_probe_font(&dir);
    write_docx(&dir, "one.docx", &["one"]);
    write_docx(&dir, "two.docx", &["two"]);
    let out = dir.path().join("out");
    let engine = hermetic_engine(&dir);

    // `--overwrite`: the second run finds the first run's PDFs, and
    // the default collision rule (error per row, Q7) would fail it -
    // the same fixture correction the T14 determinism test needed.
    for jobs in ["2", "4"] {
        let args: Vec<OsString> = vec![
            "MantoConvertPdf-CLI".into(),
            "--jobs".into(),
            jobs.into(),
            "--overwrite".into(),
            "--out-dir".into(),
            out.as_os_str().to_owned(),
            dir.path().as_os_str().to_owned(),
        ];
        let cli = parse_os(&args).expect("parse succeeds");
        let code = run_with(&engine, &cli);
        assert!(
            code == ExitCode::SUCCESS,
            "run with --jobs {jobs} failed: {code:?}"
        );
    }
    let one = out.join("one.pdf");
    assert!(
        std::fs::read(&one).is_ok_and(|bytes| bytes.starts_with(b"%PDF-")),
        "{} is a PDF",
        Path::new(&one).display()
    );
}

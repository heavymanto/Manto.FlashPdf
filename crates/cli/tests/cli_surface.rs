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

//! L1 tests of the complete CLI surface (interface I-12, task T14):
//! argument parsing (the two forms, the polymorphic positional, the
//! mutual exclusions, the defaults), the exit-code contract (0/1/2)
//! and the JSON report schema (Q5). The executable core takes an
//! injected engine so the suite stays hermetic (I-04 Q4 precedent:
//! the tests never touch the machine's fonts); `run` - parse plus
//! one production engine - is the composition covered by the corpus
//! gates (Q6) exactly like the T12/T13 file-level entry point was.
//!
//! The default collision rule (Q7: error per file, batch continues,
//! exit 1) needs an `ExistingFiles::Error` variant that I-09 does
//! not have yet: the amendment is proposed at GREEN, this RED pins
//! the ratified I-12 behavior.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use cli::{Cli, Command, Existing, InputArg, OutputArg, UsageError, run_with};
use engine::{Engine, EngineOptions};

#[path = "../../engine/tests/support/mod.rs"]
mod support;

use support::{TABLE_BODY, TempDir, font_config, write_docx, write_docx_with_body};

// ------------------------------------------------------------- helpers

/// Parses a literal argument vector (program name first, like
/// `std::env::args_os` yields it).
fn parse(args: &[&str]) -> Result<Cli, UsageError> {
    cli::parse(args.iter().map(OsString::from))
}

/// Parses an argument vector with real paths in it.
fn parse_os(args: &[OsString]) -> Result<Cli, UsageError> {
    cli::parse(args.iter().cloned())
}

/// A batch-form CLI over `input` (one positional) plus extra flags.
fn batch_cli(input: &Path, extra: &[&str]) -> Cli {
    let mut args: Vec<OsString> = vec!["MantoConvertPdf-CLI".into(), input.as_os_str().to_owned()];
    args.extend(extra.iter().map(OsString::from));
    parse_os(&args).expect("parse succeeds")
}

/// The hermetic engine over the fixture directory (probe font only).
fn hermetic_engine(dir: &TempDir) -> Engine {
    let options = EngineOptions {
        fonts: font_config(dir),
    };
    Engine::new(&options).expect("the hermetic engine builds")
}

/// Runs `cli` against `engine`, asserting success (exit code 0).
fn run_ok(engine: &Engine, cli: &Cli) {
    let code = run_with(engine, cli);
    assert!(code == ExitCode::SUCCESS, "expected exit 0, got {code:?}");
}

fn run_code(engine: &Engine, cli: &Cli) -> ExitCode {
    run_with(engine, cli)
}

/// The PDF magic of the first bytes of `path`, asserted.
fn assert_pdf(path: &Path) {
    let bytes = std::fs::read(path).unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    assert!(
        bytes.starts_with(b"%PDF-"),
        "{} does not start with the PDF magic",
        path.display()
    );
}

// ------------------------------------------------------ parsing: forms

#[test]
fn the_binary_is_named_after_the_product() {
    // Micro-task T15c (the family naming, reviser decision 19 nov
    // 2026): the CLI binary is `MantoConvertPdf-CLI`, side by side
    // with `MantoConvertPdf-GUI`, like the other Manto products. The
    // declaration-test precedent (T14c, the signature pins): the
    // artifact name is part of the product surface, and this is the
    // only L1 place it lives.
    let manifest = include_str!("../Cargo.toml");
    assert!(
        manifest.contains("[[bin]]"),
        "the cli crate must declare its binary"
    );
    assert!(
        manifest.contains("name = \"MantoConvertPdf-CLI\""),
        "the product binary must be MantoConvertPdf-CLI (family naming), \
         not the old mantoconvert"
    );
}

#[test]
fn the_help_usage_names_the_product_binary() {
    // Micro-task T14c: the usage line of --help follows the invoked
    // name (argv[0], what the binary filename will be), not the
    // clap `Command::new` string - this pins that behavior with the
    // product name.
    let err = parse(&["MantoConvertPdf-CLI", "--help"]).expect_err("help is a usage stop");
    assert!(err.is_help(), "--help must be the help text, not an error");
    let message = err.to_string();
    assert!(
        message.contains("Usage: MantoConvertPdf-CLI"),
        "the usage line must name the product binary: {message}"
    );
    assert!(
        !message.contains("Usage: mantoconvert"),
        "the old mantoconvert name must be gone from the usage line"
    );
}

#[test]
fn usage_messages_name_the_product_binary() {
    // Micro-task T14c: the semantic usage errors spell the
    // single-document form with the binary name.
    let err = parse(&["MantoConvertPdf-CLI", "in.docx", "out.pdf", "--dry-run"])
        .expect_err("flags are rejected in the single form");
    let message = err.to_string();
    assert!(
        message.contains("MantoConvertPdf-CLI <in.docx> <out.pdf>"),
        "the usage message must name the product binary: {message}"
    );
}

#[test]
fn two_positionals_parse_as_the_single_command() {
    let cli = parse(&["MantoConvertPdf-CLI", "in.docx", "out.pdf"]).expect("parse succeeds");
    match cli.command {
        Command::Single { input, output } => {
            assert_eq!(input, PathBuf::from("in.docx"));
            assert_eq!(output, PathBuf::from("out.pdf"));
        }
        Command::Batch(_) => panic!("two positionals must be the single form"),
    }
}

#[test]
fn the_single_command_rejects_any_flag() {
    // I-12: two positionals, no flags at all - not even --report.
    let result = parse(&[
        "MantoConvertPdf-CLI",
        "in.docx",
        "out.pdf",
        "--report",
        "r.json",
    ]);
    assert!(
        result.is_err(),
        "a flag in the single form is a usage error"
    );
}

#[test]
fn a_missing_input_is_a_usage_error() {
    assert!(parse(&["MantoConvertPdf-CLI"]).is_err());
    assert!(parse(&[]).is_err());
}

// ---------------------------------------------- parsing: batch inputs

#[test]
fn a_single_file_parses_as_a_batch_of_one() {
    let cli = parse(&["MantoConvertPdf-CLI", "in.docx"]).expect("parse succeeds");
    let Command::Batch(args) = cli.command else {
        panic!("one positional is the batch form");
    };
    assert!(matches!(args.input, InputArg::File(ref path) if path == Path::new("in.docx")));
    assert!(matches!(args.output, OutputArg::Default));
    assert!(matches!(args.existing, Existing::Error));
    assert!(!args.dry_run);
    assert!(args.report.is_none());
}

#[test]
fn a_directory_parses_with_the_defaults() {
    let cli = parse(&["MantoConvertPdf-CLI", "docs"]).expect("parse succeeds");
    let Command::Batch(args) = cli.command else {
        panic!("one positional is the batch form");
    };
    match args.input {
        InputArg::Directory {
            root,
            pattern,
            recursive,
        } => {
            assert_eq!(root, PathBuf::from("docs"));
            assert!(pattern.is_none());
            assert!(!recursive);
        }
        _ => panic!("a directory positional must be a Directory input"),
    }
}

#[test]
fn a_directory_takes_pattern_and_recursive() {
    let cli = parse(&[
        "MantoConvertPdf-CLI",
        "docs",
        "--pattern",
        "rep-*.docx",
        "--recursive",
    ])
    .expect("parse succeeds");
    let Command::Batch(args) = cli.command else {
        panic!("one positional is the batch form");
    };
    match args.input {
        InputArg::Directory {
            root,
            pattern,
            recursive,
        } => {
            assert_eq!(root, PathBuf::from("docs"));
            assert_eq!(pattern.as_deref(), Some("rep-*.docx"));
            assert!(recursive);
        }
        _ => panic!("a directory positional must be a Directory input"),
    }
}

#[test]
fn the_pattern_flag_requires_a_directory_input() {
    // A file input has one name: filtering it makes no sense.
    assert!(parse(&["MantoConvertPdf-CLI", "in.docx", "--pattern", "*.docx"]).is_err());
    // A glob positional brings its own pattern.
    assert!(
        parse(&[
            "MantoConvertPdf-CLI",
            "docs/rep-*.docx",
            "--pattern",
            "x.docx"
        ])
        .is_err()
    );
}

#[test]
fn a_glob_positional_splits_into_root_and_pattern() {
    let cli = parse(&["MantoConvertPdf-CLI", "docs/rep-*.docx"]).expect("parse succeeds");
    let Command::Batch(args) = cli.command else {
        panic!("one positional is the batch form");
    };
    match args.input {
        InputArg::Glob { root, pattern } => {
            assert_eq!(root, PathBuf::from("docs"));
            assert_eq!(pattern, "rep-*.docx");
        }
        _ => panic!("a glob positional must be a Glob input"),
    }
}

#[test]
fn a_bare_glob_uses_the_current_directory_as_root() {
    let cli = parse(&["MantoConvertPdf-CLI", "rep-?.docx"]).expect("parse succeeds");
    let Command::Batch(args) = cli.command else {
        panic!("one positional is the batch form");
    };
    match args.input {
        InputArg::Glob { root, pattern } => {
            assert_eq!(root, PathBuf::from("."));
            assert_eq!(pattern, "rep-?.docx");
        }
        _ => panic!("a glob positional must be a Glob input"),
    }
}

#[test]
fn a_glob_input_is_never_recursive() {
    // The I-09 pattern has no `**`: a recursive glob would silently
    // lie about what it matches.
    assert!(parse(&["MantoConvertPdf-CLI", "docs/rep-*.docx", "--recursive"]).is_err());
}

// -------------------------------------------- parsing: flags, mutual

#[test]
fn out_dir_and_merge_are_exclusive() {
    assert!(
        parse(&[
            "MantoConvertPdf-CLI",
            "docs",
            "--out-dir",
            "pdf",
            "--merge",
            "out.pdf"
        ])
        .is_err()
    );
}

#[test]
fn overwrite_and_skip_are_exclusive() {
    assert!(parse(&["MantoConvertPdf-CLI", "docs", "--overwrite", "--skip"]).is_err());
}

#[test]
fn the_existing_flags_parse() {
    let cli = parse(&["MantoConvertPdf-CLI", "docs", "--overwrite"]).expect("parse succeeds");
    let Command::Batch(args) = cli.command else {
        panic!("one positional is the batch form");
    };
    assert!(matches!(args.existing, Existing::Overwrite));

    let cli = parse(&["MantoConvertPdf-CLI", "docs", "--skip"]).expect("parse succeeds");
    let Command::Batch(args) = cli.command else {
        panic!("one positional is the batch form");
    };
    assert!(matches!(args.existing, Existing::Skip));
}

#[test]
fn out_dir_merge_report_and_dry_run_parse() {
    let cli = parse(&[
        "MantoConvertPdf-CLI",
        "docs",
        "--out-dir",
        "pdf",
        "--report",
        "r.json",
        "--dry-run",
    ])
    .expect("parse succeeds");
    let Command::Batch(args) = cli.command else {
        panic!("one positional is the batch form");
    };
    assert!(matches!(args.output, OutputArg::OutDir(ref dir) if dir == Path::new("pdf")));
    assert_eq!(args.report, Some(PathBuf::from("r.json")));
    assert!(args.dry_run);

    let cli =
        parse(&["MantoConvertPdf-CLI", "docs", "--merge", "out.pdf"]).expect("parse succeeds");
    let Command::Batch(args) = cli.command else {
        panic!("one positional is the batch form");
    };
    assert!(matches!(args.output, OutputArg::Merge(ref file) if file == Path::new("out.pdf")));
}

// --------------------------------------------- execution: single form

#[test]
fn the_single_command_converts_and_writes_the_pdf() {
    let dir = TempDir::new("t14-single-ok");
    write_probe_and_docx(&dir);
    let engine = hermetic_engine(&dir);
    let input = dir.path().join("doc.docx");
    let output = dir.path().join("doc.pdf");
    let cli = parse_os(&[
        "MantoConvertPdf-CLI".into(),
        input.into(),
        output.clone().into(),
    ])
    .expect("parse succeeds");
    run_ok(&engine, &cli);
    assert_pdf(&output);
}

#[test]
fn a_failed_single_conversion_exits_1() {
    let dir = TempDir::new("t14-single-bad");
    write_probe_and_docx(&dir);
    let engine = hermetic_engine(&dir);
    dir.write("bad.docx", b"not a zip package");
    let input = dir.path().join("bad.docx");
    let output = dir.path().join("bad.pdf");
    let cli = parse_os(&[
        "MantoConvertPdf-CLI".into(),
        input.into(),
        output.clone().into(),
    ])
    .expect("parse succeeds");
    let code = run_code(&engine, &cli);
    assert!(code == ExitCode::from(1), "expected exit 1, got {code:?}");
    assert!(!output.exists(), "a failed conversion writes nothing");
}

// ---------------------------------------------- execution: batch form

#[test]
fn a_batch_of_one_file_writes_the_pdf_next_to_the_source() {
    // Default out dir (I-12): the folder of the file for a
    // single-file batch.
    let dir = TempDir::new("t14-one-file");
    write_probe_and_docx(&dir);
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(&dir.path().join("doc.docx"), &[]);
    run_ok(&engine, &cli);
    assert_pdf(&dir.path().join("doc.pdf"));
}

#[test]
fn a_default_collision_fails_the_row_and_exits_1() {
    // Q7: an existing PDF without --overwrite/--skip is an error for
    // that file; the batch continues and the exit code is 1.
    let dir = TempDir::new("t14-collision");
    support::write_probe_font(&dir);
    write_docx(&dir, "a.docx", &["alpha"]);
    write_docx(&dir, "b.docx", &["beta"]);
    dir.write("a.pdf", b"the old content");
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(dir.path(), &[]);
    let code = run_code(&engine, &cli);
    assert!(code == ExitCode::from(1), "expected exit 1, got {code:?}");
    assert_eq!(
        std::fs::read(dir.path().join("a.pdf")).expect("read a.pdf"),
        b"the old content",
        "the colliding output must be left untouched"
    );
    assert_pdf(&dir.path().join("b.pdf"));
}

#[test]
fn skip_leaves_the_existing_file_untouched_and_exits_0() {
    let dir = TempDir::new("t14-skip");
    support::write_probe_font(&dir);
    write_docx(&dir, "a.docx", &["alpha"]);
    dir.write("a.pdf", b"the old content");
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(dir.path(), &["--skip"]);
    run_ok(&engine, &cli);
    assert_eq!(
        std::fs::read(dir.path().join("a.pdf")).expect("read a.pdf"),
        b"the old content"
    );
}

#[test]
fn overwrite_replaces_the_existing_file() {
    let dir = TempDir::new("t14-overwrite");
    support::write_probe_font(&dir);
    write_docx(&dir, "a.docx", &["alpha"]);
    dir.write("a.pdf", b"the old content");
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(dir.path(), &["--overwrite"]);
    run_ok(&engine, &cli);
    assert_pdf(&dir.path().join("a.pdf"));
}

#[test]
fn dry_run_writes_nothing_and_exits_0() {
    let dir = TempDir::new("t14-dry");
    support::write_probe_font(&dir);
    write_docx(&dir, "a.docx", &["alpha"]);
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(dir.path(), &["--dry-run"]);
    run_ok(&engine, &cli);
    assert!(
        !dir.path().join("a.pdf").exists(),
        "the dry-run must not write any PDF"
    );
}

#[test]
fn a_glob_without_matches_is_an_empty_plan_and_exits_0() {
    // I-09: zero results is an empty plan, Ok - not an error.
    let dir = TempDir::new("t14-empty");
    support::write_probe_font(&dir);
    write_docx(&dir, "a.docx", &["alpha"]);
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(&dir.path().join("zzz-*.docx"), &[]);
    run_ok(&engine, &cli);
    assert!(!dir.path().join("a.pdf").exists());
}

#[test]
fn a_missing_root_exits_2() {
    let dir = TempDir::new("t14-noroot");
    write_probe_and_docx(&dir);
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(&dir.path().join("no-such-dir"), &[]);
    let code = run_code(&engine, &cli);
    assert!(code == ExitCode::from(2), "expected exit 2, got {code:?}");
}

#[test]
fn a_corrupt_docx_fails_its_row_and_the_batch_continues() {
    let dir = TempDir::new("t14-corrupt");
    support::write_probe_font(&dir);
    write_docx(&dir, "good.docx", &["good text"]);
    dir.write("bad.docx", b"not a zip package");
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(dir.path(), &[]);
    let code = run_code(&engine, &cli);
    assert!(code == ExitCode::from(1), "expected exit 1, got {code:?}");
    assert_pdf(&dir.path().join("good.pdf"));
}

#[test]
fn merge_writes_one_pdf_with_the_summed_pages() {
    let dir = TempDir::new("t14-merge");
    support::write_probe_font(&dir);
    write_docx(&dir, "a.docx", &["alpha"]);
    write_docx(&dir, "b.docx", &["beta"]);
    let report = dir.path().join("report.json");
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(
        dir.path(),
        &["--merge", "merged.pdf", "--report", "report.json"],
    );
    run_ok(&engine, &cli);
    let merged = dir.path().join("merged.pdf");
    assert_pdf(&merged);

    let value = read_report(&report);
    let rows = value["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 2);
    let pages: u64 = rows
        .iter()
        .map(|row| row["pages"].as_u64().expect("pages per row"))
        .sum();
    let merged_pages = value["merged"]["pages"].as_u64().expect("merged pages");
    assert_eq!(merged_pages, pages, "merged pages must be the sum");
    assert_eq!(
        value["merged"]["file"].as_str().expect("merged file"),
        "merged.pdf",
        "the merged file is reported relative to the root"
    );
}

// ------------------------------------------------------ report: schema

#[test]
fn report_rows_follow_the_plan_order_with_relative_paths() {
    // Written in non-alphabetical order on purpose: the plan order
    // is the lexicographic one (I-09), the report follows the plan.
    let dir = TempDir::new("t14-order");
    support::write_probe_font(&dir);
    write_docx(&dir, "b.docx", &["beta"]);
    write_docx(&dir, "a.docx", &["alpha"]);
    let report = dir.path().join("report.json");
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(dir.path(), &["--report", "report.json"]);
    run_ok(&engine, &cli);

    let value = read_report(&report);
    assert_eq!(value["total"], serde_json::json!(2));
    assert_eq!(value["converted"], serde_json::json!(2));
    assert_eq!(value["failed"], serde_json::json!(0));
    assert_eq!(value["skipped"], serde_json::json!(0));
    assert!(
        value.get("merged").is_none(),
        "no merged key outside a merge"
    );
    let rows = value["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["file"], serde_json::json!("a.docx"));
    assert_eq!(rows[1]["file"], serde_json::json!("b.docx"));
    assert_eq!(rows[0]["status"], serde_json::json!("converted"));
    assert!(rows[0]["ms"].is_u64(), "ms is an integer");
    assert_eq!(rows[0]["pages"], serde_json::json!(1));
}

#[test]
fn report_rows_mark_fallbacks_with_reasons() {
    let dir = TempDir::new("t14-reasons");
    support::write_probe_font(&dir);
    write_docx(&dir, "plain.docx", &["plain text"]);
    write_docx_with_body(&dir, "tbl.docx", TABLE_BODY);
    let report = dir.path().join("report.json");
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(dir.path(), &["--report", "report.json"]);
    run_ok(&engine, &cli);

    let value = read_report(&report);
    let rows = value["rows"].as_array().expect("rows");
    let plain = &rows[0];
    let table = &rows[1];
    assert_eq!(plain["file"], serde_json::json!("plain.docx"));
    assert_eq!(plain["decision"], serde_json::json!("convert"));
    assert!(
        plain.get("reasons").is_none(),
        "no reasons outside a fallback"
    );
    assert_eq!(table["file"], serde_json::json!("tbl.docx"));
    assert_eq!(table["decision"], serde_json::json!("fallback"));
    let reasons = table["reasons"].as_array().expect("fallback reasons");
    assert!(!reasons.is_empty());
    assert_eq!(reasons[0]["feature"], serde_json::json!("Table"));
    assert!(reasons[0]["location"].is_string());
}

#[test]
fn the_report_is_stable_across_runs_modulo_timings() {
    // I-12 determinism (errata: modulo `ms`): same batch, same
    // report - the only moving part is `ms`. No timestamps
    // anywhere. `--overwrite` because the second run would collide
    // with the first output under the Q7 default (fixture fix,
    // documented: the test pins the report, not the collision).
    let dir = TempDir::new("t14-stable");
    support::write_probe_font(&dir);
    write_docx(&dir, "a.docx", &["alpha"]);
    let report = dir.path().join("report.json");
    let engine = hermetic_engine(&dir);
    let cli = batch_cli(dir.path(), &["--report", "report.json", "--overwrite"]);

    run_ok(&engine, &cli);
    let first = std::fs::read_to_string(&report).expect("read the first report");
    run_ok(&engine, &cli);
    let second = std::fs::read_to_string(&report).expect("read the second report");

    let strip_ms = |text: &str| {
        let mut value: serde_json::Value =
            serde_json::from_str(text).expect("the report is valid JSON");
        let rows = value
            .get_mut("rows")
            .and_then(serde_json::Value::as_array_mut)
            .expect("rows");
        for row in rows {
            row.as_object_mut().expect("row").remove("ms");
        }
        value
    };
    assert_eq!(strip_ms(&first), strip_ms(&second));
}

// ------------------------------------------------------------- helpers

fn write_probe_and_docx(dir: &TempDir) {
    support::write_probe_font(dir);
    write_docx(dir, "doc.docx", &["body text"]);
}

fn read_report(path: &Path) -> serde_json::Value {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|err| panic!("read {}: {err}", path.display()));
    serde_json::from_str(&text).expect("the report is valid JSON")
}

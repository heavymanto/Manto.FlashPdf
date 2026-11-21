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

//! L3 corpus check of the font store (task T09, the guarantee): every
//! family the style cascade requests for the corpus documents resolves
//! to a real file on the bench machine — zero LastResort, zero
//! substitutions (R-10 par. 7.2: every requested family is installed)
//! — and `require` passes (plan, T09; interface I-04 verify plan).
//!
//! The report of the walk is saved as a bench artifact,
//! `testbench/reports/font-l3.txt` (R-10 D8) — since T09b straight
//! from `FontReport` (resolution rows with counts), not from a
//! hand-made walk of the requests.
//!
//! Slow lane: `--features bench`, local bench only, like the T07/T08
//! corpus checks.

#![cfg(feature = "bench")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use docx_model::parse;
use docx_model::{Block, Document, Paragraph, Run, RunContent};
use docx_styles::Styles;
use fonts::{FontNote, FontOrigin, FontReport, FontStore, FontStoreConfig, FontStyle};
use ooxml_pkg::Package;

const TIERS: &[&str] = &["features", "synthetic", "laundered", "stress", "real"];

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench/corpus")
        .canonicalize()
        .expect("testbench corpus not found")
}

fn bench_reports() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench/reports")
        .canonicalize()
        .expect("testbench reports not found")
}

#[test]
fn whole_corpus_resolves_without_last_resort() {
    // The real bench store: system fonts only. R-10 par. 7.4: the
    // golden master uses the system fonts and so does the bench; the
    // bundle never fires here.
    let store = FontStore::open(&FontStoreConfig {
        extra_dirs: Vec::new(),
        bundle_dir: None,
        include_system: true,
    })
    .expect("the bench machine must index its system fonts");

    // family -> distinct styles requested by the corpus runs.
    let mut requests: BTreeMap<String, Vec<FontStyle>> = BTreeMap::new();
    let mut documents = 0usize;
    for tier in TIERS {
        let directory = corpus_root().join(tier);
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries {
            let path = entry.expect("read corpus entry").path();
            if path
                .extension()
                .is_none_or(|ext| !ext.eq_ignore_ascii_case("docx"))
            {
                continue;
            }
            let package = Package::open(&path)
                .unwrap_or_else(|err| panic!("{}: open failed: {err}", path.display()));
            let document = parse(&package)
                .unwrap_or_else(|err| panic!("{}: parse failed: {err}", path.display()));
            let styles = Styles::from_package(&package)
                .unwrap_or_else(|err| panic!("{}: styles failed: {err}", path.display()));
            collect_requests(&document, &styles, &mut requests);
            documents += 1;
        }
    }
    // T04 certified 78 documents (15 + 50 + 10 + 3); fewer means the
    // corpus moved: re-base together with the bench, never silently.
    assert!(
        documents >= 78,
        "expected at least 78 corpus documents, walked {documents}"
    );

    // Every (family, style) request selects a real face: no
    // LastResort, an existing file, coherent metrics (I-04).
    let mut selections = 0usize;
    for (family, styles) in &requests {
        for style in styles {
            let selected = store.select(family, *style);
            assert!(
                !matches!(selected.origin, FontOrigin::LastResort),
                "{family:?} fell back to LastResort on the bench"
            );
            assert!(
                selected.path.is_file(),
                "{family:?}: resolved file missing: {}",
                selected.path.display()
            );
            assert!(selected.metrics.units_per_em > 0, "{family:?}");
            assert!(selected.metrics.hhea.ascender > 0, "{family:?}");
            assert!(selected.metrics.hhea.descender < 0, "{family:?}");
            selections += 1;
        }
    }

    // The strict channel: every requested family resolves.
    let families: Vec<&String> = requests.keys().collect();
    store
        .require(families)
        .expect("every corpus family must be installed on the bench");

    // On the bench nothing substitutes and nothing goes missing
    // (R-10 par. 7.2): a note of either kind means the machine or the
    // corpus changed, and that is a re-baseline event, not a silent
    // pass.
    let report = store.report();
    assert!(
        !report
            .notes
            .iter()
            .any(|note| matches!(note, FontNote::Substituted { .. })),
        "a substitution fired on the bench: {report:?}"
    );
    assert!(
        !report
            .notes
            .iter()
            .any(|note| matches!(note, FontNote::MissingFont { .. })),
        "a family went missing on the bench: {report:?}"
    );

    // T09b: the report counts the selections actually performed — one
    // row per (family, style) request with its count — and no row may
    // carry a LastResort outcome: the guarantee above, read back
    // through the transparency channel instead of the test's own
    // bookkeeping.
    let counted: usize = report.resolutions.iter().map(|row| row.count).sum();
    assert_eq!(
        counted, selections,
        "the report counts must cover every selection performed"
    );
    assert!(
        report
            .resolutions
            .iter()
            .all(|row| !matches!(row.origin, FontOrigin::LastResort)),
        "a resolution row fell back to LastResort: {report:?}"
    );

    write_artifact(&report, documents, selections);
    eprintln!(
        "corpus fonts: {documents} documents, {} families, {selections} selections, zero LastResort",
        requests.len()
    );
}

/// Walks every run of the document (the hyperlink-nested ones too)
/// and records the (family, style) requests of the style cascade.
/// Runs without a family are skipped: the default of an empty ascii
/// slot belongs to R-11/T11, not to R-10.
fn collect_requests(
    document: &Document,
    styles: &Styles,
    requests: &mut BTreeMap<String, Vec<FontStyle>>,
) {
    for block in document.sections.iter().flat_map(|section| &section.body) {
        let Block::Paragraph(paragraph) = block else {
            continue;
        };
        for run in &paragraph.runs {
            collect_run(styles, paragraph, run, requests);
        }
    }
}

fn collect_run(
    styles: &Styles,
    paragraph: &Paragraph,
    run: &Run,
    requests: &mut BTreeMap<String, Vec<FontStyle>>,
) {
    let resolved = styles.resolve_run(paragraph, run);
    if let Some(family) = &resolved.font_family {
        let style = FontStyle {
            bold: resolved.bold.unwrap_or(false),
            italic: resolved.italic.unwrap_or(false),
        };
        let styles = requests.entry(family.clone()).or_default();
        if !styles.contains(&style) {
            styles.push(style);
        }
    }
    for content in &run.content {
        if let RunContent::Hyperlink(hyperlink) = content {
            for nested in &hyperlink.runs {
                collect_run(styles, paragraph, nested, requests);
            }
        }
    }
}

/// Saves the guarantee artifact (R-10 D8): what every requested
/// (family, style) resolved to, straight from the report — the
/// transparency channel — since T09b, not from a hand-made walk of
/// the requests.
fn write_artifact(report: &FontReport, documents: usize, selections: usize) {
    let mut out = String::new();
    out.push_str("# T09 L3 - corpus font report (guarantee: zero LastResort)\n");
    out.push_str("# generated by: cargo test -p fonts --features bench --test corpus_fonts\n");
    out.push_str("# store: system fonts only (no bundle, no extra dirs)\n");
    out.push_str("# format: T09b - FontReport resolution rows, one per (family, style)\n");
    out.push_str(&format!("documents walked: {documents}\n"));
    out.push_str(&format!("resolution rows: {}\n", report.resolutions.len()));
    out.push_str(&format!("selections counted: {selections}\n"));
    out.push_str("require: OK (every requested family resolves)\n\n");
    for row in &report.resolutions {
        let approximated = if row.approximated {
            " (approximated)"
        } else {
            ""
        };
        out.push_str(&format!(
            "{} [{}] -> {} / {}{}, {}, count {}\n",
            row.requested,
            style_label(row.requested_style),
            row.family,
            row.subfamily,
            approximated,
            origin_label(&row.origin),
            row.count
        ));
    }
    if report.notes.is_empty() {
        out.push_str("\nnotes: none\n");
    } else {
        out.push_str(&format!("\nnotes: {}\n", report.notes.len()));
        for note in &report.notes {
            out.push_str(&format!("  {note:?}\n"));
        }
    }
    let path = bench_reports().join("font-l3.txt");
    fs::write(&path, out).unwrap_or_else(|err| panic!("artifact write failed: {err}"));
}

fn style_label(style: FontStyle) -> &'static str {
    match (style.bold, style.italic) {
        (false, false) => "regular",
        (true, false) => "bold",
        (false, true) => "italic",
        (true, true) => "bold italic",
    }
}

fn origin_label(origin: &FontOrigin) -> String {
    match origin {
        FontOrigin::Configured(index) => format!("configured[{index}]"),
        FontOrigin::System => "system".to_string(),
        FontOrigin::Bundle => "bundle".to_string(),
        FontOrigin::LastResort => "LAST RESORT".to_string(),
        // FontOrigin is non_exhaustive: unknown future origins.
        _ => "other".to_string(),
    }
}

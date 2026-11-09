// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L3 corpus check of the font store (task T09, the guarantee): every
//! family the style cascade requests for the corpus documents resolves
//! to a real file on the bench machine — zero LastResort, zero
//! substitutions (R-10 par. 7.2: every requested family is installed)
//! — and `require` passes (plan, T09; interface I-04 verify plan).
//!
//! The report of the walk is saved as a bench artifact,
//! `testbench/reports/font-l3.txt` (R-10 D8).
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
use fonts::{FontNote, FontOrigin, FontStore, FontStoreConfig, FontStyle};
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

    write_artifact(&store, &requests, documents, selections);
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
/// family resolved to, with origin and faces.
fn write_artifact(
    store: &FontStore,
    requests: &BTreeMap<String, Vec<FontStyle>>,
    documents: usize,
    selections: usize,
) {
    let mut report = String::new();
    report.push_str("# T09 L3 - corpus font report (guarantee: zero LastResort)\n");
    report.push_str("# generated by: cargo test -p fonts --features bench --test corpus_fonts\n");
    report.push_str("# store: system fonts only (no bundle, no extra dirs)\n");
    report.push_str(&format!("documents walked: {documents}\n"));
    report.push_str(&format!("families requested: {}\n", requests.len()));
    report.push_str(&format!("(family, style) selections: {selections}\n"));
    report.push_str("require: OK (every requested family resolves)\n\n");
    for (family, styles) in requests {
        let resolved = store.resolve(family);
        let origin = match resolved.origin {
            FontOrigin::Configured(index) => format!("configured[{index}]"),
            FontOrigin::System => "system".to_string(),
            FontOrigin::Bundle => "bundle".to_string(),
            FontOrigin::LastResort => "LAST RESORT".to_string(),
            // FontOrigin is non_exhaustive: unknown future origins.
            _ => "other".to_string(),
        };
        let faces: Vec<&str> = resolved
            .faces
            .iter()
            .map(|face| face.subfamily.as_str())
            .collect();
        let requested: Vec<String> = styles
            .iter()
            .map(|style| {
                let bold = if style.bold { "bold" } else { "" };
                let italic = if style.italic { "italic" } else { "" };
                [bold, italic].join(" ").trim().to_string()
            })
            .map(|style| {
                if style.is_empty() {
                    "regular".into()
                } else {
                    style
                }
            })
            .collect();
        report.push_str(&format!(
            "{family} -> {origin}, faces [{}], requested [{}]\n",
            faces.join(", "),
            requested.join(", ")
        ));
    }
    let notes = store.report();
    if notes.notes.is_empty() {
        report.push_str("\nnotes: none\n");
    } else {
        report.push_str(&format!("\nnotes: {}\n", notes.notes.len()));
        for note in &notes.notes {
            report.push_str(&format!("  {note:?}\n"));
        }
    }
    let path = bench_reports().join("font-l3.txt");
    fs::write(&path, report).unwrap_or_else(|err| panic!("artifact write failed: {err}"));
}

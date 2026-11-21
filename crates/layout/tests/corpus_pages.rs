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

//! L3 corpus gate of the paginator (task T11, interface I-06
//! "Verifica", rules R-12 and R-14): the page count of every
//! document of the T11 gate - the R-13 par. 7.6 text-only slice (26
//! documents, the T07 SLICE list) plus the three stress documents
//! (plan, T11 gate extension) - compared against the golden
//! reference counts frozen once in `testbench/reports/pages-golden.txt`
//! by `testbench/tools/golden_pages_l3.py` (pdftotext form feeds
//! over the immutable refs). The gate reads the frozen artifact,
//! never a live pdftotext run (Sacra 5).
//!
//! Expected classes (R-14): the frozen MantoConvertPdf page count of every
//! document (`fixtures/t11/pages_expected.rs`), with the reason
//! when it diverges from the reference count. The gate asserts the
//! exact equality of the measured and the frozen counts and of
//! their document sets, both directions: a document that starts or
//! stops diverging fails (no silent regression, no silent
//! improvement, Sacra 5).
//!
//! The run writes the report artifact
//! `testbench/reports/pages-l3.txt` before asserting (R-14: every
//! quality claim is a report line).
//!
//! Slow lane (plan par. 5): `--features bench`, local bench only;
//! the corpus lives outside the repo (AGENTS.md). CI runs without
//! the feature.

#![cfg(feature = "bench")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;

use docx_model::parse;
use docx_styles::Styles;
use fonts::{FontFace, FontStore, FontStoreConfig};
use layout::paginate;
use ooxml_pkg::Package;
use shaping::Shaper;

#[path = "../../docx-model/tests/fixtures/t07/slice.rs"]
#[allow(dead_code)]
mod slice;

#[path = "fixtures/t11/pages_expected.rs"]
mod pages_expected;

#[path = "support/corpus.rs"]
mod corpus;

use corpus::{compose_document, corpus_root, store_face};
use pages_expected::{EXPECTED, ExpectedDoc};
use slice::{SLICE, SliceEntry};

/// The stress tier of the extended T11 gate (plan T11): three
/// documents of at least 100 pages each.
const STRESS: &[(&str, &str)] = &[
    ("stress", "com-long"),
    ("stress", "sci-long"),
    ("stress", "tec-long"),
];

/// One document of the frozen golden artifact.
struct GoldenDoc {
    tier: String,
    id: String,
    pages: usize,
}

/// The reports directory of the testbench: `<testbench>/reports`.
fn report_dir() -> PathBuf {
    corpus_root()
        .parent()
        .expect("the corpus directory has a parent")
        .join("reports")
}

/// Parse the frozen artifact: `D` records only - `D <tab> tier
/// <tab> id <tab> pages`. Any shape violation is a defect of the
/// frozen file and fails loudly.
fn parse_artifact(text: &str) -> Vec<GoldenDoc> {
    let mut docs = Vec::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (kind, rest) = line.split_once('\t').expect("tab-separated record");
        assert_eq!(kind, "D", "the pages artifact carries D records only");
        let (tier, rest) = rest.split_once('\t').expect("D record: tier, id, pages");
        let (id, pages) = rest.split_once('\t').expect("D record: id, pages");
        docs.push(GoldenDoc {
            tier: tier.to_string(),
            id: id.to_string(),
            pages: pages.parse().expect("D record: page count"),
        });
    }
    docs
}

/// The T07 slice entry of a document, when it is one of the 26.
fn slice_entry(tier: &str, id: &str) -> Option<&'static SliceEntry> {
    SLICE
        .iter()
        .find(|entry| entry.tier == tier && entry.id == id)
}

/// Report lines stay readable: long texts cut at 80 characters
/// (the full text lives in the line gates' artifacts).
fn bounded(text: &str) -> String {
    if text.chars().count() <= 80 {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(80).collect();
    cut.push_str("...");
    cut
}

#[test]
fn corpus_page_counts_match_the_frozen_expectations() {
    let root = corpus_root();
    let artifact_path = report_dir().join("pages-golden.txt");
    let artifact = fs::read_to_string(&artifact_path).unwrap_or_else(|err| {
        panic!(
            "golden artifact unreadable at {} ({err}); generate it with \
             testbench/tools/golden_pages_l3.py",
            artifact_path.display()
        )
    });
    let golden = parse_artifact(&artifact);
    let golden_counts: BTreeMap<(String, String), usize> = golden
        .iter()
        .map(|doc| ((doc.tier.clone(), doc.id.clone()), doc.pages))
        .collect();

    // Stale-artifact guard (R-14): the frozen measurement must
    // cover exactly the document set of the T11 gate - the T07
    // slice plus the three stress documents.
    let mut gate_docs: BTreeSet<(String, String)> = BTreeSet::new();
    for entry in SLICE {
        gate_docs.insert((entry.tier.to_string(), entry.id.to_string()));
    }
    for (tier, id) in STRESS {
        gate_docs.insert(((*tier).to_string(), (*id).to_string()));
    }
    let artifact_docs: BTreeSet<(String, String)> = golden_counts.keys().cloned().collect();
    assert_eq!(
        artifact_docs, gate_docs,
        "the golden artifact and the T11 gate document set disagree: regenerate the \
         artifact (deliberate act, Sacra 5)"
    );

    let store = FontStore::open(&FontStoreConfig {
        include_system: true,
        ..FontStoreConfig::default()
    })
    .expect("font store must open (the bench has every family installed, T09 L3)");
    let shaper = Shaper::new();

    // Memoized face resolution: the corpus repeats a handful of
    // (family, style) selections over thousands of paragraphs, and
    // loading re-parses the face every time.
    let mut faces: BTreeMap<(String, bool, bool), FontFace> = BTreeMap::new();
    let mut face_for = |family: &str, bold: bool, italic: bool| -> FontFace {
        let key = (family.to_string(), bold, italic);
        if let Some(face) = faces.get(&key) {
            return face.clone();
        }
        let face = store_face(&store, family, bold, italic);
        faces.insert(key, face.clone());
        face
    };

    // The measured counts and the report, in artifact order.
    let mut measured: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut blocks: Vec<String> = Vec::new();
    let mut paragraphs_total = 0usize;
    let mut lines_total = 0usize;
    let mut match_total = 0usize;
    let mut divergent_total = 0usize;

    for doc in &golden {
        let label = format!("{}/{}", doc.tier, doc.id);
        let path = root.join(&doc.tier).join(format!("{}.docx", doc.id));
        let package =
            Package::open(&path).unwrap_or_else(|err| panic!("{label}: open failed: {err}"));
        let document = parse(&package).unwrap_or_else(|err| panic!("{label}: parse failed: {err}"));
        let styles = Styles::from_package(&package)
            .unwrap_or_else(|err| panic!("{label}: styles failed: {err}"));
        let composed = compose_document(&label, &document, &styles, &shaper, &mut face_for);
        let composed_doc = &composed.document;

        // Fetta alignment (T07 ground truth): the composed paragraph
        // count must equal the slice's body count.
        if let Some(entry) = slice_entry(&doc.tier, &doc.id) {
            assert_eq!(
                composed_doc.paragraphs.len(),
                entry.body_paragraphs,
                "{label}: composed and slice paragraph counts disagree (index misalignment)"
            );
        }

        let pages =
            paginate(composed_doc).unwrap_or_else(|err| panic!("{label}: paginate failed: {err}"));
        let lines: usize = composed_doc
            .paragraphs
            .iter()
            .map(|paragraph| paragraph.lines.len())
            .sum();
        paragraphs_total += composed_doc.paragraphs.len();
        lines_total += lines;
        measured.insert((doc.tier.clone(), doc.id.clone()), pages.len());

        let reference = golden_counts[&(doc.tier.clone(), doc.id.clone())];
        let status = if pages.len() == reference {
            match_total += 1;
            "match"
        } else {
            divergent_total += 1;
            "divergent"
        };
        let delta = pages.len() as isize - reference as isize;
        let sign = if delta >= 0 { "+" } else { "-" };
        blocks.push(format!(
            "D {label} paragraphs={} lines={} mantoconvert_pages={} ref_pages={} ({}{}) {status}",
            composed_doc.paragraphs.len(),
            lines,
            pages.len(),
            reference,
            sign,
            delta.abs()
        ));
        // Adjudication detail for the divergent documents (R-14):
        // one record per MantoConvertPdf page - its line count and the
        // channel-cleaned text of its first line - so the probes
        // can align the two page sequences and localize where the
        // boundaries drift.
        if pages.len() != reference {
            for (number, page) in pages.iter().enumerate() {
                let head = &page.lines[0];
                let text = &composed.line_texts[head.paragraph][head.line];
                blocks.push(format!(
                    "  P {number} {} {}",
                    page.lines.len(),
                    bounded(text)
                ));
            }
        }
    }

    // The report artifact: written before asserting, so the failure
    // message can point at the full detail (R-14).
    let report_path = report_dir().join("pages-l3.txt");
    fs::create_dir_all(report_dir()).expect("reports directory");
    let mut report = vec![
        "# MantoConvertPdf testbench - T11 L3 page counts report (I-06, R-12, R-14)".to_string(),
        "# GENERATED by crates/layout/tests/corpus_pages.rs - DO NOT EDIT BY HAND.".to_string(),
        "# Comparison: MantoConvertPdf paginate() page count against the frozen golden".to_string(),
        "# testbench/reports/pages-golden.txt (pdftotext form feeds on the".to_string(),
        "# immutable refs; testbench/tools/golden_pages_l3.py).".to_string(),
        format!(
            "# documents: {}   paragraphs: {}   lines: {}",
            golden.len(),
            paragraphs_total,
            lines_total
        ),
        format!("# match: {match_total}   divergent: {divergent_total}"),
    ];
    report.extend(blocks);
    fs::write(&report_path, report.join("\n") + "\n")
        .unwrap_or_else(|err| panic!("report write failed: {err}"));

    // R-14 expected classes: exact document-set equality, both
    // directions, then the frozen counts.
    let expected: BTreeMap<(String, String), &ExpectedDoc> = EXPECTED
        .iter()
        .map(|entry| ((entry.tier.to_string(), entry.id.to_string()), entry))
        .collect();
    let measured_keys: BTreeSet<(String, String)> = measured.keys().cloned().collect();
    let expected_keys: BTreeSet<(String, String)> = expected.keys().cloned().collect();
    assert_eq!(
        measured_keys,
        expected_keys,
        "the measured and frozen document sets differ; full detail: {}",
        report_path.display()
    );

    for (key, pages) in &measured {
        let entry = expected[key];
        assert_eq!(
            *pages,
            entry.pages,
            "{}/{}: page count differs from the frozen expectation; full detail: {}",
            key.0,
            key.1,
            report_path.display()
        );
        let divergent = *pages != golden_counts[key];
        assert_eq!(
            divergent,
            entry.reason.is_some(),
            "{}/{}: the frozen reason disagrees with the divergence status; full detail: {}",
            key.0,
            key.1,
            report_path.display()
        );
    }
}

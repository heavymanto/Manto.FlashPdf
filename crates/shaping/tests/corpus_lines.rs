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

//! L3 corpus gate of the line breaker (task T10, interface I-05
//! "Verifica", rules R-03 and R-14): the `Line::text` sequence of
//! every top-level body paragraph of the certified corpus, compared
//! against the golden reference breaks frozen once in
//! `testbench/reports/lines-golden.txt` by
//! `testbench/tools/golden_lines_l3.py` (pdftotext -layout over the
//! immutable refs). The gate reads the frozen artifact, never a
//! live pdftotext run - the fixgen principle of the L2 gate
//! (Sacra 5).
//!
//! Expected classes (R-14): every paragraph is comparable - its
//! lines must equal the golden ones, the R-13 par. 4.1 channel
//! tolerance aside - or belongs to a frozen class:
//!
//! - not comparable through the channel (`U` records in the
//!   artifact: two-column sections merge side by side in -layout,
//!   DATE fields are re-evaluated by the reference, mixed sizes
//!   reorder by baseline);
//! - divergent with a documented reason
//!   (`fixtures/t10/l3_expected.rs`: tabs and page/column breaks
//!   mirrored as spaces; the first-line and hanging lacuna closed
//!   with T18a, the hard line break closes the line with T18b).
//!
//! The gate asserts the exact equality of the measured and the
//! frozen paragraph sets, both directions: a paragraph that starts
//! or stops diverging fails (no silent regression, no silent
//! improvement, Sacra 5).
//!
//! The run writes the report artifact
//! `testbench/reports/lines-l3.txt` before asserting (R-14: every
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
use docx_model::{BreakKind, ColumnLayout, Paragraph, Run, RunContent, Section};
use docx_styles::Styles;
use fonts::{FontFace, FontStore, FontStoreConfig};
use ooxml_pkg::Package;
use shaping::Shaper;

#[path = "fixtures/t10/l3_expected.rs"]
mod l3_expected;

#[path = "support/corpus.rs"]
mod corpus;

use corpus::{
    body_pairs, channel_clean, corpus_root, first_line_thread, shape_units_with, store_face,
    thread_width,
};
use l3_expected::EXPECTED;

/// The corpus tiers with references (T04); `real` has none.
const TIERS: &[&str] = &["features", "synthetic", "laundered", "stress"];

/// One document of the frozen golden artifact.
struct GoldenDoc {
    tier: String,
    id: String,
    /// Per paragraph index: the golden lines (empty = empty
    /// paragraph), or the reason the channel cannot compare it.
    paragraphs: Vec<Result<Vec<String>, String>>,
}

/// The reports directory of the testbench: `<testbench>/reports`.
fn report_dir() -> PathBuf {
    corpus_root()
        .parent()
        .expect("the corpus directory has a parent")
        .join("reports")
}

/// Parse the frozen artifact: `D` documents, `P` aligned paragraphs
/// with their golden `L` lines, `U` paragraphs the channel cannot
/// compare. Any shape violation is a defect of the frozen file and
/// fails loudly.
fn parse_artifact(text: &str) -> Vec<GoldenDoc> {
    let mut docs: Vec<GoldenDoc> = Vec::new();
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (kind, rest) = line.split_once('\t').expect("tab-separated record");
        match kind {
            "D" => {
                let (tier, id) = rest.split_once('\t').expect("D record: tier, id");
                docs.push(GoldenDoc {
                    tier: tier.to_string(),
                    id: id.to_string(),
                    paragraphs: Vec::new(),
                });
            }
            "P" => {
                let index: usize = rest.parse().expect("P record: paragraph index");
                let doc = docs.last_mut().expect("P record before any D record");
                assert_eq!(
                    index,
                    doc.paragraphs.len(),
                    "artifact paragraph indices must be dense from zero"
                );
                doc.paragraphs.push(Ok(Vec::new()));
            }
            "L" => {
                let doc = docs.last_mut().expect("L record before any D record");
                let lines = doc
                    .paragraphs
                    .last_mut()
                    .expect("L record before any P record")
                    .as_mut()
                    .expect("L record after a U record");
                lines.push(rest.to_string());
            }
            "U" => {
                let (index, reason) = rest.split_once('\t').expect("U record: index, reason");
                let index: usize = index.parse().expect("U record: paragraph index");
                let doc = docs.last_mut().expect("U record before any D record");
                assert_eq!(
                    index,
                    doc.paragraphs.len(),
                    "artifact paragraph indices must be dense from zero"
                );
                doc.paragraphs.push(Err(reason.to_string()));
            }
            other => panic!("unknown artifact record kind: {other:?}"),
        }
    }
    docs
}

/// The structural flags of a paragraph, for the report and the
/// classification of the divergences: what the document carries
/// that the breaking slice does not obey (yet). Sorted, unique.
fn paragraph_flags(section: &Section, styles: &Styles, paragraph: &Paragraph) -> String {
    fn walk(run: &Run, flags: &mut BTreeSet<&'static str>) {
        if run.props.vert_align.is_some() {
            flags.insert("vert-align");
        }
        for content in &run.content {
            match content {
                RunContent::Tab => {
                    flags.insert("tab");
                }
                RunContent::Break(BreakKind::Line) => {
                    flags.insert("br-line");
                }
                RunContent::Break(BreakKind::Page) => {
                    flags.insert("br-page");
                }
                RunContent::Break(BreakKind::Column) => {
                    flags.insert("br-column");
                }
                RunContent::Hyperlink(hyperlink) => {
                    for nested in &hyperlink.runs {
                        walk(nested, flags);
                    }
                }
                _ => {}
            }
        }
    }
    let mut flags: BTreeSet<&'static str> = BTreeSet::new();
    if paragraph.props.numbering.is_some() {
        flags.insert("numbering");
    }
    for run in &paragraph.runs {
        walk(run, &mut flags);
    }
    if let Some(indent) = styles.resolve_paragraph(paragraph).indent {
        if indent.first_line.is_some() {
            flags.insert("first-line");
        }
        if indent.hanging.is_some() {
            flags.insert("hanging");
        }
    }
    if matches!(section.columns, ColumnLayout::Multiple { .. }) {
        flags.insert("columns");
    }
    flags.into_iter().collect::<Vec<_>>().join(",")
}

/// Report lines stay readable: long texts cut at 120 characters
/// (the full text lives in the golden artifact).
fn bounded(text: &str) -> String {
    if text.chars().count() <= 120 {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(120).collect();
    cut.push_str("...");
    cut
}

#[test]
fn corpus_line_breaks_match_the_frozen_golden() {
    let root = corpus_root();
    let artifact_path = report_dir().join("lines-golden.txt");
    let artifact = fs::read_to_string(&artifact_path).unwrap_or_else(|err| {
        panic!(
            "golden artifact unreadable at {} ({err}); generate it with \
             testbench/tools/golden_lines_l3.py",
            artifact_path.display()
        )
    });
    let docs = parse_artifact(&artifact);

    // Stale-artifact guard (R-14): the frozen measurement must cover
    // exactly the reference tiers of the corpus as it is.
    let mut corpus_docs: BTreeSet<(String, String)> = BTreeSet::new();
    for tier in TIERS {
        let entries =
            fs::read_dir(root.join(tier)).unwrap_or_else(|err| panic!("read_dir {tier}: {err}"));
        for entry in entries {
            let path = entry.expect("read_dir entry").path();
            if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
            {
                let id = path
                    .file_stem()
                    .expect("docx file stem")
                    .to_string_lossy()
                    .into_owned();
                corpus_docs.insert(((*tier).to_string(), id));
            }
        }
    }
    let artifact_docs: BTreeSet<(String, String)> = docs
        .iter()
        .map(|doc| (doc.tier.clone(), doc.id.clone()))
        .collect();
    assert_eq!(
        artifact_docs, corpus_docs,
        "the golden artifact and the corpus disagree: regenerate the artifact \
         (deliberate act, Sacra 5)"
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

    // The measured classes and the report, in artifact order.
    let mut divergent: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut not_comparable: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut blocks: Vec<String> = Vec::new();
    let mut paragraphs_total = 0usize;
    let mut comparable_total = 0usize;
    let mut divergent_total = 0usize;
    let mut not_comparable_total = 0usize;

    for doc in &docs {
        let label = format!("{}/{}", doc.tier, doc.id);
        let path = root.join(&doc.tier).join(format!("{}.docx", doc.id));
        let package =
            Package::open(&path).unwrap_or_else(|err| panic!("{label}: open failed: {err}"));
        let document = parse(&package).unwrap_or_else(|err| panic!("{label}: parse failed: {err}"));
        let styles = Styles::from_package(&package)
            .unwrap_or_else(|err| panic!("{label}: styles failed: {err}"));
        let pairs = body_pairs(&document);
        assert_eq!(
            pairs.len(),
            doc.paragraphs.len(),
            "{label}: model and artifact paragraph counts disagree (index misalignment)"
        );

        let mut doc_divergent: BTreeMap<usize, String> = BTreeMap::new();
        let mut doc_not_comparable: BTreeSet<usize> = BTreeSet::new();
        let mut detail: Vec<String> = Vec::new();
        paragraphs_total += pairs.len();

        for (index, pair) in pairs.iter().enumerate() {
            let (section, paragraph) = *pair;
            match &doc.paragraphs[index] {
                Err(reason) => {
                    doc_not_comparable.insert(index);
                    detail.push(format!("  U {index} not comparable: {reason}"));
                }
                Ok(golden_lines) => {
                    comparable_total += 1;
                    // T18b: the paragraph breaks unit by unit - a
                    // `w:br` textWrapping closes the line and the
                    // next unit breaks against the plain thread (the
                    // first-line box belongs to the paragraph's first
                    // line only, T18a mirror).
                    let units = shape_units_with(&styles, paragraph, &mut face_for);
                    let width = thread_width(section, &styles, paragraph);
                    let first =
                        first_line_thread(section, &styles, paragraph).map(|thread| thread.2);
                    let mut mantoconvert_lines: Vec<String> = Vec::new();
                    for (number, runs) in units.iter().enumerate() {
                        if runs.is_empty() {
                            // A unit a hard line break opens places
                            // one empty closing line (the production
                            // pilcrow, Word-faithful). An empty
                            // paragraph (the single empty unit) has
                            // no line at all: the golden channel
                            // sees no glyph (the census found no
                            // such unit in the corpus).
                            if units.len() > 1 {
                                mantoconvert_lines.push(String::new());
                            }
                            continue;
                        }
                        let shaped = shaper
                            .shape(runs)
                            .unwrap_or_else(|err| panic!("{label} p{index}: shape failed: {err}"));
                        let broken = if number == 0
                            && let Some(first_width) = first
                        {
                            shaped.break_lines_with(first_width, width)
                        } else {
                            shaped.break_lines(width)
                        };
                        mantoconvert_lines
                            .extend(broken.iter().map(|line| channel_clean(&line.text)));
                    }
                    if mantoconvert_lines != *golden_lines {
                        let flags = paragraph_flags(section, &styles, paragraph);
                        doc_divergent.insert(index, flags.clone());
                        detail.push(format!(
                            "  P {index} divergent [{flags}] golden {} lines, mantoconvert {} lines",
                            golden_lines.len(),
                            mantoconvert_lines.len()
                        ));
                        for (number, text) in golden_lines.iter().enumerate() {
                            detail.push(format!("    {number} G {}", bounded(text)));
                        }
                        for (number, text) in mantoconvert_lines.iter().enumerate() {
                            detail.push(format!("    {number} M {}", bounded(text)));
                        }
                    }
                }
            }
        }

        divergent_total += doc_divergent.len();
        not_comparable_total += doc_not_comparable.len();
        blocks.push(format!(
            "D {label} paragraphs={} comparable={} divergent={} not_comparable={}",
            pairs.len(),
            pairs.len() - doc_not_comparable.len(),
            doc_divergent.len(),
            doc_not_comparable.len()
        ));
        blocks.extend(detail);
        if !doc_divergent.is_empty() {
            divergent.insert(label.clone(), doc_divergent.keys().copied().collect());
        }
        if !doc_not_comparable.is_empty() {
            not_comparable.insert(label, doc_not_comparable);
        }
    }

    // The report artifact: written before asserting, so the failure
    // message can point at the full detail (R-14).
    let report_path = report_dir().join("lines-l3.txt");
    fs::create_dir_all(report_dir()).expect("reports directory");
    let mut report = vec![
        "# MantoConvertPdf testbench - T10 L3 line breaks report (I-05, R-03, R-14)".to_string(),
        "# GENERATED by crates/shaping/tests/corpus_lines.rs - DO NOT EDIT BY HAND.".to_string(),
        "# Comparison: MantoConvertPdf Line::text (R-13 par. 4.1 channel tolerance applied)"
            .to_string(),
        "# against the frozen golden testbench/reports/lines-golden.txt".to_string(),
        "# (pdftotext -layout on the immutable refs; testbench/tools/golden_lines_l3.py)."
            .to_string(),
        format!(
            "# documents: {}   paragraphs: {}   comparable: {}",
            docs.len(),
            paragraphs_total,
            comparable_total
        ),
        format!(
            "# divergent: {}   not comparable: {}",
            divergent_total, not_comparable_total
        ),
    ];
    report.extend(blocks);
    fs::write(&report_path, report.join("\n") + "\n")
        .unwrap_or_else(|err| panic!("report write failed: {err}"));

    // R-14 expected classes: exact set equality, both directions.
    let mut expected_divergent: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    let mut expected_not_comparable: BTreeMap<String, BTreeSet<usize>> = BTreeMap::new();
    for expected in EXPECTED {
        let label = format!("{}/{}", expected.tier, expected.id);
        if !expected.not_comparable.is_empty() {
            expected_not_comparable.insert(
                label.clone(),
                expected.not_comparable.iter().copied().collect(),
            );
        }
        if !expected.divergent.is_empty() {
            expected_divergent.insert(
                label,
                expected.divergent.iter().map(|(index, _)| *index).collect(),
            );
        }
    }
    assert_eq!(
        not_comparable,
        expected_not_comparable,
        "not-comparable classes differ from the frozen expectations; full detail: {}",
        report_path.display()
    );
    assert_eq!(
        divergent,
        expected_divergent,
        "divergent classes differ from the frozen expectations; full detail: {}",
        report_path.display()
    );
}

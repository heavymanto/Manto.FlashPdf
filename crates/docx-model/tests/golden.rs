// This Source Code Form is subject to the terms of the Mozilla Public
// License, as v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L2 golden gate of the parser (task T07, rule R-13): for every
//! document of the text-only slice, the extracted text matches the
//! pdftotext fixture of the golden reference (word flow, R-13
//! par. 4.1) and the paragraph/heading counts match the generator's
//! ground truth (R-13 par. 4.2).
//!
//! Slow lane (plan par. 5): compiled only with `--features bench`;
//! the docx files live in the testbench corpus, outside the repo
//! (AGENTS.md). The fixtures are frozen in the repo and generated
//! once by `tools/fixgen_t07.py` (Sacra 5: regeneration is a
//! deliberate act). CI runs without this feature.

#![cfg(feature = "bench")]

use std::collections::BTreeMap;
use std::path::Path;
use std::{fs, path::PathBuf};

use docx_model::parse;
use ooxml_pkg::Package;

#[path = "fixtures/t07/slice.rs"]
mod slice;

use slice::SLICE;

/// The testbench corpus: `<repo>/../../../testbench/corpus`.
fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench/corpus")
        .canonicalize()
        .expect("testbench corpus not found: expected the repo-inside-root layout")
}

/// The frozen fixtures: `<crate>/tests/fixtures/t07`.
fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/t07")
}

/// R-13 par. 4.1: collapse every run of ASCII whitespace to one
/// space and trim the ends. Nothing else is touched: punctuation,
/// typographic dashes and U+00A0 compare as-is.
fn normalize_flow(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    for character in text.chars() {
        if matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{0b}' | '\u{0c}') {
            pending_space = true;
        } else {
            if pending_space && !out.is_empty() {
                out.push(' ');
            }
            pending_space = false;
            out.push(character);
        }
    }
    out
}

/// R-13 par. 4.2: histogram of `HeadingN` style ids by level.
fn heading_histogram(document: &docx_model::Document) -> BTreeMap<u8, usize> {
    let mut histogram: BTreeMap<u8, usize> = BTreeMap::new();
    for paragraph in document.text_paragraphs() {
        if let Some(level) = paragraph
            .style_id
            .as_deref()
            .and_then(|style| style.strip_prefix("Heading"))
            .and_then(|level| level.parse::<u8>().ok())
        {
            *histogram.entry(level).or_default() += 1;
        }
    }
    histogram
}

/// Assert equality of the two flows with a divergence context in
/// the panic message (the first differing character and its
/// surroundings on both sides).
fn assert_flow_equal(ours: &str, golden: &str, label: &str) {
    if ours == golden {
        return;
    }
    let divergence = ours
        .chars()
        .zip(golden.chars())
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| ours.chars().count().min(golden.chars().count()));
    let show = |text: &str| {
        let start = divergence.saturating_sub(60);
        let context: String = text.chars().skip(start).take(120).collect();
        format!("…{context}…")
    };
    panic!(
        "{label}: word flow diverges at char {divergence}\n  MRP:    {}\n  golden: {}",
        show(ours),
        show(golden)
    );
}

#[test]
fn text_only_slice_matches_the_golden_references() {
    assert!(
        SLICE.len() >= 26,
        "the slice moved: expected at least 26 documents (R-13 par. 7.6), got {}",
        SLICE.len()
    );
    for entry in SLICE {
        let label = format!("{}/{}", entry.tier, entry.id);
        let docx = corpus_root()
            .join(entry.tier)
            .join(format!("{}.docx", entry.id));
        let package =
            Package::open(&docx).unwrap_or_else(|err| panic!("{label}: open failed: {err}"));
        let document = parse(&package).unwrap_or_else(|err| panic!("{label}: parse failed: {err}"));

        // R-13 par. 4.2: structural counts against the frozen
        // ground truth of the generator.
        let paragraphs = document.text_paragraphs();
        assert_eq!(
            paragraphs.len(),
            entry.body_paragraphs,
            "{label}: paragraph count differs from the ground truth"
        );
        let histogram = heading_histogram(&document);
        let expected: BTreeMap<u8, usize> = entry.headings.iter().copied().collect();
        assert_eq!(
            histogram, expected,
            "{label}: heading histogram differs from the ground truth"
        );

        // R-13 par. 4.1: word flow against the frozen pdftotext
        // fixture of the golden reference.
        let fixture = fixtures_dir().join(format!("{}-{}.txt", entry.tier, entry.id));
        let golden_raw = fs::read_to_string(&fixture).unwrap_or_else(|err| {
            panic!("{label}: cannot read fixture {}: {err}", fixture.display())
        });
        let ours = paragraphs
            .iter()
            .map(|paragraph| paragraph.text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        assert_flow_equal(&normalize_flow(&ours), &normalize_flow(&golden_raw), &label);
    }
}

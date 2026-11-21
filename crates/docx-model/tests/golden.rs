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

/// The word flow of one side of the comparison after both channel
/// normalizations (errata R-13 par. 4.1, symmetric since 18 Nov
/// 2026): whitespace collapse + the space-before-punctuation strip,
/// applied identically to ours and to the golden reference.
fn channel_flow(text: &str) -> String {
    strip_spaces_before_punctuation(&normalize_flow(text))
}

/// Tolerance of the measurement channel (T07 finding, R-13 par.
/// 4.1 amendment ratified 9 Nov 2026; **symmetric errata ratified
/// 18 Nov 2026**, campaign closure T16-T22i).
///
/// LibreOffice leaves a ~1.2 pt gap between an accented glyph and
/// the following period (justification/kerning segmentation:
/// measured with `pdftotext -bbox` on refs/synthetic/leg-01.pdf),
/// and poppler's pdftotext 25.07 classifies any gap above ~1 pt as
/// a word separator. The golden flow therefore contains
/// "invalidità ." where the document says "invalidità.". Census
/// over the 26-file slice: 10 golden occurrences, 0 real ones in
/// the DOCX text - all the same "a pena di invalidità." clause of
/// the four legal documents. Since T22g our accented-cluster
/// composition emits a fresh Tm after the EMC and the artifact
/// appears in our own PDFs too.
///
/// Both sides get the strip (`channel_flow`): a real word
/// difference still diverges, so the gate stays falsifiable (the
/// abrogated golden-only convention is the T07b form; the Python
/// gate `gate_t12_l3.py` switched first, in T22g).
fn strip_spaces_before_punctuation(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut pending_space = false;
    for character in text.chars() {
        if character == ' ' {
            pending_space = true;
        } else {
            if pending_space && !matches!(character, '.' | ',' | ';' | ':' | '!' | '?') {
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

/// The first divergence point of two flows, with context on both
/// sides (the panic-message body of the gate).
fn divergence_context(ours: &str, golden: &str) -> String {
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
    format!(
        "word flow diverges at char {divergence}\n  MantoConvertPdf:    {}\n  golden: {}",
        show(ours),
        show(golden)
    )
}

/// Split a normalized flow into sentence chunks: segments between
/// runs of sentence-ending punctuation. The split is not
/// linguistic (an abbreviation like "S.p.A." splits too), but it
/// is deterministic and applied to both sides, which is all the
/// multiset fallback below needs.
///
/// No trimming (T07b hardening, R-13 par. 4.1): fragments
/// keep their surrounding spaces so a missing or extra space at
/// a fragment boundary diverges the multiset instead of being
/// absorbed. A whole
/// sentence moved by the channel reorder keeps its leading space
/// (after normalization every mid-flow fragment starts with one),
/// which is why the censused f-02 reorder stays tolerated.
fn sentences(flow: &str) -> Vec<&str> {
    flow.split(['.', '!', '?'])
        .filter(|sentence| !sentence.is_empty())
        .collect()
}

/// Measurement-channel tolerance for reordered sentences (T07
/// finding, R-13 par. 4.1 amendment ratified 9 nov 2026).
///
/// LibreOffice renders runs of different font sizes on the same
/// visual line with bounding boxes of different heights, and
/// pdftotext's line heuristic then emits the smaller run as a
/// separate line, after the following ones: the golden flow of
/// features/f-02 reads "... centralina. Corpo 16 pt.
/// L'installazione ... abilitazione. Corpo 9 pt. Georgia." where
/// the document (and the extract) say "... centralina. Corpo 9
/// pt. Corpo 16 pt. L'installazione ... abilitazione. Georgia."
/// (measured with `pdftotext -bbox` on refs/features/f-02.pdf).
///
/// When the exact flow diverges, this fallback checks that both
/// sides carry exactly the same sentences as a multiset: the
/// word-level content of every sentence stays verified for every
/// document, only the sentence ORDER is tolerated, and only
/// where the exact flow already failed. A lost, duplicated or
/// altered sentence still fails the gate.
fn sentence_histogram(flow: &str) -> BTreeMap<&str, usize> {
    let mut histogram: BTreeMap<&str, usize> = BTreeMap::new();
    for sentence in sentences(flow) {
        *histogram.entry(sentence).or_default() += 1;
    }
    histogram
}

fn assert_sentence_multiset_equal(ours: &str, golden: &str, label: &str) {
    let (ours_histogram, golden_histogram) = (sentence_histogram(ours), sentence_histogram(golden));
    if ours_histogram == golden_histogram {
        // Same sentences, different order: the tolerated channel
        // reorder, still visible in the log.
        eprintln!(
            "{label}: exact flow reordered by the measurement channel, \
             sentence multiset equal"
        );
        return;
    }
    let mut missing: Vec<&str> = Vec::new();
    let mut extra: Vec<&str> = Vec::new();
    for (sentence, &golden_count) in &golden_histogram {
        let ours_count = ours_histogram.get(sentence).copied().unwrap_or(0);
        match golden_count.cmp(&ours_count) {
            std::cmp::Ordering::Greater => missing.push(sentence),
            std::cmp::Ordering::Less => extra.push(sentence),
            std::cmp::Ordering::Equal => {}
        }
    }
    for (sentence, &ours_count) in &ours_histogram {
        if !golden_histogram.contains_key(sentence) && ours_count > 0 {
            extra.push(sentence);
        }
    }
    panic!(
        "{label}: sentence multiset differs ({} missing from MantoConvertPdf, {} extra)\n  \
         missing: {missing:?}\n  extra: {extra:?}\n{}",
        missing.len(),
        extra.len(),
        divergence_context(ours, golden)
    );
}

/// R-13 par. 4.1 (amendment ratified 9 nov 2026): the only
/// documents admitted to the sentence-multiset fallback. Today
/// just the censused reorder of features/f-02; adding an entry is
/// a deliberate, censused act.
const SENTENCE_REORDER_ALLOWLIST: &[&str] = &["features/f-02"];

/// Hardened fallback gate (T07b): when the exact flow diverges,
/// only allowlisted documents may fall back to the sentence
/// multiset; every other document fails on the exact flow alone.
fn assert_flow_matches_fallback(ours: &str, golden: &str, label: &str) {
    if !SENTENCE_REORDER_ALLOWLIST.contains(&label) {
        panic!(
            "{label}: exact word flow diverges and the document is not \
             in the sentence-reorder allowlist (R-13 par. 4.1)\n{}",
            divergence_context(ours, golden)
        );
    }
    assert_sentence_multiset_equal(ours, golden, label);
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
        let ours_flow = channel_flow(&ours);
        let golden_flow = channel_flow(&golden_raw);
        if ours_flow != golden_flow {
            // The exact flow diverges: either the parser is wrong
            // (non-allowlisted documents fail right here, allowlisted
            // ones in the multiset below) or the measurement channel
            // reordered whole sentences (the censused, allowlisted
            // f-02 tolerance): same sentences, different order.
            assert_flow_matches_fallback(&ours_flow, &golden_flow, &label);
        }
    }
}

/// Errata R-13 par. 4.1 (ratified 18 Nov 2026, campaign closure
/// T16-T22i): the space-before-punctuation strip is **symmetric** -
/// both sides of the comparison get it. Since T22g the
/// accented-cluster composition emits a fresh Tm after the EMC and
/// the ~1.2 pt channel artifact appears in our own PDFs too, so a
/// golden-only strip would flag identical documents (the Python
/// gate `tools/bench/gate_t12_l3.py` already strips both sides).
#[test]
fn space_before_punctuation_is_absorbed_symmetrically() {
    let ours = channel_flow("frase uno . Altra frase.");
    let golden = channel_flow("frase uno. Altra frase.");
    assert_eq!(ours, golden);
    assert_eq!(
        sentence_histogram(&ours),
        sentence_histogram(&golden),
        "the symmetric strip must absorb the channel artifact on both sides"
    );
}

/// T07b hardening, surviving half (R-13 par. 4.1): the fallback
/// split still does not trim. A MISSING space after sentence
/// punctuation changes the leading space of the next fragment and
/// diverges the multiset (the strip only touches spaces BEFORE
/// punctuation, never after).
#[test]
fn missing_space_after_sentence_punctuation_diverges_the_multiset() {
    let ours = channel_flow("frase uno.Altra frase.");
    let golden = channel_flow("frase uno. Altra frase.");
    assert_ne!(
        sentence_histogram(&ours),
        sentence_histogram(&golden),
        "the sentence split absorbs a missing space after punctuation"
    );
}

/// Falsifiability control of the symmetric strip (errata R-13
/// par. 4.1): a real word difference still diverges - the strip
/// tolerates only the space-before-punctuation channel artifact,
/// never content.
#[test]
fn real_word_difference_diverges_under_the_symmetric_strip() {
    let ours = channel_flow("frase uno . Parola diversa.");
    let golden = channel_flow("frase uno. Altra frase.");
    assert_ne!(ours, golden);
    assert_ne!(sentence_histogram(&ours), sentence_histogram(&golden));
}

/// T07b, R-13 par. 4.1 ratified hardening: the multiset fallback
/// is opt-in per document. Same sentences in a different order are
/// tolerated ONLY for the censused f-02 channel reorder; any other
/// document must fail on the exact flow alone.
#[test]
#[should_panic(expected = "not in the sentence-reorder allowlist")]
fn non_allowlisted_documents_never_reach_the_sentence_fallback() {
    let (reordered, original) = ("alfa. gamma. beta. delta.", "alfa. beta. gamma. delta.");
    assert_flow_matches_fallback(reordered, original, "synthetic/com-01");
}

/// The censused reorder stays tolerated for the allowlisted
/// document (mid-flow sentences keep their leading space after
/// normalization, so the multiset survives the reorder).
#[test]
fn allowlisted_document_tolerates_the_censused_reorder() {
    let (reordered, original) = ("alfa. gamma. beta. delta.", "alfa. beta. gamma. delta.");
    assert_flow_matches_fallback(reordered, original, "features/f-02");
}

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

//! L2 golden gate of the line breaker (task T10, interface I-05,
//! rule R-03): on the three sample paragraphs of the corpus, the
//! lines produced by `ShapedText::break_lines` carry the same break
//! points as the golden reference, extracted with `pdftotext
//! -layout` (the L2 measurement channel, R-14).
//!
//! Slow lane (plan par. 5): compiled only with `--features bench`;
//! the documents live in the testbench corpus, outside the repo
//! (AGENTS.md). The expected lines are frozen in the repo and
//! generated once by `tools/fixgen_t10.py` (Sacra 5: regeneration is
//! a deliberate act). CI runs without this feature.
//!
//! The gate builds the exact production slice - the shared helpers
//! of `support/corpus.rs`, used by the L3 corpus gate
//! (`corpus_lines.rs`) too: `ooxml-pkg` opens the document,
//! `docx-model` parses it, `docx-styles` resolves every run
//! (hyperlink runs included, I-03), `fonts` selects and loads the
//! faces, and the breaking thread comes from the section geometry
//! minus the resolved indents. Only the expected lines are frozen;
//! nothing about the fonts, the runs or the widths is.

#![cfg(feature = "bench")]

use docx_model::parse;
use docx_styles::Styles;
use fonts::{FontStore, FontStoreConfig};
use ooxml_pkg::Package;
use shaping::Shaper;

#[path = "fixtures/t10/lines.rs"]
mod lines;

#[path = "support/corpus.rs"]
mod corpus;

use corpus::{body_pairs, corpus_root, shape_runs_with, store_face, thread_width};
use lines::SAMPLES;

#[test]
fn golden_line_breaks_match_the_reference() {
    let root = corpus_root();
    let store = FontStore::open(&FontStoreConfig {
        include_system: true,
        ..FontStoreConfig::default()
    })
    .expect("font store must open (the bench has every family installed, T09 L3)");
    let shaper = Shaper::new();

    for sample in SAMPLES {
        let label = format!("{}/{}", sample.tier, sample.id);
        let path = root.join(sample.tier).join(format!("{}.docx", sample.id));
        let package =
            Package::open(&path).unwrap_or_else(|err| panic!("{label}: open failed: {err}"));
        let document = parse(&package).unwrap_or_else(|err| panic!("{label}: parse failed: {err}"));
        let styles = Styles::from_package(&package)
            .unwrap_or_else(|err| panic!("{label}: styles failed: {err}"));
        assert_eq!(
            document.sections.len(),
            1,
            "{label}: the L2 samples are single-section"
        );
        let (section, paragraph) = body_pairs(&document)[sample.para_index];

        let mut resolve =
            |family: &str, bold: bool, italic: bool| store_face(&store, family, bold, italic);
        let runs = shape_runs_with(&styles, paragraph, &mut resolve);
        let width = thread_width(section, &styles, paragraph);
        let shaped = shaper
            .shape(&runs)
            .unwrap_or_else(|err| panic!("{label}: shape failed: {err}"));
        let broken = shaped.break_lines(width);

        assert_eq!(
            broken.len(),
            sample.expected_lines.len(),
            "{label}: line count diverges from the golden"
        );
        for (index, line) in broken.iter().enumerate() {
            assert_eq!(
                line.text, sample.expected_lines[index],
                "{label}: line {index} diverges from the golden"
            );
        }
    }
}

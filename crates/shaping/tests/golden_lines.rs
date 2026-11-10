// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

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
//! The gate builds the exact production slice: `ooxml-pkg` opens the
//! document, `docx-model` parses it, `docx-styles` resolves every
//! run (hyperlink runs included, I-03), `fonts` selects and loads
//! the faces, and the breaking thread comes from the section
//! geometry minus the resolved indents. Only the expected lines are
//! frozen; nothing about the fonts, the runs or the widths is.

#![cfg(feature = "bench")]

use std::path::Path;
use std::path::PathBuf;

use docx_model::parse;
use docx_model::{Block, Document, Paragraph, Run, RunContent, Section};
use docx_styles::Styles;
use fonts::FontStore;
use fonts::FontStoreConfig;
use fonts::FontStyle;
use ooxml_pkg::Package;
use shaping::ShapeRun;
use shaping::Shaper;

#[path = "fixtures/t10/lines.rs"]
mod lines;

use lines::SAMPLES;

/// The testbench corpus: `<repo>/../../../testbench/corpus`.
fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../testbench/corpus")
        .canonicalize()
        .expect("testbench corpus not found: expected the repo-inside-root layout")
}

/// The top-level body paragraphs of the document (tables
/// excluded): the same count the fixture's `para_index` freezes
/// over `Block::Paragraph`.
fn body_paragraphs(document: &Document) -> Vec<&Paragraph> {
    document
        .sections
        .iter()
        .flat_map(|section| section.body.iter())
        .filter_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph),
            _ => None,
        })
        .collect()
}

/// The breaking thread of a paragraph (pt): text width of the page
/// minus the resolved left and right indents (R-05 is not frozen
/// here: it is resolved from the document every run).
fn thread_width(section: &Section, styles: &Styles, paragraph: &Paragraph) -> f64 {
    let mut width = section.page.width.to_points()
        - section.page.margins.left.to_points()
        - section.page.margins.right.to_points();
    if let Some(indent) = styles.resolve_paragraph(paragraph).indent {
        if let Some(left) = indent.left {
            width -= left.to_points();
        }
        if let Some(right) = indent.right {
            width -= right.to_points();
        }
    }
    width
}

/// The text chunks of a paragraph in document order, hyperlink runs
/// included (their text is visible in the reference, R-13 par. 5;
/// they are resolved with the same `resolve_run` call, I-03). Tabs
/// and breaks become spaces, mirroring the R-13 extract: the L2
/// samples carry none, the mirror keeps the walk honest anyway.
fn text_chunks<'a>(paragraph: &'a Paragraph) -> Vec<(&'a Run, String)> {
    fn walk<'a>(run: &'a Run, out: &mut Vec<(&'a Run, String)>) {
        for content in &run.content {
            match content {
                RunContent::Text(value) => out.push((run, value.clone())),
                RunContent::Hyperlink(hyperlink) => {
                    for nested in &hyperlink.runs {
                        walk(nested, out);
                    }
                }
                RunContent::Tab | RunContent::Break(_) => out.push((run, " ".to_string())),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    for run in &paragraph.runs {
        walk(run, &mut out);
    }
    out
}

/// The resolved runs of a paragraph, ready for the shaper: every
/// chunk keeps its resolved face and size, so mixed-font paragraphs
/// shape with their real advances.
fn shape_runs(styles: &Styles, store: &FontStore, paragraph: &Paragraph) -> Vec<ShapeRun> {
    let mut runs = Vec::new();
    for (run, text) in text_chunks(paragraph) {
        if text.is_empty() {
            continue;
        }
        let props = styles.resolve_run(paragraph, run);
        let family = props
            .font_family
            .as_deref()
            .expect("resolved run must carry a family (docDefaults, R-01)");
        let size_pt = props
            .font_size
            .expect("resolved run must carry a size (docDefaults, R-01)")
            .to_points();
        let selected = store.select(
            family,
            FontStyle {
                bold: props.bold.unwrap_or(false),
                italic: props.italic.unwrap_or(false),
            },
        );
        let face = store
            .load(&selected)
            .expect("the selected face must load (bench fonts are installed)");
        runs.push(ShapeRun {
            text,
            face,
            size_pt,
        });
    }
    runs
}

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
        let section = &document.sections[0];
        let paragraphs = body_paragraphs(&document);
        let paragraph = paragraphs[sample.para_index];

        let runs = shape_runs(&styles, &store, paragraph);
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

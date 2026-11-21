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

//! L1 tests of the `w:keepLines` feed through the engine (task
//! T11b): the style-declared flag (the corpus shape: Heading1-9)
//! and the direct declaration both travel the cascade into the
//! paginator's whole-paragraph withdrawal (R-12 D7, already
//! ratified). The withdrawal law itself has its own suite in
//! `layout` (tests/paginate.rs); here only the composition
//! contract, end to end on the probe face.
//!
//! Observable: a 20-line paragraph placed after a 60-line filler
//! cannot fit on one page (page capacity ~69 lines at the probe
//! face's 220-twip step). Without the flag the paragraph splits
//! across the page boundary; with it the whole paragraph moves to
//! the next page. Fixture lines are deterministic: one `w:br`
//! closes one line (T18b law).

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// A paragraph of `count` hard-broken lines at 11 pt on the probe
/// face, optionally styled. One `w:br` closes one line (T18b law):
/// the breaks are run-level elements between the text segments.
fn broken_paragraph(style: Option<&str>, count: usize) -> String {
    let run_body = (1..=count)
        .map(|i| format!(r#"<w:t xml:space="preserve">Line {i:02}</w:t>"#))
        .collect::<Vec<_>>()
        .join("<w:br/>");
    let pstyle = match style {
        Some(id) => format!(r#"<w:pStyle w:val="{id}"/>"#),
        None => String::new(),
    };
    format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>{}</w:r></w:p>"#,
        ),
        pstyle, run_body,
    )
}

/// The fixture styles: a default Normal, a `Keep` style carrying
/// `w:keepLines` (the Heading shape of every corpus document) and
/// a `Plain` control style without it.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Keep">"#,
            r#"<w:name w:val="Keep"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:keepLines/></w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Plain">"#,
            r#"<w:name w:val="Plain"/><w:basedOn w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The per-page line counts of the composed document: a 60-line
/// filler followed by the given 20-line paragraph.
fn page_line_counts(dir: &TempDir, paragraph: String) -> Vec<usize> {
    let body = broken_paragraph(None, 60) + &paragraph;
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed
        .document
        .pages
        .iter()
        .map(|page| page.lines.len())
        .collect()
}
#[test]
fn style_keep_lines_moves_the_whole_paragraph() {
    // The Keep-styled paragraph does not split at the boundary:
    // the 60 filler lines stay alone on page 1, all 20 lines of
    // the kept paragraph land on page 2 (R-12 D7 whole move).
    let dir = TempDir::new("keeplines-style");
    write_probe_font(&dir);
    let counts = page_line_counts(&dir, broken_paragraph(Some("Keep"), 20));
    assert_eq!(counts, vec![60, 20]);
}

#[test]
fn plain_paragraph_splits_at_the_boundary() {
    // Control: the same 20-line paragraph without the flag splits
    // across the page boundary - page 1 carries more than the
    // filler, page 2 less than the whole paragraph.
    let dir = TempDir::new("keeplines-plain");
    write_probe_font(&dir);
    let counts = page_line_counts(&dir, broken_paragraph(Some("Plain"), 20));
    assert_eq!(counts.len(), 2);
    assert!(counts[0] > 60, "the plain paragraph splits: {counts:?}");
    assert!(counts[1] < 20, "the plain paragraph splits: {counts:?}");
}

#[test]
fn direct_keep_lines_moves_the_whole_paragraph() {
    // The direct declaration (no style) feeds the same withdrawal.
    let dir = TempDir::new("keeplines-direct");
    write_probe_font(&dir);
    let run_body = (1..=20)
        .map(|i| format!(r#"<w:t xml:space="preserve">Line {i:02}</w:t>"#))
        .collect::<Vec<_>>()
        .join("<w:br/>");
    let direct = format!(
        concat!(
            r#"<w:p><w:pPr><w:keepLines/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>{}</w:r></w:p>"#,
        ),
        run_body,
    );
    let counts = page_line_counts(&dir, direct);
    assert_eq!(counts, vec![60, 20]);
}

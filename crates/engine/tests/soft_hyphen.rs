// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/agpl-3.0.html>.

//! L1 tests of the non-breaking hyphen (G3, lotto 19, law
//! L-NOBREAKHYPHEN, verbale `TMP\g3\nobreakhyphen\`): the
//! L-SOFTHYPHEN (R-47, `sonda706.py`): `<w:softHyphen/>` and U+00AD let a
//! word go on in the next line, and only there the hyphen shows.
//!
//! Letters are 5.5 pt, spaces and the hyphen 2.75 pt, the lines 85 pt.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The probe face with the hyphen: letters at 500 units, the space
/// and '-' at 250 (11 pt -> 5.5 / 2.75 pt).
fn probe_face() -> FaceSpec {
    FaceSpec::probe().with_glyph('-', 250)
}

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The knife-edge paragraph properties: the A4 filo (10466 tw at the
/// support's 720 margins) minus `w:ind` 8766 = a 1700 tw (85 pt)
/// thread.
const PPR: &str = concat!(
    r#"<w:pPr><w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
    r#"<w:ind w:left="8766"/><w:jc w:val="left"/></w:pPr>"#,
);

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&probe_face()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The glyph count of a line (the nbsp_glue_gates convention).
fn glyph_count(line: &pdf_out::RenderLine) -> usize {
    line.runs.iter().map(|run| run.glyphs.len()).sum()
}

/// The glyph count of every line of page one, in order.
fn line_glyphs(composed: &engine::Composed) -> Vec<usize> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(glyph_count)
        .collect()
}

fn lines_of(runs: &str) -> Vec<usize> {
    let dir = TempDir::new("soft-hyphen");
    line_glyphs(&compose(&dir, &format!("<w:p>{PPR}{runs}</w:p>")))
}

const SOFT: &str = "<w:r><w:softHyphen/></w:r>";

fn text(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

#[test]
fn a_word_goes_on_behind_its_soft_hyphen() {
    // `AAAAAAAAAA FFF-` is 77 pt, the whole word would take 91.
    let element = [text("AAAAAAAAAA FFF").as_str(), SOFT, &text("AAA")].concat();
    assert_eq!(lines_of(&element), [15, 3]);
    assert_eq!(lines_of(&text("AAAAAAAAAA FFF\u{ad}AAA")), [15, 3]);
}

#[test]
fn the_last_soft_hyphen_that_fits_divides_the_word() {
    let word = [text("FFFFFFFF"), text("FFFF"), text("AAAAAA")].join(SOFT);
    assert_eq!(lines_of(&word), [13, 6]);
}

#[test]
fn a_soft_hyphen_inside_a_line_leaves_no_trace() {
    let element = [text("FFF").as_str(), SOFT, &text("AAA")].concat();
    assert_eq!(lines_of(&element), [6]);
    let dir = TempDir::new("soft-hyphen");
    let composed = compose(&dir, &format!("<w:p>{PPR}{element}</w:p>"));
    assert!(!matches!(
        composed.decision,
        FallbackDecision::Fallback { .. }
    ));
}

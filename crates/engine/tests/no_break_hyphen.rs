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
//! `<w:noBreakHyphen/>` renders the plain hyphen (U+002D, the same
//! glyph and width as the literal one - probe S1) but is NEVER a
//! break opportunity of R-03: LibreOffice moves the whole token to
//! the next line where the literal hyphen divides (probe S2, the
//! knife-edge sweep of `probe_break.py`: indent 6200/6600 - the
//! literal breaks `AAAAAAAAAA non-` / `FAS...`, the element keeps
//! `non-FAS` whole on the second line).
//!
//! The fixture reproduces the knife-edge at the probe face: letters
//! 5.5 pt, spaces and the hyphen 2.75 pt at 11 pt, thread 85 pt via
//! `w:ind` - `AAAAAAAAAA non-` is 77 pt (fits), `AAAAAAAAAA non-FAS`
//! is 93.5 pt (does not).
//!
//! RED stage: today the element is dropped by the generic run-content
//! skip (`nonFAS`, the honest `Other(w:noBreakHyphen)` reason) and
//! the second paragraph reads `[10, 6]` glyphs per line.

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
        .map(|line| glyph_count(line))
        .collect()
}

/// The law: the element renders the hyphen and NEVER breaks after
/// it - the whole token moves to the next line - while the LITERAL
/// hyphen at the same geometry still divides (the R-03 pin, probe
/// S2's knife-edge columns).
#[test]
fn no_break_hyphen_renders_but_never_divides() {
    let dir = TempDir::new("nobh-law");
    let literal = format!(
        concat!(
            r#"<w:p>"#,
            r#"{PPR}"#,
            r#"<w:r><w:t xml:space="preserve">AAAAAAAAAA non-FAS</w:t></w:r></w:p>"#,
        ),
        PPR = PPR,
    );
    let element = format!(
        concat!(
            r#"<w:p>"#,
            r#"{PPR}"#,
            r#"<w:r><w:t xml:space="preserve">AAAAAAAAAA non</w:t>"#,
            r#"<w:noBreakHyphen/>"#,
            r#"<w:t>FAS</w:t></w:r></w:p>"#,
        ),
        PPR = PPR,
    );
    let composed = compose(&dir, &format!("{literal}{element}"));
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the element is modeled, no reason: {composed:?}"
    );
    // Literal first: "AAAAAAAAAA non-" (14 glyphs) then "FAS" (3).
    // Element second: "AAAAAAAAAA" (10 - the hyphen opportunity is
    // suppressed, the space is the rightmost fitting one) then the
    // whole "non-FAS" (7, hyphen included).
    assert_eq!(
        line_glyphs(&composed),
        vec![14, 3, 10, 7],
        "literal divides, element keeps the token whole"
    );
}

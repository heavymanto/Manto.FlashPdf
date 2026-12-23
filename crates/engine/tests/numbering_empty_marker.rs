// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If you did not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the empty-marker law (G3 lotto L4-105, law
//! L-EMPTYMARK): a level whose marker resolves to EMPTY text - a
//! `w:numFmt=none` with an empty lvlText, direct or reached through a
//! `w:numStyleLink` chain - renders no glyph and is NOT an
//! unrepresentable marker: no honest `numbering: marker` reason. The
//! honest reason stays for the formats outside the vocabulary.
//!
//! Golden evidence (`TMP\g3\...\L4-105` LibreOffice 26.2.6.3 golden,
//! `probe\g3_ref105.txt`): the DefTerm terms ("Affiliates", "Audit",
//! "Beneficiary") carry no marker, the DefLevel2 letters "(a)..(i)"
//! restart after each term.

mod support;

use docx_model::Feature;
use engine::{Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
        .with_glyph('(', 250)
        .with_glyph(')', 250)
}

/// Direct: numId 30 -> abstract 30, level 0 `none` with EMPTY lvlText.
/// Chained: numId 31 -> abstract 31 (no levels, `numStyleLink` to
/// style `EmptyTerms`) -> numId 32 -> abstract 32, level 0 `none`
/// with EMPTY lvlText.
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="30">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="none"/>"#,
            r#"<w:lvlText w:val=""/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="32">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="none"/>"#,
            r#"<w:lvlText w:val=""/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="31">"#,
            r#"<w:styleLink w:val="EmptyTerms"/>"#,
            r#"<w:numStyleLink w:val="EmptyTerms"/>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="30"><w:abstractNumId w:val="30"/></w:num>"#,
            r#"<w:num w:numId="31"><w:abstractNumId w:val="31"/></w:num>"#,
            r#"<w:num w:numId="32"><w:abstractNumId w:val="32"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    )
}

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:style w:type="numbering" w:styleId="EmptyTerms">"#,
            r#"<w:name w:val="Empty Terms"/>"#,
            r#"<w:pPr><w:numPr><w:numId w:val="32"/></w:numPr></w:pPr>"#,
            r#"</w:style>"#,
            r#"</w:styles>"#,
        ),
        "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    )
}

fn numbered(num_id: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="{}"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        num_id, text,
    )
}

fn decision_of(body: String) -> (FallbackDecision, usize) {
    let dir = TempDir::new("empty-marker");
    dir.write("Probe.ttf", &ttf(&marker_face()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
                .with_styles(&styles())
                .with_numbering(&numbering()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = composed.document.pages[0].lines.len();
    (composed.decision, lines)
}

fn has_marker_reason(decision: &FallbackDecision) -> bool {
    match decision {
        FallbackDecision::Convert => false,
        FallbackDecision::Fallback(reasons) => reasons
            .iter()
            .any(|reason| reason.feature == Feature::Other("numbering: marker".to_string())),
    }
}

#[test]
fn a_direct_empty_marker_is_not_an_unrepresentable_marker() {
    let (decision, lines) = decision_of(numbered(30, "Term"));
    assert_eq!(lines, 1);
    assert!(
        !has_marker_reason(&decision),
        "an empty marker renders no glyph and no honest reason: {decision:?}"
    );
}

#[test]
fn an_empty_marker_reached_through_a_numstylelink_chain_is_not_unrepresentable() {
    let (decision, lines) = decision_of(numbered(31, "Chained term"));
    assert_eq!(lines, 1);
    assert!(
        !has_marker_reason(&decision),
        "a chained empty marker renders no glyph and no honest reason: {decision:?}"
    );
}

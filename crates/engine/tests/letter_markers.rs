// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the letter and roman numbering markers (DOCX-NEW
//! campaign, causa 4 LISTE-MARCATORI - law L-LETTERMARK): a level
//! whose `w:numFmt` is lowerLetter/upperLetter/lowerRoman/upperRoman
//! COUNTS like a decimal level - its marker renders through the same
//! T16c machinery (the lvlText with every `%N` replaced by the
//! counter of level N-1 rendered in THAT level's format, the hanging
//! zone geometry, the T28i font/size laws, the T28v line metrics)
//! and the counter use-then-increments. A `startOverride` seeds the
//! letter (the L2-23 golden: the b. -> e. override). Every other
//! non-decimal format keeps the honest `numbering: <fmt>` reason of
//! T16c/T28i.
//!
//! Black-box evidence: `TMP\docx-new\passo0-c4-legge*.txt` (the
//! golden of L2-15 `a. b. c.`, L2-14 `a.`/`i.`, L2-23 `i) ii) iii)`,
//! `I. II.`, `A.`, the b.->e. startOverride, L2-16 `B`/`C`).
//! Census: 57 DOCX-NEW documents carry lowerLetter, 57 lowerRoman,
//! 14 upperLetter, 12 upperRoman; corpus-78 and campaign-50 carry
//! ONLY decimal and bullet (immune by construction, the byte gate
//! checks); the DOCK-ADV letter/roman levels are never referenced
//! by a paragraph (dead levels, the sets gate checks).
//!
//! Probe face at 11 pt: A = 176 twips, first baseline 896; margin
//! 720, level 0 left 720 -> x0 = 1440, marker at 722 (the T22g +2
//! bias).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The marker face: the probe (all ASCII letters) plus the digits
/// and the period, so every marker text of the fixtures ("a.",
/// "i.", "1.a.") shapes on the fixture itself.
fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
}

/// The fixture numbering: four single-level abstracts counting in
/// the letter/roman formats ("%1." markers, left 720, hanging 720),
/// one two-level abstract mixing decimal (level 0) with lowerLetter
/// (level 1, "%1.%2." - the cross-level reference), and a
/// lowerLetter instance with startOverride 5 (the golden b. -> e.
/// shape: the fifth letter).
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="20">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="21">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="lowerRoman"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="22">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="upperLetter"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="23">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="upperRoman"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="24">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/>"#,
            r#"<w:lvlText w:val="%1.%2."/>"#,
            r#"<w:pPr><w:ind w:left="1440" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="25">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="30"><w:abstractNumId w:val="20"/></w:num>"#,
            r#"<w:num w:numId="31"><w:abstractNumId w:val="21"/></w:num>"#,
            r#"<w:num w:numId="32"><w:abstractNumId w:val="22"/></w:num>"#,
            r#"<w:num w:numId="33"><w:abstractNumId w:val="23"/></w:num>"#,
            r#"<w:num w:numId="34"><w:abstractNumId w:val="24"/></w:num>"#,
            r#"<w:num w:numId="35"><w:abstractNumId w:val="25"/>"#,
            r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/></w:lvlOverride>"#,
            r#"</w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:styles xmlns:w="{}">"#,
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

fn numbered(num_id: u32, ilvl: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{}"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        ilvl, num_id, text,
    )
}

fn compose(dir: &TempDir, body: String) -> engine::Composed {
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
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The glyph ids of the first run of `line`, in order.
fn first_run_ids(line: &pdf_out::RenderLine) -> Vec<u16> {
    line.runs[0].glyphs.iter().map(|glyph| glyph.id).collect()
}

fn ids(face: &FaceSpec, text: &str) -> Vec<u16> {
    text.chars()
        .map(|c| glyph_id(face, c).unwrap_or_else(|| panic!("the face maps {c:?}")))
        .collect()
}

#[test]
fn lower_letter_markers_render_and_advance() {
    // Three level-0 paragraphs of the lowerLetter instance: "a.",
    // "b.", "c." in the hanging zone (x 722, the T22g bias), the
    // content at x 1442 - the decimal geometry verbatim. No honest
    // reason: the letter formats count.
    let dir = TempDir::new("letter-markers");
    let body = numbered(30, 0, "Alpha") + &numbered(30, 0, "Beta") + &numbered(30, 0, "Gamma");
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the lowerLetter level counts: {composed:?}"
    );
    let face = marker_face();
    let expected = ["a.", "b.", "c."].map(|text| ids(&face, text));
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3);
    for (line, expected) in lines.iter().zip(expected) {
        assert_eq!(line.runs.len(), 2);
        assert_eq!(first_run_ids(line), expected);
        assert_eq!(line.runs[0].x_tw.get(), 722);
        assert_eq!(line.runs[1].x_tw.get(), 1442);
    }
}

#[test]
fn roman_markers_render_the_canonical_form() {
    // Two level-0 paragraphs of the lowerRoman instance: "i.",
    // "ii.".
    let dir = TempDir::new("roman-markers");
    let body = numbered(31, 0, "Alpha") + &numbered(31, 0, "Beta");
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the lowerRoman level counts: {composed:?}"
    );
    let face = marker_face();
    let expected = ["i.", "ii."].map(|text| ids(&face, text));
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2);
    for (line, expected) in lines.iter().zip(expected) {
        assert_eq!(first_run_ids(line), expected);
    }
}

#[test]
fn upper_twins_render_uppercase() {
    // One paragraph each of the upperLetter and upperRoman
    // instances: "A." and "I.".
    let dir = TempDir::new("upper-markers");
    let body = numbered(32, 0, "Alpha") + &numbered(33, 0, "Beta");
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the upper formats count: {composed:?}"
    );
    let face = marker_face();
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(first_run_ids(&lines[0]), ids(&face, "A."));
    assert_eq!(first_run_ids(&lines[1]), ids(&face, "I."));
}

#[test]
fn cross_level_reference_renders_each_level_in_its_own_format() {
    // A level-0 decimal paragraph ("1.") then a level-1 lowerLetter
    // paragraph of the same instance: the "%1.%2." template renders
    // the level-0 counter in DECIMAL and the own level-1 counter in
    // LETTERS - "1.a.".
    let dir = TempDir::new("cross-level");
    let body = numbered(34, 0, "Alpha") + &numbered(34, 1, "Beta");
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the mixed instance counts: {composed:?}"
    );
    let face = marker_face();
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(first_run_ids(&lines[0]), ids(&face, "1."));
    assert_eq!(first_run_ids(&lines[1]), ids(&face, "1.a."));
}

#[test]
fn start_override_seeds_the_letter() {
    // The startOverride 5 on a lowerLetter level seeds the fifth
    // letter: "e." (the L2-23 golden b. -> e. shape).
    let dir = TempDir::new("letter-override");
    let composed = compose(&dir, numbered(35, 0, "Alpha"));
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the overridden letter level counts: {composed:?}"
    );
    let face = marker_face();
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(first_run_ids(line), ids(&face, "e."));
}

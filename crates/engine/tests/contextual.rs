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

//! L1 tests of the contextualSpacing propagation through the engine
//! (task T16a): a style-declared `w:contextualSpacing` travels the
//! cascade into the layout boundary, observable as the rendered
//! baseline step between two same-style paragraphs. The boundary law
//! itself has its own suite in `layout` (tests/contextual.rs); here
//! only the composition contract, end to end on the probe face.
//!
//! Probe face at 11 pt: A = 176, D = 44 twips, single-rule boundary
//! round_twips(44 + 176) = 220; first baseline = 720 + 176 = 896.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// One styled paragraph with a direct after of 40 twips and a probe
/// run at 11 pt.
fn styled_paragraph(style: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="{}"/>"#,
            r#"<w:spacing w:after="40"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        style, text,
    )
}

/// The fixture styles: a default Normal, a `Ctx` style carrying
/// `w:contextualSpacing` (the corpus ListParagraph shape) and an
/// `Other` style without it.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Ctx">"#,
            r#"<w:name w:val="Ctx"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:contextualSpacing/></w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Other">"#,
            r#"<w:name w:val="Other"/><w:basedOn w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The rendered baselines of the first page, composing `body` with
/// the fixture styles.
fn baselines(dir: &TempDir, body: String) -> Vec<i32> {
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
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn same_style_contextual_suppresses_the_after() {
    // Two Ctx paragraphs, after 40 twips each: the boundary keeps
    // the pure line step. 896 + 220 = 1116.
    let dir = TempDir::new("ctx-same");
    write_probe_font(&dir);
    let body = styled_paragraph("Ctx", "Alpha beta") + &styled_paragraph("Ctx", "Gamma delta");
    assert_eq!(baselines(&dir, body), vec![896, 1116]);
}

#[test]
fn different_style_keeps_the_boundary() {
    // Ctx then Other: different styles, no suppression - the 40
    // twips survive. 896 + 220 + 40 = 1156.
    let dir = TempDir::new("ctx-diff");
    write_probe_font(&dir);
    let body = styled_paragraph("Ctx", "Alpha beta") + &styled_paragraph("Other", "Gamma delta");
    assert_eq!(baselines(&dir, body), vec![896, 1156]);
}

#[test]
fn same_style_without_the_flag_keeps_the_boundary() {
    // Control: two Other paragraphs, same style, no flag - the 40
    // twips survive. 896 + 220 + 40 = 1156.
    let dir = TempDir::new("ctx-off");
    write_probe_font(&dir);
    let body = styled_paragraph("Other", "Alpha beta") + &styled_paragraph("Other", "Gamma delta");
    assert_eq!(baselines(&dir, body), vec![896, 1156]);
}

#[test]
fn a_contextual_paragraph_drops_its_own_before() {
    // L-CTXOWN (R-04): the flag of the paragraph above does not count for
    // the before of the one below. Probe `sonda145.py`.
    let dir = TempDir::new("ctx-own");
    write_probe_font(&dir);
    let pair = |above: &str, below: &str| {
        let one = |own: &str, spacing: &str, text: &str| {
            styled_paragraph("Other", text)
                .replace(r#"<w:spacing w:after="40"/>"#, &format!("{spacing}{own}"))
        };
        let body = one(above, r#"<w:spacing w:after="40"/>"#, "Alpha")
            + &one(below, r#"<w:spacing w:before="200"/>"#, "Beta");
        let lines = baselines(&dir, body);
        lines[1] - lines[0] - 220
    };
    let on = "<w:contextualSpacing/>";
    assert_eq!(pair("", ""), 200);
    assert_eq!(pair("", on), 40);
    assert_eq!(pair(r#"<w:contextualSpacing w:val="0"/>"#, on), 40);
    assert_eq!(pair(on, ""), 200);
    assert_eq!(pair(on, on), 0);
}

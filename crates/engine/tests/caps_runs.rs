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

//! L1 tests of the all-caps run transform (DOCX-NEW campaign, causa
//! 8 MINORI - law L-CAPS): a run carrying `w:rPr/w:caps` (directly
//! or through its style chain) uppercases at composition - the
//! glyphs, the widths and the text layer all read the uppercase
//! form, the way the golden master renders it. Census
//! (`TMP\docx-new\passo0_c8_caps.py`): 163 direct body + 8 part +
//! 214 style declarations over ~45 DOCX-NEW documents, zero in the
//! certified corpora.
//!
//! RED stage: today `w:caps` falls in the generic rPr skip and
//! reports the honest `Other(w:caps)` reason; the text composes
//! lowercase.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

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
            r#"<w:style w:type="character" w:styleId="Shout">"#,
            r#"<w:name w:val="shout"/>"#,
            r#"<w:rPr><w:caps/></w:rPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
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

/// The glyph ids of the first run of the first line.
fn first_run_ids(composed: &engine::Composed) -> Vec<u16> {
    composed.document.pages[0].lines[0].runs[0]
        .glyphs
        .iter()
        .map(|glyph| glyph.id)
        .collect()
}

fn ids(text: &str) -> Vec<u16> {
    text.chars()
        .map(|c| glyph_id(&FaceSpec::probe(), c).unwrap_or_else(|| panic!("maps {c:?}")))
        .collect()
}

#[test]
fn direct_caps_uppercases_the_run() {
    let dir = TempDir::new("caps-direct");
    let body = concat!(
        r#"<w:p><w:r><w:rPr><w:caps/></w:rPr>"#,
        r#"<w:t>Mixed</w:t></w:r></w:p>"#,
    );
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "caps is modeled, no reason: {composed:?}"
    );
    assert_eq!(first_run_ids(&composed), ids("MIXED"));
}

#[test]
fn style_caps_uppercases_through_the_chain() {
    let dir = TempDir::new("caps-style");
    let body = concat!(
        r#"<w:p><w:r><w:rPr><w:rStyle w:val="Shout"/></w:rPr>"#,
        r#"<w:t>quiet</w:t></w:r></w:p>"#,
    );
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the style caps is modeled: {composed:?}"
    );
    assert_eq!(first_run_ids(&composed), ids("QUIET"));
}

#[test]
fn caps_off_keeps_the_text_and_the_honesty() {
    // An explicit `w:val="0"` turns the transform off - the text
    // stays as written (and a style declaration can be overridden
    // the same way).
    let dir = TempDir::new("caps-off");
    let body = concat!(
        r#"<w:p><w:r><w:rPr><w:caps w:val="0"/></w:rPr>"#,
        r#"<w:t>Mixed</w:t></w:r></w:p>"#,
    );
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the off value is modeled too: {composed:?}"
    );
    assert_eq!(first_run_ids(&composed), ids("Mixed"));
}

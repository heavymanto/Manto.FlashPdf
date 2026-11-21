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

//! L1 tests of the footnote/endnote reason ownership (task T21a,
//! campaign «50 uguali», cause C6 - the model half): with the fn/en
//! references out of the parser's unsupported list (I-02 amendment,
//! docGrid/VertAlign pattern), the honest reason moves to the engine
//! walk - the double threshold of T17a's `Feature::Table`: the walk
//! owns `Feature::Footnote`/`Feature::Endnote` at the carrying
//! paragraph's body location until T21b renders the note areas.
//! Visible behavior only: the fallback decision and its reason
//! locations, never the walk internals. Fast lane.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (the shared shape of
/// the engine suites).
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

/// Composes a document whose body carries the given raw extra XML
/// after one plain paragraph (the reference paragraph is `body[1]`).
fn compose(dir: &TempDir, extra_body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&["Corpo"])
        .with_extra_body(extra_body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The decision reasons as "Debug-of-feature@location" strings.
fn reasons(composed: &engine::Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

/// A superscript reference run, the campaign shape.
const REF_RPR: &str = r#"<w:rPr><w:vertAlign w:val="superscript"/></w:rPr>"#;

#[test]
fn footnote_reference_reports_the_walk_reason_at_its_body_location() {
    // The reference paragraph is body[1] (one plain paragraph, then
    // the carrying one): the walk owns the reason there, once, while
    // the parser stays silent.
    let dir = TempDir::new("fn-reason");
    let body = format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/></w:rPr><w:t>Nota</w:t></w:r>"#,
            r#"<w:r>{rpr}<w:footnoteReference w:id="1"/></w:r></w:p>"#,
        ),
        rpr = REF_RPR,
    );
    let composed = compose(&dir, &body);
    assert_eq!(
        reasons(&composed),
        vec!["Footnote@body[1]".to_string()],
        "the walk must own the footnote reason at the carrying paragraph"
    );
}

#[test]
fn endnote_reference_reports_the_walk_reason_at_its_body_location() {
    let dir = TempDir::new("en-reason");
    let body = format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/></w:rPr><w:t>Nota</w:t></w:r>"#,
            r#"<w:r>{rpr}<w:endnoteReference w:id="1"/></w:r></w:p>"#,
        ),
        rpr = REF_RPR,
    );
    let composed = compose(&dir, &body);
    assert_eq!(
        reasons(&composed),
        vec!["Endnote@body[1]".to_string()],
        "the walk must own the endnote reason at the carrying paragraph"
    );
}

#[test]
fn plain_document_stays_a_convert_decision() {
    // Control: without references the decision is a plain Convert -
    // the reason is owned by the carrying paragraph only.
    let dir = TempDir::new("fn-control");
    let composed = compose(&dir, "");
    assert_eq!(composed.decision, FallbackDecision::Convert);
}

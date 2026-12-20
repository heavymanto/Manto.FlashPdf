// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the small-caps run transform (DOCX-NEW campaign, causa
//! 10 - law L-SMALLCAPS): a run carrying `w:rPr/w:smallCaps`
//! (directly or through its style chain, `w:val="0"` turns it off)
//! renders its text UPPERCASE with the originally-lowercase letters
//! at 0.8x the run size and the originally-uppercase letters at full
//! size (measured on the LO probe `probe_c10_lo.py`: Tf 9.6 on a
//! 12 pt run, 14.4 on 18 pt; the text channel reads all uppercase).
//! Census (`passo0_c10_smallcaps.py`): 32 DOCX-NEW carriers, 94
//! direct/part runs + ~70 dormant style declarations, zero in the
//! certified corpora.
//!
//! RED stage: today `w:smallCaps` falls in the generic rPr skip and
//! reports the honest `Other(w:smallCaps)` reason; the text composes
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
            r#"<w:style w:type="character" w:styleId="Whisper">"#,
            r#"<w:name w:val="whisper"/>"#,
            r#"<w:rPr><w:smallCaps/></w:rPr></w:style>"#,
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

/// The (glyph ids, size) of every run of the first line.
fn line_runs(composed: &engine::Composed) -> Vec<(Vec<u16>, f64)> {
    composed.document.pages[0].lines[0]
        .runs
        .iter()
        .map(|run| {
            (
                run.glyphs.iter().map(|glyph| glyph.id).collect(),
                run.size_pt,
            )
        })
        .collect()
}

fn ids(text: &str) -> Vec<u16> {
    text.chars()
        .map(|c| glyph_id(&FaceSpec::probe(), c).unwrap_or_else(|| panic!("maps {c:?}")))
        .collect()
}

#[test]
fn small_caps_uppercases_with_reduced_lowercase_letters() {
    // Law L-SMALLCAPS: "Mixed" renders as "MIXED" with 'M'
    // (originally uppercase) at the full 11 pt and "IXED"
    // (originally lowercase) at 0.8 x 11 = 8.8 pt.
    let dir = TempDir::new("smcp-direct");
    let body = concat!(
        r#"<w:p><w:r><w:rPr><w:smallCaps/></w:rPr>"#,
        r#"<w:t>Mixed</w:t></w:r></w:p>"#,
    );
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "smallCaps is modeled, no reason: {composed:?}"
    );
    assert_eq!(
        line_runs(&composed),
        vec![(ids("M"), 11.0), (ids("IXED"), 8.8)]
    );
}

#[test]
fn style_small_caps_uppercases_through_the_chain() {
    let dir = TempDir::new("smcp-style");
    let body = concat!(
        r#"<w:p><w:r><w:rPr><w:rStyle w:val="Whisper"/></w:rPr>"#,
        r#"<w:t>quiet</w:t></w:r></w:p>"#,
    );
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the style smallCaps is modeled: {composed:?}"
    );
    // "quiet" has no originally-uppercase letter: one reduced chunk.
    assert_eq!(line_runs(&composed), vec![(ids("QUIET"), 8.8)]);
}

#[test]
fn small_caps_off_keeps_the_text() {
    let dir = TempDir::new("smcp-off");
    let body = concat!(
        r#"<w:p><w:r><w:rPr><w:smallCaps w:val="0"/></w:rPr>"#,
        r#"<w:t>Mixed</w:t></w:r></w:p>"#,
    );
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the off value is modeled too: {composed:?}"
    );
    assert_eq!(line_runs(&composed), vec![(ids("Mixed"), 11.0)]);
}

/// The baselines of the first page's text lines, top to bottom (twips).
fn first_page_baselines(composed: &engine::Composed) -> Vec<i32> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn small_caps_line_pitch_follows_the_declared_body_not_the_reduced_segment() {
    // Law L-SMALLCAPS-PITCH (L5-220 diagnosis, probe2 2026-12-20): in
    // a double-spaced paragraph (auto 480) whose lines carry only
    // small-caps runs, LibreOffice keeps the pitch of the DECLARED
    // body (12 pt x 2.3 = 27.6 pt = 552 tw), while the reduced 9.6 pt
    // segments used to pull the line box down to 22.1 pt. The body
    // size is the one the pitch reads.
    let dir = TempDir::new("smcp-pitch");
    let text = "variation in evolutionary rates estimated by different models fit to data simulated while varying relative optima and relative rates parameters variation in evolutionary rates estimated by different models fit to data simulated while varying relative optima and relative rates parameters";
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:line="480" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:smallCaps/><w:sz w:val="24"/></w:rPr>"#,
            r#"<w:t>{}</w:t></w:r></w:p>"#,
        ),
        text
    );
    let composed = compose(&dir, &body);
    let baselines = first_page_baselines(&composed);
    assert!(baselines.len() >= 3, "the title wraps: {baselines:?}");
    let plain_body = format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:line="480" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:sz w:val="24"/></w:rPr>"#,
            r#"<w:t>{}</w:t></w:r></w:p>"#,
        ),
        text
    );
    let plain = first_page_baselines(&compose(&TempDir::new("smcp-pitch-plain"), &plain_body));
    assert_eq!(
        baselines[1] - baselines[0],
        plain[1] - plain[0],
        "the small-caps pitch equals the 12 pt plain body pitch: {baselines:?} vs {plain:?}"
    );
}

#[test]
fn an_explicit_reduced_run_without_small_caps_still_pulls_the_pitch_down() {
    // Discriminant of L-SMALLCAPS-PITCH: a run declared at 9.5 pt
    // with NO small-caps keeps its own size in the pitch (LibreOffice
    // measures the same drop on this control), so the small-caps
    // exemption is what the previous test pins, not a general rule.
    let dir = TempDir::new("smcp-pitch-ctrl");
    let text = "variation in evolutionary rates estimated by different models fit to data simulated while varying relative optima and relative rates parameters variation in evolutionary rates estimated by different models fit to data simulated while varying relative optima and relative rates parameters";
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:line="480" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:sz w:val="19"/></w:rPr>"#,
            r#"<w:t>{}</w:t></w:r></w:p>"#,
        ),
        text
    );
    let composed = compose(&dir, &body);
    let baselines = first_page_baselines(&composed);
    assert!(baselines.len() >= 3, "the control wraps: {baselines:?}");
    assert!(
        baselines[1] - baselines[0] < 552,
        "the explicit 9.5 pt run keeps its own pitch: {baselines:?}"
    );
}


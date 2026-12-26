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

//! L1 tests of the OMML math line box end to end (task T27b, the
//! composition half of R-16; ratifica differita alla revisione di
//! serie T27). Laws under test, all from `GIT\docs\regole\R-16-omml.md`
//! with the errate of the passo 0:
//!
//! - L2: the math size is 12.00 pt, fixed;
//! - L8 (T27c errata, the sci-10 page-5 streams; second errata from
//!   the probe2 golden measurement, TMP\t27\t27c\loprobe2): the line
//!   box is the union of EVERY row's flat-equivalent hhea box taken
//!   at that row's own baseline and size - the den row extends to
//!   `den_baseline + desc x S_den`, the num and script rows to
//!   `row_baseline + asc x S_row`, the ink union and the main-baseline
//!   hhea pavement (asc 1825/2048 em, desc 443/2048 em) still floor
//!   it - with NO pad: the single-rule departure of the probe
//!   measures the flat descent at exactly `desc x 12` (2.596 pt,
//!   2.598 measured) and every clean transition closes within one
//!   twip. The line blends with the pilcrow like an image line
//!   (`ascent = max(pilcrow 176, box)`, `descent = max(pilcrow 44,
//!   box D)`) EXCEPT the paragraph's line rule keeps its boundary
//!   extra: the math line carries the pilcrow's `single_tw`, so a
//!   276-auto paragraph adds `trunc(0.15 x single)` at the boundary
//!   exactly like a text line (the probe measures 1.90 pt on
//!   Cambria 11 - the sci-10 departures were 0.90 pt short). The
//!   ink-only reading of T27b is falsified by the golden pitch
//!   between the two formula paragraphs (35.209 pt measured; the
//!   row-hhea law predicts 35.228, the ink reading 31.04 -
//!   TMP\t27\t27c\sci10-mcp-baselines.txt);
//! - the probe faces carry the L1 map with every glyph coordinate a
//!   multiple of 128 units, so each em x size lands on an integer
//!   twip at 12 and 7.2 pt and the expectations below are exact.
//!
//! Expected baselines (first line = 720 + round_twips(ascent)):
//!
//! - flat zone `x`: ascent = 10.693359375 = 213.87 tw -> **934**
//!   (at RED the zone composes the pilcrow-only line, baseline 896);
//! - fraction: the num row tops at its hhea flat box, 6.835303125 +
//!   10.693359375 = 17.5286625 -> 350.57 tw -> **1071**;
//! - superscript `c²`: the `2` at 7.2 pt on baseline -6.0 tops at
//!   its hhea flat box 6.0 + 6.416015625 = 12.416015625 -> 248.32
//!   tw -> **968**;
//! - two flat math paragraphs (spacing 0 after, no line rule): pitch
//!   = round(D 51.91 + A 213.87) = 266 -> second baseline **1200**;
//! - fraction then flat (T27c): the den row sinks the descent to its
//!   hhea flat box 8.253759375 + 2.595703125 = 10.8494625 ->
//!   pitch = round(D 216.99 + A 213.87) = 431 -> second baseline
//!   **1502** (the measured sci-10 defect: the den row's hhea room);
//! - two flat math paragraphs under a 276-auto rule: the boundary
//!   extra of the departing math line is `trunc(0.15 x 220) = 33`
//!   tw (the pilcrow single, Probe 11 pt) -> pitch 266 + 33 = 299
//!   -> second baseline **1233** (the sci-10 departures: the rule
//!   extra was missing entirely).
//!
//! RED stage: runtime - only the existing `Composed` surface is
//! touched (baselines and the decision); the math geometry itself
//! lands with the I-07 amendment in `omml_box.rs`.
//!
//! T27c law (the render discharge): a zone that composes in the
//! body flow renders - its atoms and bars draw - so the honest
//! `Math` reason of T27a discharges; the out-of-perimeter construct
//! reasons stay (the zone renders only its modeled part), and a
//! zone without the math faces keeps both the pilcrow line and the
//! reason (the guard probe).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing (the omml_walk
/// shape - no line rule, so a math boundary carries no extra).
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

/// One paragraph of raw run-level XML.
fn paragraph(content: &str) -> String {
    format!("<w:p>{content}</w:p>")
}

/// The flat zone of the L1 map probes: one italic letter.
const ZONE_FLAT: &str = "<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath>";

/// The merge probes: consecutive letters, then consecutive digits
/// (L7 regime a - one run each, advance walks without gap).
const ZONE_LETTERS: &str = "<m:oMath><m:r><m:t>ab</m:t></m:r></m:oMath>";
const ZONE_DIGITS: &str = "<m:oMath><m:r><m:t>22</m:t></m:r></m:oMath>";

/// The sci-10 fraction shape plus a trailing `+a` (the fraction as
/// an atom: the next pen is its bar end plus G).
const ZONE_FRACTION: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:r><m:t>x=</m:t></m:r>"#,
    r#"<m:f>"#,
    r#"<m:num><m:r><m:t>-b&#177;&#8730;&#916;</m:t></m:r></m:num>"#,
    r#"<m:den><m:r><m:t>2a</m:t></m:r></m:den>"#,
    r#"</m:f>"#,
    r#"<m:r><m:t>+a</m:t></m:r>"#,
    r#"</m:oMath>"#,
);

/// One superscript structure: base `c`, script `2` at 0.60 x 12.
const ZONE_SUP: &str = concat!(
    r#"<m:oMath>"#,
    r#"<m:sSup>"#,
    r#"<m:e><m:r><m:t>c</m:t></m:r></m:e>"#,
    r#"<m:sup><m:r><m:t>2</m:t></m:r></m:sup>"#,
    r#"</m:sSup>"#,
    r#"</m:oMath>"#,
);

/// Writes the fixture faces: the two Liberation Serif probes of the
/// L1 map (italic and regular) plus the paragraph's Probe face.
#[track_caller]
fn math_dir(dir: &TempDir) {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
}

/// Composes a document with the given extra body XML. `math_faces`
/// selects whether the Liberation probes sit next to Probe.ttf (the
/// guard probe denies them).
fn compose(dir: &TempDir, body: &str, math_faces: bool) -> engine::Composed {
    if math_faces {
        math_dir(dir);
    } else {
        dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    }
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The baselines of one page's lines, in twips.
#[track_caller]
fn baselines(composed: &engine::Composed, page: usize) -> Vec<i32> {
    composed.document.pages[page]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

/// The decision reasons as "Debug-of-feature@location" strings.
#[track_caller]
fn reasons(composed: &engine::Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

#[test]
fn flat_zone_sits_on_the_pavement_box() {
    let dir = TempDir::new("omml-line-flat");
    let composed = compose(&dir, &paragraph(ZONE_FLAT), true);
    assert_eq!(composed.document.pages.len(), 1, "one page");
    assert_eq!(baselines(&composed, 0), vec![935]);
}

#[test]
fn fraction_zone_grows_the_box_upward() {
    let dir = TempDir::new("omml-line-fraction");
    let composed = compose(&dir, &paragraph(ZONE_FRACTION), true);
    assert_eq!(baselines(&composed, 0), vec![1072]);
}

#[test]
fn superscript_zone_grows_the_box_upward() {
    let dir = TempDir::new("omml-line-sup");
    let composed = compose(&dir, &paragraph(ZONE_SUP), true);
    assert_eq!(baselines(&composed, 0), vec![969]);
}

#[test]
fn two_math_paragraphs_pitch_on_the_box_metrics() {
    let dir = TempDir::new("omml-line-pitch");
    let body = format!("{}{}", paragraph(ZONE_LETTERS), paragraph(ZONE_DIGITS));
    let composed = compose(&dir, &body, true);
    assert_eq!(baselines(&composed, 0), vec![935, 1203]);
}

#[test]
fn fraction_paragraph_pitches_on_the_den_row_hhea_box() {
    let dir = TempDir::new("omml-line-fraction-pitch");
    let body = format!("{}{}", paragraph(ZONE_FRACTION), paragraph(ZONE_FLAT));
    let composed = compose(&dir, &body, true);
    // T27c errata (the sci-10 page-5 defect): the descent of a
    // fraction line is the den row's hhea flat box, not the den ink
    // - `10.8494625` against the flat ascent `10.693359375`, pitch
    // 431 tw.
    assert_eq!(baselines(&composed, 0), vec![1072, 1505]);
}

#[test]
fn math_boundary_carries_the_paragraph_rule_extra() {
    let dir = TempDir::new("omml-line-rule-extra");
    // The second errata of L8 (probe2): the math line keeps the
    // paragraph's line rule at the boundary - a 276-auto rule adds
    // `trunc(0.15 x single)` exactly like a text line, measured
    // 1.90 pt on the sci-10 golden (the departures were 0.90 pt
    // short with the extra missing).
    let rule = r#"<w:pPr><w:spacing w:line="276" w:lineRule="auto"/></w:pPr>"#;
    let body = format!(
        "<w:p>{}{}</w:p><w:p>{}{}</w:p>",
        rule, ZONE_LETTERS, rule, ZONE_DIGITS
    );
    let composed = compose(&dir, &body, true);
    assert_eq!(baselines(&composed, 0), vec![935, 1236]);
}

#[test]
fn zone_without_math_faces_keeps_the_pilcrow_line() {
    let dir = TempDir::new("omml-line-guard");
    let composed = compose(&dir, &paragraph(ZONE_FRACTION), false);
    // The guard: the store resolves no Liberation face, so the zone
    // does not compose and the pilcrow line of T27a stays.
    assert_eq!(baselines(&composed, 0), vec![896]);
    assert_eq!(
        reasons(&composed),
        vec!["Math(\"m:oMath\")@body[0]".to_owned()]
    );
}

#[test]
fn composed_zone_renders_and_discharges_the_math_reason() {
    let dir = TempDir::new("omml-line-reason");
    let composed = compose(&dir, &paragraph(ZONE_FRACTION), true);
    // T27c: the zone composes its box and the renderer draws the
    // atoms and bars - the honest `Math` reason of T27a discharges
    // (the census gate: sci-10 leaves the fallback statistic).
    assert_eq!(reasons(&composed), Vec::<String>::new());
}

#[test]
fn unsupported_constructs_keep_their_reason_when_the_zone_renders() {
    let dir = TempDir::new("omml-line-unsupported");
    let zone = concat!(
        r#"<m:oMath>"#,
        r#"<m:r><m:t>a</m:t></m:r>"#,
        r#"<m:bar><m:e><m:r><m:t>n</m:t></m:r></m:e></m:bar>"#,
        r#"</m:oMath>"#,
    );
    let composed = compose(&dir, &paragraph(zone), true);
    // The zone renders its in-perimeter part, but the bar is out
    // of the perimeter (Q1 - DOCX-NEW causa 17 moved m:rad IN):
    // the construct reason stays while the zone reason discharges
    // with the render.
    assert_eq!(
        reasons(&composed),
        vec!["Math(\"m:bar\")@body[0]".to_owned()]
    );
}

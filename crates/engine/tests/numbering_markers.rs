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

//! L1 tests of the numbering markers and counters (task T16c, rule
//! R-05 amendment "ratifica differita", interface I-08 amendment):
//! a paragraph whose numId is defined in `word/numbering.xml` and
//! whose level counts in the decimal format renders its marker -
//! the `w:lvlText` with every `%N` replaced by the counter of level
//! N-1 - as a real text run on the FIRST line of the paragraph, at
//! `x0 - hanging` (the hanging zone of the level, golden law L1,
//! `TMP\t16\passo0\word-level-report.txt`), shaped with the font of
//! the paragraph's default run (the pilcrow pattern). Counters are
//! per numId, one per level; a `startOverride` seeds the first use;
//! a shallower paragraph resets the deeper levels (golden law L2).
//! A level that does not count in decimal - a bullet, any other
//! `w:numFmt` - renders no marker and reports an honest
//! `Feature::Other` fallback reason; a dangling numId stays at the
//! T12f behavior (no marker, no reason, suppressed indent).
//!
//! Probe face at 11 pt: A = 176 twips, first baseline 896; the
//! section margin is 720 twips, so a level-0 paragraph (left 720)
//! boxes at x0 = 1440 and its marker (hanging 720) sits at 720.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The marker face: the probe plus the digits and the period, so a
/// marker text ("1.", "2." ...) shapes on the fixture itself.
fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
}

/// The fixture numbering: abstractNum 9 counts in decimal on two
/// levels (left 720/1440, hanging 720, "%N." markers), numId 11 is
/// the restart instance (startOverride 5 on level 0), abstractNum 8
/// is a bullet, numId 999 is nowhere to be found (dangling).
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="9">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%2."/>"#,
            r#"<w:pPr><w:ind w:left="1440" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="8">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="o"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="10"><w:abstractNumId w:val="9"/></w:num>"#,
            r#"<w:num w:numId="11"><w:abstractNumId w:val="9"/>"#,
            r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/></w:lvlOverride>"#,
            r#"</w:num>"#,
            r#"<w:num w:numId="12"><w:abstractNumId w:val="8"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt (the marker font, pilcrow pattern) and zero the
/// paragraph spacing, so the baselines stay at the pure line step.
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

/// One numbered paragraph with a probe run at 11 pt.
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

/// Composes `body` with the fixture face, styles and numbering.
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

#[test]
fn decimal_marker_sits_in_the_hanging_zone() {
    // Golden law L1: the marker is real text on the first line, at
    // x0 - hanging; the content stays at x0 (the level left). Level
    // 0 boxes at 1440 (margin 720 + left 720), the marker at 722
    // (the T22g +2 bias applies to the marker origin too).
    let dir = TempDir::new("marker-geometry");
    let composed = compose(&dir, numbered(10, 0, "Alpha beta"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2);
    let (marker, text) = (&line.runs[0], &line.runs[1]);
    assert_eq!(marker.x_tw.get(), 722);
    assert_eq!(marker.size_pt, 11.0);
    assert_eq!(marker.font, text.font);
    let one = glyph_id(&marker_face(), '1').expect("the face maps '1'");
    let period = glyph_id(&marker_face(), '.').expect("the face maps '.'");
    assert_eq!(first_run_ids(line), vec![one, period]);
    assert_eq!(text.x_tw.get(), 1442);
}

#[test]
fn marker_follows_the_level_of_the_paragraph() {
    // Level 1: left 1440, hanging 720 - the box starts at 2160 and
    // the marker at 1442 (T22g bias). The marker is the level-1
    // counter ("%2."), which starts at 1 like every fresh level.
    let dir = TempDir::new("marker-level");
    let composed = compose(&dir, numbered(10, 1, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2);
    assert_eq!(line.runs[0].x_tw.get(), 1442);
    assert_eq!(line.runs[1].x_tw.get(), 2162);
}

#[test]
fn counters_advance_per_paragraph() {
    // Three level-0 paragraphs of numId 10: "1.", "2.", "3.".
    let dir = TempDir::new("marker-counters");
    let body = numbered(10, 0, "Alpha") + &numbered(10, 0, "Beta") + &numbered(10, 0, "Gamma");
    let composed = compose(&dir, body);
    let face = marker_face();
    let period = glyph_id(&face, '.').expect("the face maps '.'");
    let expected: Vec<Vec<u16>> = ['1', '2', '3']
        .iter()
        .map(|digit| {
            vec![
                glyph_id(&face, *digit).expect("the face maps the digit"),
                period,
            ]
        })
        .collect();
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3);
    for (line, expected) in lines.iter().zip(expected) {
        assert_eq!(first_run_ids(line), expected);
    }
}

#[test]
fn counters_are_independent_per_numid_and_start_override_applies() {
    // Two paragraphs of numId 10 ("1.", "2."), then numId 11 - a
    // distinct instance of the same abstract with startOverride 5:
    // its level-0 counter starts at 5, numId 10 untouched.
    let dir = TempDir::new("marker-restart");
    let body = numbered(10, 0, "Alpha") + &numbered(10, 0, "Beta") + &numbered(11, 0, "Gamma");
    let composed = compose(&dir, body);
    let face = marker_face();
    let period = glyph_id(&face, '.').expect("the face maps '.'");
    let expected: Vec<Vec<u16>> = ['1', '2', '5']
        .iter()
        .map(|digit| {
            vec![
                glyph_id(&face, *digit).expect("the face maps the digit"),
                period,
            ]
        })
        .collect();
    let lines = &composed.document.pages[0].lines;
    for (line, expected) in lines.iter().zip(expected) {
        assert_eq!(first_run_ids(line), expected);
    }
}

#[test]
fn shallow_paragraph_resets_the_deeper_counters() {
    // Golden law L2: level 0, level 1, level 0, level 1 -> "1.",
    // "1.", "2.", "1." - the third paragraph proves the level-0
    // counter kept counting, the fourth that the level-1 counter
    // was reset by the shallower paragraph in between.
    let dir = TempDir::new("marker-reset");
    let body = numbered(10, 0, "Alpha")
        + &numbered(10, 1, "Beta")
        + &numbered(10, 0, "Gamma")
        + &numbered(10, 1, "Delta");
    let composed = compose(&dir, body);
    let face = marker_face();
    let period = glyph_id(&face, '.').expect("the face maps '.'");
    let expected: Vec<Vec<u16>> = ['1', '1', '2', '1']
        .iter()
        .map(|digit| {
            vec![
                glyph_id(&face, *digit).expect("the face maps the digit"),
                period,
            ]
        })
        .collect();
    let lines = &composed.document.pages[0].lines;
    for (line, expected) in lines.iter().zip(expected) {
        assert_eq!(first_run_ids(line), expected);
    }
}

#[test]
fn bullet_level_reports_feature_other_without_marker() {
    // A bullet level does not count: no marker renders and the
    // decision carries one honest Feature::Other reason naming the
    // bullet format. The level geometry still applies (T16b): the
    // text boxes at 1442 (T22g bias) with a single run.
    let dir = TempDir::new("marker-bullet");
    let composed = compose(&dir, numbered(12, 0, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 1);
    assert_eq!(line.runs[0].x_tw.get(), 1442);
    match &composed.decision {
        FallbackDecision::Fallback(reasons) => {
            assert_eq!(reasons.len(), 1);
            let feature = format!("{:?}", reasons[0].feature).to_lowercase();
            assert!(
                feature.contains("bullet"),
                "the reason names the bullet, got {feature}"
            );
        }
        FallbackDecision::Convert => panic!("a bullet level must report a fallback reason"),
    }
}

#[test]
fn wrapped_lines_carry_no_marker() {
    // The marker belongs to the first line only: a paragraph long
    // enough to wrap keeps its marker on line 0 and places line 1
    // at the box left, one run, no marker.
    let dir = TempDir::new("marker-wrap");
    let text = "alpha ".repeat(30);
    let composed = compose(&dir, numbered(10, 0, text.trim_end()));
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].runs.len(), 2);
    assert_eq!(lines[0].runs[0].x_tw.get(), 722);
    assert_eq!(lines[1].runs.len(), 1);
    assert_eq!(lines[1].runs[0].x_tw.get(), 1442);
}

#[test]
fn dangling_numid_renders_no_marker() {
    // numId 999 is defined nowhere: the T12f suppression applies
    // (indent gone, the text boxes at the margin) and no marker, no
    // fallback reason comes from the numbering.
    let dir = TempDir::new("marker-dangling");
    let composed = compose(&dir, numbered(999, 0, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 1);
    assert_eq!(line.runs[0].x_tw.get(), 722);
    assert_eq!(composed.decision, FallbackDecision::Convert);
}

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
//! A level whose format does not count - a bullet renders its
//! literal lvlText (T28i), any other `w:numFmt` (none, ordinal,
//! decimalZero, ...) renders no marker and reports an honest
//! `Feature::Other` fallback reason; a dangling numId stays at the
//! T12f behavior (no marker, no reason, suppressed indent). The
//! letter and roman formats count since causa 4 (L-LETTERMARK):
//! their coverage lives in letter_markers.rs.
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

/// The dedicated marker face of the level rPr (T28i law B2): a
/// distinct family carrying the literal bullet glyph.
fn level_face() -> FaceSpec {
    let mut face = FaceSpec {
        family: "MarkerFace".to_string(),
        ..FaceSpec::probe()
    };
    face = face.with_glyph('o', 500);
    face.with_glyph('\u{2022}', 400)
}

/// The fixture numbering: abstractNum 9 counts in decimal on two
/// levels (left 720/1440, hanging 720, "%N." markers), numId 11 is
/// the restart instance (startOverride 5 on level 0), abstractNum 8
/// is a bullet, numId 999 is nowhere to be found (dangling).
/// Causa 4 (L-LETTERMARK) re-pin: abstractNum 7 counts in `ordinal`
/// - a raw format that stays non-counting (the T28i fixture carried
/// lowerLetter here, which now counts, see letter_markers.rs) -
/// abstractNum 6 is the DDS1-shaped bullet (a literal marker with
/// the level's rPr font and size).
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
            r#"<w:abstractNum w:abstractNumId="7">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="ordinal"/>"#,
            r#"<w:lvlText w:val="%1)"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="6">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="•"/>"#,
            r#"<w:lvlJc w:val="left"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"<w:rPr><w:rFonts w:ascii="MarkerFace" w:hAnsi="MarkerFace"/>"#,
            r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="10"><w:abstractNumId w:val="9"/></w:num>"#,
            r#"<w:num w:numId="11"><w:abstractNumId w:val="9"/>"#,
            r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/></w:lvlOverride>"#,
            r#"</w:num>"#,
            r#"<w:num w:numId="12"><w:abstractNumId w:val="8"/></w:num>"#,
            r#"<w:num w:numId="13"><w:abstractNumId w:val="7"/></w:num>"#,
            r#"<w:num w:numId="14"><w:abstractNumId w:val="6"/></w:num>"#,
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

/// Composes `body` with the fixture faces, styles and numbering.
fn compose(dir: &TempDir, body: String) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&marker_face()));
    dir.write("Marker.ttf", &ttf(&level_face()));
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
fn bullet_level_renders_the_literal_marker() {
    // T28i laws B1/B4: a bullet level does not count but its
    // literal lvlText renders like a decimal marker - a real run
    // on the first line at x0 - hanging, riding the line baseline,
    // shaped on the paragraph default face (this level declares no
    // rPr, the ATT2 shape). The decision carries NO reason.
    let dir = TempDir::new("marker-bullet");
    let composed = compose(&dir, numbered(12, 0, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2);
    let (marker, text) = (&line.runs[0], &line.runs[1]);
    // Level 0 of abstract 8: left 720, hanging 360 - the box at
    // 1440, the marker at 1080 + the T22g bias.
    assert_eq!(marker.x_tw.get(), 1082);
    assert_eq!(text.x_tw.get(), 1442);
    assert_eq!(marker.size_pt, 11.0);
    assert_eq!(marker.font, text.font, "no rPr: the default face");
    let o = glyph_id(&marker_face(), 'o').expect("the face maps 'o'");
    assert_eq!(first_run_ids(line), vec![o]);
    assert!(
        matches!(composed.decision, FallbackDecision::Convert),
        "a bullet level is inside the vocabulary: {:?}",
        composed.decision
    );
}

#[test]
fn bullet_marker_reads_the_level_font_and_size() {
    // T28i laws B2/B3, the DDS1 shape: the level's rPr carries the
    // marker family and size - the marker run shapes on the
    // dedicated face at 9 pt while the text stays on the default
    // face at 11 pt.
    let dir = TempDir::new("marker-bullet-rpr");
    let composed = compose(&dir, numbered(14, 0, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2);
    let (marker, text) = (&line.runs[0], &line.runs[1]);
    assert_eq!(marker.x_tw.get(), 1082);
    assert_eq!(text.x_tw.get(), 1442);
    assert_eq!(marker.size_pt, 9.0, "the level sz 18 = 9 pt");
    assert_ne!(
        marker.font, text.font,
        "the level rFonts select the dedicated face"
    );
    let bullet = glyph_id(&level_face(), '\u{2022}').expect("the face maps the bullet");
    assert_eq!(first_run_ids(line), vec![bullet]);
}

#[test]
fn non_decimal_non_bullet_level_stays_honest() {
    // A level whose format does not count - here `ordinal` - keeps
    // the honest Feature::Other reason naming its format. Re-pin of
    // causa 4 (law L-LETTERMARK): the T28i fixture carried
    // lowerLetter here, which now COUNTS and renders "a)" - its
    // marker coverage moved to letter_markers.rs; the honest gate
    // itself is unchanged, pinned on a format that stays
    // non-counting. The level geometry still applies (T16b): the
    // text boxes at 1442 (T22g bias) with a single run.
    let dir = TempDir::new("marker-ordinal");
    let composed = compose(&dir, numbered(13, 0, "Alpha"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 1);
    assert_eq!(line.runs[0].x_tw.get(), 1442);
    match &composed.decision {
        FallbackDecision::Fallback(reasons) => {
            assert_eq!(reasons.len(), 1);
            let feature = format!("{:?}", reasons[0].feature).to_lowercase();
            assert!(
                feature.contains("ordinal"),
                "the reason names the format, got {feature}"
            );
        }
        FallbackDecision::Convert => panic!("an ordinal level must report a fallback reason"),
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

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

//! L1 tests of the numbering tab target under a DIRECT first-line
//! spec (law L-NUMTAB-LEVEL, G3 errata of L-NUMTAB - the verbale
//! `TMP\g3\l4090-bisect\verbale.md` par. 6.2 and the re-measured
//! matrix `TMP\g3\numtab-level\`): a numbered paragraph whose direct
//! `w:ind` declares `w:hanging` (the presence alone - the spec VALUE
//! is inert, `w:firstLine` rides the grid law unchanged) LOSES the
//! implicit-stop tolerance of L-NUMTAB:
//!
//! - the marker's pen end still BEFORE `left` keeps the text at
//!   `left` (L4-084 p2: direct 567/567, pen 145 < 567 -> text 567
//!   with the level left at 720 - LO does NOT jump to the level);
//! - the pen end PAST `left` lands the text on the FIRST STOP of
//!   the default grid `k * defaultTabStop` (L4-090: direct 0/2, pen
//!   163 past left 0 -> 720; L4-089: the level left is 786 and the
//!   text still sits at the GRID 720 - the level left is NOT a stop,
//!   the verbale's `max(left, LL)` reading is refuted by both
//!   goldens).
//!
//! A spec-less paragraph keeps the L-NUMTAB tolerance (the ai-06
//! window, golden `hanging_window`), a paragraph without `w:ind`
//! keeps the level geometry (L4-164/V1b), a direct `left` above the
//! level with a fitting marker keeps `left` (the max shape).
//!
//! RED stage: today the direct-spec paragraph rides the tolerance
//! branch - the text stays at `left` 0 while the marker overlaps it
//! (the L4-090 overlap class, 5 G3 documents).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The probe face plus digits and period at 500/250 units (11 pt at
/// 1000 upem: 500 units = 110 tw, 250 = 55 tw - the decimal marker
/// "1." advances 165 tw).
fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
}

/// The fixture numbering of the L-NUMTAB-LEVEL matrix. Marker "1." =
/// 165 tw at 11 pt.
///
/// * abstract 50: the L4-090 carrier level (left 720, hanging 360).
/// * abstract 51: the L4-089 pin level (left 786 - NOT a grid
///   multiple at dts 720: the target must be the grid, never 786).
/// * abstract 52: the L4-084 shape level (left 720, hanging 360).
/// * abstract 53: the no-ind pin level (left 720, hanging 360).
/// * abstract 54: the max-pin level (left 360, hanging 360 - the
///   paragraph's own left sits above it).
/// * abstract 55: the spec-less pin level (left 720, hanging 360).
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="50">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="51">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="786" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="52">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="53">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="54">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="55">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="50"><w:abstractNumId w:val="50"/></w:num>"#,
            r#"<w:num w:numId="51"><w:abstractNumId w:val="51"/></w:num>"#,
            r#"<w:num w:numId="52"><w:abstractNumId w:val="52"/></w:num>"#,
            r#"<w:num w:numId="53"><w:abstractNumId w:val="53"/></w:num>"#,
            r#"<w:num w:numId="54"><w:abstractNumId w:val="54"/></w:num>"#,
            r#"<w:num w:numId="55"><w:abstractNumId w:val="55"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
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

/// One numbered paragraph with the caller's direct `w:ind` (or none).
fn numbered(num_id: u32, ind: Option<&str>, text: &str) -> String {
    let ind = ind.map(|xml| xml.to_string()).unwrap_or_default();
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="{}"/></w:numPr>{}"#,
            r#"</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        num_id, ind, text,
    )
}

/// `word/settings.xml` declaring the given defaultTabStop (the
/// damage-class docs declare 720).
fn settings_dts(dts: u32) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:settings xmlns:w="{}"><w:defaultTabStop w:val="{}"/></w:settings>"#,
        ),
        support::W_NS,
        dts,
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
                .with_numbering(&numbering())
                .with_settings(&settings_dts(720)),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The (marker x, first text x) of the paragraph's first line, in
/// absolute page twips (A4, margins 720: the filo sits at 720, the
/// emission adds the T22g bias +2).
fn first_line_geometry(composed: &engine::Composed) -> (i32, i32) {
    let line = &composed.document.pages[0].lines[0];
    assert!(
        line.runs.len() >= 2,
        "marker + text runs expected: {:?}",
        line.runs.len()
    );
    (line.runs[0].x_tw.get(), line.runs[1].x_tw.get())
}

#[test]
fn direct_hanging_targets_the_grid_when_the_pen_passes_left() {
    // Law L-NUMTAB-LEVEL (the L4-090 carrier, matrix V0): a direct
    // `w:ind w:left="0" w:hanging="2"` over the 720/360 level - the
    // marker "1." renders at 0 - 2 = -2 past the filo (MARKPOS), its
    // pen end 163 passes `left` 0, so the text lands on the FIRST
    // GRID STOP (k=1 at dts 720): 720 + 720 + 2 = 1442 - NOT at
    // `left` (722, today: the marker's ink overlaps the text, the
    // golden keeps "1) TITOLO" apart with the text at 121.15 pt).
    let dir = TempDir::new("numtab-level-grid");
    let composed = compose(
        &dir,
        numbered(
            50,
            Some(r#"<w:ind w:left="0" w:hanging="2"/>"#),
            "alpha",
        ),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the fixture converts: {composed:?}"
    );
    assert_eq!(first_line_geometry(&composed), (720, 1442));
}

#[test]
fn the_target_is_the_grid_not_the_level_left() {
    // Law L-NUMTAB-LEVEL (the L4-089 golden): the same carrier shape
    // over a level whose left is 786 - NOT a grid multiple at
    // dts 720. The measured golden puts the text at the GRID 720
    // (121.15 pt on the 85.05 margin), never at 786: the level left
    // is not a stop, and the verbale's `max(left, LL)` reading would
    // land at 1508 here. Pen end 163 past `left` 0 -> 1442.
    let dir = TempDir::new("numtab-level-notll");
    let composed = compose(
        &dir,
        numbered(
            51,
            Some(r#"<w:ind w:left="0" w:hanging="2"/>"#),
            "alpha",
        ),
    );
    assert_eq!(first_line_geometry(&composed), (720, 1442));
}

#[test]
fn direct_hanging_keeps_left_when_the_marker_fits() {
    // Law L-NUMTAB-LEVEL (the L4-084 p2 carrier): a direct
    // `w:ind w:left="567" w:hanging="567"` over the 720/360 level -
    // the marker renders at 567 - 567 = 0 (MARKPOS), its pen end 165
    // stays BEFORE `left` 567, so the text keeps the implicit stop:
    // 720 + 567 + 2 = 1289 (LO draws 'remind' at 85.15 pt on the
    // 56.80 margin - NOT at the level left 720).
    let dir = TempDir::new("numtab-level-fit");
    let composed = compose(
        &dir,
        numbered(
            52,
            Some(r#"<w:ind w:left="567" w:hanging="567"/>"#),
            "alpha",
        ),
    );
    assert_eq!(first_line_geometry(&composed), (722, 1289));
}

#[test]
fn no_ind_keeps_the_level_geometry() {
    // The pin (L4-164/V1b, the corpus law): a numbered paragraph
    // without `w:ind` keeps the level geometry - the marker at
    // 720 - 360 = 360 past the filo, its pen end 525 before the
    // first grid stop past `left` 720 (1440), the text at the level
    // left: 720 + 720 + 2 = 1442.
    let dir = TempDir::new("numtab-level-noind");
    let composed = compose(&dir, numbered(53, None, "alpha"));
    assert_eq!(first_line_geometry(&composed), (1082, 1442));
}

#[test]
fn left_above_the_level_keeps_left() {
    // The max pin (the brief's law reading): a direct
    // `w:ind w:left="720" w:hanging="567"` over a 360-left level -
    // the paragraph's left sits ABOVE the level's and the marker
    // (pen end 318) fits before it, so the text stays at the
    // PARAGRAPH's left: 720 + 720 + 2 = 1442 (never pulled back to
    // the level's 360).
    let dir = TempDir::new("numtab-level-max");
    let composed = compose(
        &dir,
        numbered(
            54,
            Some(r#"<w:ind w:left="720" w:hanging="567"/>"#),
            "alpha",
        ),
    );
    assert_eq!(first_line_geometry(&composed), (875, 1442));
}

#[test]
fn left_only_without_spec_keeps_the_tolerance() {
    // The pin (matrix V2/V9): a direct `w:ind w:left="0"` with NO
    // first-line spec keeps the L-NUMTAB tolerance branch - the
    // marker reads the LEVEL hanging (0 - 360 = -360), its pen end
    // -195 stays inside the first grid cell past `left` 0, the text
    // keeps `left`: 720 + 0 + 2 = 722 (the golden V2: text 85.05).
    let dir = TempDir::new("numtab-level-nospec");
    let composed = compose(
        &dir,
        numbered(55, Some(r#"<w:ind w:left="0"/>"#), "alpha"),
    );
    assert_eq!(first_line_geometry(&composed), (362, 722));
}

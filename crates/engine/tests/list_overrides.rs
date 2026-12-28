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

//! L1 tests of the list override laws (DOCX-NEW campaign, causa 9
//! LISTE-OVERRIDE): the numbering counter lives on the ABSTRACT, not
//! the numId - numIds sharing one abstractNum share it per level
//! (`w:startOverride` resets the shared counter at its numId's first
//! use, measured on the LO probe `probe_c9_lo.py` G1: 1,2,5,6,7,8);
//! a `w:lvlOverride > w:lvl` replaces the level integrally for the
//! numId carrying it (format + geometry + start - the golden L2-16
//! renders the num 22 override upperLetter "B","C" from the shared
//! counter while num 19 keeps decimal); a `w:numFmt` of `custom`
//! counts in decimal (probe G2); `none` renders the lvlText literal
//! without the `%N` placeholders (probe G4: "%1." -> "."); a marker
//! whose pen passes the level filo does not overlap the text - the
//! text moves to the first 709 twip grid stop (1.25 cm, LO's metric
//! default tab) past the marker end, grid anchored at the polarized
//! marker origin (probe `probe_c9_overflow_param.py`: exact k*709
//! multiples, k = 1, 3, 6; the golden L2-14 "NEW-1-FORMAT" row
//! confirms, 3 tw metric quantization declared).
//!
//! RED stage: today the counters are per numId (no sharing), the
//! lvlOverride children are ignored (num 22 renders decimal, the base
//! geometry), `custom` and `none` keep the honest reason, and a wide
//! marker overlaps the text at the filo.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The probe face plus digits, period, dash and the wide-marker
/// letters at 1000 units (11 pt at 1000 upem: one glyph = 220 tw).
fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face = face.with_glyph('.', 250);
    for wide in "WIDE-BOX".chars() {
        face = face.with_glyph(wide, 1000);
    }
    face.with_glyph('-', 1000)
}

/// The fixture numbering of the causa 9 laws: abstract 30 counts
/// decimal (left 720, hanging 720); num 30/31/32 point at it (31
/// carries a startOverride 5, 32 is plain); num 33 carries the
/// INTEGRAL level override (upperLetter, left 1080 hanging 360);
/// abstract 34 counts `custom`; abstract 35 is `none`; abstract 36
/// carries the wide literal marker "WIDE-%1-BOX" (left 360, hanging
/// 360 - the filo sits 360 tw past the origin).
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
            r#"<w:abstractNum w:abstractNumId="30">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="34">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="custom"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="35">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="none"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="36">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="WIDE-%1-BOX"/>"#,
            r#"<w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="37">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/>"#,
            r#"<mc:AlternateContent><mc:Choice Requires="w14">"#,
            r#"<w:numFmt w:val="custom" w:format="a, b, c"/></mc:Choice>"#,
            r#"<mc:Fallback><w:numFmt w:val="decimal"/></mc:Fallback>"#,
            r#"</mc:AlternateContent>"#,
            r#"<w:lvlText w:val="%1."/><w:lvlJc w:val="left"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="38">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="2000" w:hanging="2000"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1.%2."/>"#,
            r#"<w:pPr><w:ind w:left="2000" w:hanging="2000"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="2"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1.%2.%3."/>"#,
            r#"<w:pPr><w:ind w:left="2000" w:hanging="2000"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="40">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="2000" w:hanging="2000"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="-"/>"#,
            r#"<w:pPr><w:ind w:left="2000" w:hanging="2000"/></w:pPr></w:lvl>"#,
            r#"<w:lvl w:ilvl="2"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1.%2.%3."/>"#,
            r#"<w:pPr><w:ind w:left="2000" w:hanging="2000"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="30"><w:abstractNumId w:val="30"/></w:num>"#,
            r#"<w:num w:numId="38"><w:abstractNumId w:val="38"/></w:num>"#,
            r#"<w:num w:numId="39"><w:abstractNumId w:val="38"/>"#,
            r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="4"/></w:lvlOverride>"#,
            r#"<w:lvlOverride w:ilvl="1"><w:startOverride w:val="6"/></w:lvlOverride>"#,
            r#"</w:num>"#,
            r#"<w:num w:numId="40"><w:abstractNumId w:val="40"/></w:num>"#,
            r#"<w:num w:numId="31"><w:abstractNumId w:val="30"/>"#,
            r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="5"/></w:lvlOverride>"#,
            r#"</w:num>"#,
            r#"<w:num w:numId="32"><w:abstractNumId w:val="30"/></w:num>"#,
            r#"<w:num w:numId="33"><w:abstractNumId w:val="30"/>"#,
            r#"<w:lvlOverride w:ilvl="0"><w:lvl w:ilvl="0">"#,
            r#"<w:start w:val="1"/><w:numFmt w:val="upperLetter"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="1080" w:hanging="360"/></w:pPr>"#,
            r#"</w:lvl></w:lvlOverride>"#,
            r#"</w:num>"#,
            r#"<w:num w:numId="34"><w:abstractNumId w:val="34"/></w:num>"#,
            r#"<w:num w:numId="35"><w:abstractNumId w:val="35"/></w:num>"#,
            r#"<w:num w:numId="36"><w:abstractNumId w:val="36"/></w:num>"#,
            r#"<w:num w:numId="37"><w:abstractNumId w:val="37"/></w:num>"#,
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

/// The marker glyph ids of every line's first run, in order.
fn marker_lines(composed: &engine::Composed) -> Vec<Vec<u16>> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.runs[0].glyphs.iter().map(|glyph| glyph.id).collect())
        .collect()
}

fn ids(face: &FaceSpec, text: &str) -> Vec<u16> {
    text.chars()
        .map(|c| glyph_id(face, c).unwrap_or_else(|| panic!("maps {c:?}")))
        .collect()
}

#[test]
fn numids_of_one_abstract_share_the_counter() {
    // Law L-SHAREDCOUNTER (golden L2-16 + probe G1): the counter
    // lives on the abstract - num 30, 32 are distinct numIds of
    // abstract 30 and continue one sequence.
    let dir = TempDir::new("shared-counter");
    let body = numbered(30, "a")
        + &numbered(30, "b")
        + &numbered(32, "c")
        + &numbered(32, "d")
        + &numbered(30, "e");
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the fixture converts: {composed:?}"
    );
    let face = marker_face();
    assert_eq!(
        marker_lines(&composed),
        vec![
            ids(&face, "1."),
            ids(&face, "2."),
            ids(&face, "3."),
            ids(&face, "4."),
            ids(&face, "5."),
        ]
    );
}

#[test]
fn start_override_resets_the_shared_counter() {
    // Law L-SHAREDCOUNTER (probe G1: 1,2,5,6,7,8): num 31's
    // startOverride 5 RESETS the abstract's shared counter at its
    // first use - the plain num 32 after it continues from there.
    let dir = TempDir::new("start-override-reset");
    let body = numbered(30, "a")
        + &numbered(30, "b")
        + &numbered(31, "c")
        + &numbered(31, "d")
        + &numbered(32, "e");
    let composed = compose(&dir, body);
    let face = marker_face();
    assert_eq!(
        marker_lines(&composed),
        vec![
            ids(&face, "1."),
            ids(&face, "2."),
            ids(&face, "5."),
            ids(&face, "6."),
            ids(&face, "7."),
        ]
    );
}

#[test]
fn lvl_override_replaces_the_level_integrally() {
    // Law L-LVLOVERRIDE (golden L2-16): num 33's integral override
    // replaces level 0 for THAT numId only - upperLetter format and
    // its own geometry (left 1080, hanging 360: marker at 1442, text
    // at 1802) - while the counter stays the abstract's shared one
    // and the plain num 32 keeps the base level (decimal, 720/720).
    let dir = TempDir::new("lvl-override");
    let body = numbered(30, "a") + &numbered(33, "b") + &numbered(33, "c") + &numbered(32, "d");
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the override is modeled: {composed:?}"
    );
    let face = marker_face();
    assert_eq!(
        marker_lines(&composed),
        vec![
            ids(&face, "1."),
            ids(&face, "B."),
            ids(&face, "C."),
            ids(&face, "4."),
        ]
    );
    // The overridden geometry: marker at 720+1080-360+2, text at the
    // level's own left (720 margin + 1080).
    let overridden = &composed.document.pages[0].lines[1];
    assert_eq!(overridden.runs[0].x_tw.get(), 1442);
    assert_eq!(overridden.runs[1].x_tw.get(), 1802);
    // The plain numId keeps the base geometry.
    let plain = &composed.document.pages[0].lines[3];
    assert_eq!(plain.runs[0].x_tw.get(), 722);
    assert_eq!(plain.runs[1].x_tw.get(), 1442);
}

#[test]
fn custom_format_counts_in_decimal() {
    // Law L-CUSTOM (probe G2): a `w:numFmt` of `custom` counts in
    // decimal - the golden L2-14 renders "1. One / 2. Two / 3.
    // Three" from abstract 3's custom level.
    let dir = TempDir::new("custom-decimal");
    let body = numbered(34, "One") + &numbered(34, "Two");
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "custom is modeled, no reason: {composed:?}"
    );
    let face = marker_face();
    assert_eq!(
        marker_lines(&composed),
        vec![ids(&face, "1."), ids(&face, "2.")]
    );
}

#[test]
fn none_format_renders_the_literal_without_placeholders() {
    // Law L-NONE-FMT (probe G4): a `w:numFmt` of `none` renders the
    // lvlText literal with the `%N` placeholders dropped ("%1." ->
    // ".") and never counts - the golden probe draws "." for both
    // paragraphs.
    let dir = TempDir::new("none-literal");
    let body = numbered(35, "One") + &numbered(35, "Two");
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "none is modeled, no reason: {composed:?}"
    );
    let face = marker_face();
    assert_eq!(
        marker_lines(&composed),
        vec![ids(&face, "."), ids(&face, ".")]
    );
}

#[test]
fn wrapped_numfmt_shifts_the_box_right_by_the_hanging() {
    // Law (probe `probe_c9c_altcontent.py` + the golden L2-14 "1.
    // One" row): a numFmt wrapped in `mc:AlternateContent` (the
    // Word custom-list shape) renders its Fallback format (decimal,
    // counting) but shifts the whole box right by the hanging - the
    // marker sits at `left` and the text at `left + hanging`. Here:
    // margin 720, left 720 + hanging 360 -> the shifted level boxes
    // at 1440+360: marker at 1442, text at 1802 (an unwrapped
    // decimal level of the same ind boxes at 1082/1442).
    let dir = TempDir::new("wrapped-numfmt");
    let body = numbered(37, "Alpha");
    let composed = compose(&dir, body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the wrapped format is modeled: {composed:?}"
    );
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2);
    assert_eq!(line.runs[0].x_tw.get(), 1442);
    let face = marker_face();
    assert_eq!(
        line.runs[0]
            .glyphs
            .iter()
            .map(|glyph| glyph.id)
            .collect::<Vec<_>>(),
        ids(&face, "1.")
    );
    assert_eq!(line.runs[1].x_tw.get(), 1802);
}

/// The markers of a list given as (numId, level), against `expected`.
fn check_levels(paragraphs: &[(u32, u32)], expected: &[&str]) {
    let dir = TempDir::new("skipped-levels");
    let body = paragraphs
        .iter()
        .map(|(num_id, level)| {
            numbered(*num_id, "a").replace(
                r#"<w:ilvl w:val="0"/>"#,
                &format!(r#"<w:ilvl w:val="{level}"/>"#),
            )
        })
        .collect();
    let composed = compose(&dir, body);
    let face = marker_face();
    let expected: Vec<Vec<u16>> = expected.iter().map(|text| ids(&face, text)).collect();
    assert_eq!(marker_lines(&composed), expected, "{paragraphs:?}");
}

#[test]
fn a_skipped_level_counts_as_used() {
    // Law L-SKIPLVL (`sonda499.py`): the levels above the first paragraph
    // take their start and go on from there.
    check_levels(&[(38, 1), (38, 1), (38, 0)], &["1.1.", "1.2.", "2."]);
    check_levels(&[(38, 2), (38, 1), (38, 0)], &["1.1.1.", "1.2.", "2."]);
    check_levels(&[(38, 0), (38, 2), (38, 1)], &["1.", "1.1.1.", "1.2."]);
}

#[test]
fn only_the_first_start_override_of_a_list_applies() {
    // `sonda500.py`: one restart per numId, at the first overridden level.
    check_levels(&[(39, 0), (39, 1), (39, 0)], &["4.", "4.1.", "5."]);
    check_levels(&[(39, 1), (39, 0), (39, 1)], &["1.6.", "2.", "2.1."]);
    check_levels(&[(39, 2), (39, 0)], &["1.1.1.", "4."]);
}

#[test]
fn a_bullet_restarts_the_levels_below_and_leaves_no_number() {
    let levels = [(40, 1), (40, 2), (40, 1), (40, 2), (40, 0)];
    check_levels(&levels, &["-", "1..1.", "-", "1..1.", "2."]);
}

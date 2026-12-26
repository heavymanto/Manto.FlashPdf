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

//! L1 tests of the numbering first-line geometry and tab law (DOCX-NEW
//! campaign, causa 13 FIRSTLINE-NUM): a level whose `w:ind` carries
//! `w:firstLine` (without `w:hanging`) renders its marker at
//! `left + firstLine` - the hanging zone does not exist (golden L2-16:
//! the override marker "B" at 99.30 pt = filo + 432 + 135 tw, measured
//! to the twip) - and the text after the marker lands on the FIRST STOP
//! past the marker's pen end: the implicit stop at `left`, or the
//! default tab grid `k * defaultTabStop` anchored at the polarized
//! filo (law L-NUMTAB, measured parametrically on both 708 and 720
//! declarations - `passo0_c13_param.py`, all six geometries; the
//! goldens L2-16 k=2, L2-14 k=3, L4-69 every level, ai-06 fit->left).
//! `w:suff` decides the separator: `space` glues one space after the
//! pen end, `nothing` glues the text at the pen end (golden L3-112:
//! text at 84.75 pt = the marker's pen, no tab at all). The LEVEL's
//! firstLine replaces the style chain's (probe
//! `probe_c13b_left_absent.py`, the L5-114 shape re-measured).
//!
//! RED stage: today `w:firstLine` in a level is out of the vocabulary
//! (declared lacuna of `parse_level_ind`) - the marker renders at
//! `left - 360` (the default hanging), the text at `left`, and a wide
//! hanging marker overlaps the text.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The probe face plus digits and period at 500/250 units and the
/// wide-marker letters at 1000 (11 pt at 1000 upem: 500 units = 110 tw,
/// 250 = 55 tw, 1000 = 220 tw; the space stays at the probe's 250).
fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
        .with_glyph('W', 1000)
        .with_glyph('I', 1000)
        .with_glyph('D', 1000)
        .with_glyph('E', 1000)
        .with_glyph('-', 1000)
        .with_glyph('B', 1000)
        .with_glyph('O', 1000)
        .with_glyph('X', 1000)
}

/// The fixture numbering of the causa 13 laws. Marker advances at 11
/// pt: "1." = 165 tw, "WIDE-1-BOX" = 1870 tw, one space = 55 tw.
///
/// * abstract 40: firstLine level (left 432, firstLine 135) - the
///   golden L2-16 override shape. Marker at 567, pen end 732: grid k=2
///   (708 < 732 <= 1416).
/// * abstract 41: zero firstLine (left 0, firstLine 0) - the L4-69
///   shape. Marker at 0, pen end 165: grid k=1.
/// * abstract 42: plain hanging (left 360, hanging 360), short marker:
///   the pin - text at the implicit stop `left`.
/// * abstract 43: plain hanging with the WIDE marker: pen end 1870
///   past `left` 360 - grid k=3.
/// * abstract 44: firstLine 288 with `w:suff space` - the L5-60 shape.
/// * abstract 45: firstLine 288 with `w:suff nothing` - the L3-112
///   shape.
/// * abstract 46: firstLine 216 for the style-merge test (L5-114).
/// * abstract 47: hanging 360/360 with a marker ending JUST PAST
///   `left` but inside the first grid cell - the ai-06 window (the
///   golden keeps the text at `left`, overlapping the marker's
///   period: "100.Teschl," one word).
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="40">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="432" w:firstLine="135"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="41">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="0" w:firstLine="0"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="42">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="43">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="WIDE-%1-BOX"/>"#,
            r#"<w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="44">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:suff w:val="space"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="0" w:firstLine="288"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="45">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:suff w:val="nothing"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="0" w:firstLine="288"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="46">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="0" w:firstLine="216"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="47">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1.23"/>"#,
            r#"<w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="40"><w:abstractNumId w:val="40"/></w:num>"#,
            r#"<w:num w:numId="41"><w:abstractNumId w:val="41"/></w:num>"#,
            r#"<w:num w:numId="42"><w:abstractNumId w:val="42"/></w:num>"#,
            r#"<w:num w:numId="43"><w:abstractNumId w:val="43"/></w:num>"#,
            r#"<w:num w:numId="44"><w:abstractNumId w:val="44"/></w:num>"#,
            r#"<w:num w:numId="45"><w:abstractNumId w:val="45"/></w:num>"#,
            r#"<w:num w:numId="46"><w:abstractNumId w:val="46"/></w:num>"#,
            r#"<w:num w:numId="47"><w:abstractNumId w:val="47"/></w:num>"#,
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
            r#"<w:style w:type="paragraph" w:styleId="ZeroFirst">"#,
            r#"<w:name w:val="Zero First"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:ind w:firstLine="0"/></w:pPr></w:style>"#,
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

/// Like [`numbered`] but on the `ZeroFirst` style (firstLine 0).
fn numbered_styled(num_id: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="ZeroFirst"/>"#,
            r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="{}"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        num_id, text,
    )
}

/// `word/settings.xml` declaring the given defaultTabStop.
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

fn compose(dir: &TempDir, body: String, settings: Option<&str>) -> engine::Composed {
    compose_with(dir, body, settings, &numbering())
}

fn compose_with(
    dir: &TempDir,
    body: String,
    settings: Option<&str>,
    numbering: &str,
) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&marker_face()));
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_numbering(numbering);
    if let Some(xml) = settings {
        spec = spec.with_settings(xml);
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The (marker x, first text x) of the paragraph's first line, in
/// absolute page twips (A4, margins 720: the filo sits at 720).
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
fn firstline_level_renders_the_marker_at_left_plus_firstline() {
    // Law L-FIRSTLINE-NUM (golden L2-16, to the twip): the marker of a
    // firstLine level sits at left + firstLine - 432 + 135 = 567 past
    // the filo, 720 + 567 + 2 = 1289 - NOT at left - 360 (today's
    // default-hanging mistake, 794).
    //
    // Law L-NUMTAB (parametric probe, dts 708): the marker "1." ends
    // its pen at 567 + 165 = 732 past the filo, past the k=1 stop
    // (708) - the text lands on the k=2 stop, 720 + 1416 + 2 = 2138.
    let dir = TempDir::new("firstline-marker");
    let composed = compose(&dir, numbered(40, "alpha"), Some(&settings_dts(708)));
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the fixture converts: {composed:?}"
    );
    assert_eq!(first_line_geometry(&composed), (1289, 2138));
}

#[test]
fn firstline_zero_reads_the_first_grid_stop() {
    // Law L-NUMTAB (golden L4-69, every level): a left=0 firstLine=0
    // level renders the marker at the filo and the text on the FIRST
    // grid stop - 720 + 708 + 2 = 1430 (today the text overlaps the
    // marker at the filo).
    let dir = TempDir::new("firstline-zero");
    let composed = compose(&dir, numbered(41, "beta"), Some(&settings_dts(708)));
    assert_eq!(first_line_geometry(&composed), (722, 1430));
}

#[test]
fn hanging_fit_keeps_the_text_at_left() {
    // The pin (ai-06, the T16b num tab): a marker that fits its
    // hanging zone keeps the text at the implicit stop `left` - the
    // c9 rollback's falsifier row, unchanged by the new law.
    let dir = TempDir::new("hanging-fit");
    let composed = compose(&dir, numbered(42, "gamma"), Some(&settings_dts(708)));
    assert_eq!(first_line_geometry(&composed), (722, 1082));
}

#[test]
fn hanging_overflow_pushes_the_text_to_the_grid() {
    // Law L-NUMTAB (golden L2-14 "NEW-1-FORMAT" row, k=3): a hanging
    // marker whose pen passes `left` pushes the text to the first grid
    // stop past the pen end - the WIDE marker ends at 1870 past the
    // filo, k=3 (2124): 720 + 2124 + 2 = 2846 (today the text sits at
    // `left`, overlapping the marker).
    let dir = TempDir::new("hanging-overflow");
    let composed = compose(&dir, numbered(43, "delta"), Some(&settings_dts(708)));
    assert_eq!(first_line_geometry(&composed), (722, 2846));
}

#[test]
fn suff_space_glues_one_space_after_the_marker() {
    // Law L-NUMTAB, `w:suff space` (golden L5-60): the text starts one
    // space past the marker's pen end - 288 + 165 + 55 = 508 past the
    // filo, 720 + 508 + 2 = 1230 (today: text at the filo, overlap).
    let dir = TempDir::new("suff-space");
    let composed = compose(&dir, numbered(44, "epsilon"), Some(&settings_dts(708)));
    assert_eq!(first_line_geometry(&composed), (1010, 1230));
}

#[test]
fn suff_nothing_glues_the_text_at_the_pen_end() {
    // Law L-NUMTAB, `w:suff nothing` (golden L3-112: text at 84.75 pt
    // = the marker's pen, no tab): the text starts AT the pen end -
    // 288 + 165 = 453 past the filo, 720 + 453 + 2 = 1175.
    let dir = TempDir::new("suff-nothing");
    let composed = compose(&dir, numbered(45, "zeta"), Some(&settings_dts(708)));
    assert_eq!(first_line_geometry(&composed), (1010, 1175));
}

#[test]
fn the_grid_step_is_the_document_default_tab_stop() {
    // Law L-NUMTAB (parametric probe, the 720 run): the grid follows
    // the DOCUMENT's defaultTabStop - with dts=1440 the 432/135
    // marker (pen end 732) lands on the k=1 stop: 720 + 1440 + 2 =
    // 2162.
    let dir = TempDir::new("grid-dts");
    let composed = compose(&dir, numbered(40, "eta"), Some(&settings_dts(1440)));
    assert_eq!(first_line_geometry(&composed), (1289, 2162));
}

#[test]
fn missing_settings_falls_back_to_the_lo_metric_grid() {
    // Law L-NUMTAB (the c9 probes without settings.xml): a document
    // without the declaration reads LibreOffice's metric fallback
    // 1.25 cm = 709 tw - the 432/135 marker (pen end 732) passes the
    // k=1 stop (709): k=2, 720 + 1418 + 2 = 2140.
    let dir = TempDir::new("grid-fallback");
    let composed = compose(&dir, numbered(40, "theta"), None);
    assert_eq!(first_line_geometry(&composed), (1289, 2140));
}

#[test]
fn firstline_first_line_breaks_against_the_narrowed_first_box() {
    // The first line wraps against [pen, right] - the T18a pattern on
    // the numbering pen. One unbreakable run of 46 W glyphs (10120 tw)
    // fits the full filo (10466) but NOT the narrowed first box
    // (9758): the emergency cut splits it over two lines (today it
    // renders on ONE line).
    let dir = TempDir::new("firstline-wrap");
    let composed = compose(
        &dir,
        numbered(41, &"W".repeat(46)),
        Some(&settings_dts(708)),
    );
    assert_eq!(
        composed.document.pages[0].lines.len(),
        2,
        "the narrowed first box splits the run"
    );
}

#[test]
fn level_firstline_wins_over_the_style_one() {
    // Law (probe `probe_c13b_left_absent.py`, the L5-114 shape
    // re-measured): the LEVEL's firstLine wins over the paragraph
    // style's - the ZeroFirst style's firstLine=0 does NOT pull the
    // marker back, it stays at left + 216 = 938; the text lands on
    // the k=1 grid stop (the marker "1." ends at 216 + 165 = 381,
    // before the stop): 1430.
    let dir = TempDir::new("level-firstline");
    let composed = compose(&dir, numbered_styled(46, "iota"), Some(&settings_dts(708)));
    assert_eq!(first_line_geometry(&composed), (938, 1430));
}

#[test]
fn hanging_overflow_inside_the_first_grid_cell_reads_the_grid() {
    // Law L-NUMSTOP, which replaces the tolerance of L-NUMTAB v2: that
    // reading rested on `ai-06-00186-v2-BASELINE.pdf`, a PDF of our own
    // converter. LibreOffice puts "Teschl," of the same document on the
    // grid (144.1 pt, 1440 tw), clear of its "100.". Here the marker
    // "1.23" ends at 385, past `left` 360: 720 + 708 + 2 = 1430.
    let dir = TempDir::new("hanging-window");
    let composed = compose(&dir, numbered(47, "kappa"), Some(&settings_dts(708)));
    assert_eq!(first_line_geometry(&composed), (722, 1430));
}

/// The geometry of the `w:left="720" w:hanging="360"` level with the given
/// properties between its start and its text ("1." = 165 tw).
fn hanging_level(name: &str, properties: &str) -> (i32, i32) {
    let level = format!(
        concat!(
            r#"<w:numbering xmlns:w="{}"><w:abstractNum w:abstractNumId="1"><w:lvl w:ilvl="0">"#,
            r#"<w:start w:val="1"/><w:numFmt w:val="decimal"/>{}<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="1"><w:abstractNumId w:val="1"/></w:num></w:numbering>"#
        ),
        support::W_NS,
        properties
    );
    let dir = TempDir::new(name);
    let settings = settings_dts(708);
    let composed = compose_with(&dir, numbered(1, "eta"), Some(&settings), &level);
    first_line_geometry(&composed)
}

#[test]
fn a_glued_text_does_not_wait_for_the_indent() {
    // L-SUFFGLUE (`sonda282.py`): inside the hanging zone too, the text
    // follows the number; only a tab reaches the indent.
    let space = hanging_level("glue-space", r#"<w:suff w:val="space"/>"#);
    assert_eq!(space, (1082, 1082 + 165 + 55));
    let nothing = hanging_level("glue-nothing", r#"<w:suff w:val="nothing"/>"#);
    assert_eq!(nothing, (1082, 1082 + 165));
    assert_eq!(hanging_level("glue-tab", ""), (1082, 1442));
}

#[test]
fn the_number_aligns_on_its_position() {
    // L-LVLJC (`sonda283.py`): the position is the end of a right number
    // and the middle of a centered one; a glued space counts, the text
    // after a tab does not move.
    let jc = |name: &str, value: &str, suffix: &str| {
        hanging_level(name, &format!(r#"{suffix}<w:lvlJc w:val="{value}"/>"#))
    };
    assert_eq!(jc("jc-left", "left", ""), (1082, 1442));
    assert_eq!(jc("jc-right", "right", ""), (1082 - 165, 1442));
    assert_eq!(jc("jc-end", "end", ""), (1082 - 165, 1442));
    assert_eq!(jc("jc-center", "center", ""), (1082 - 82, 1442));
    let space = r#"<w:suff w:val="space"/>"#;
    assert_eq!(jc("jc-space", "right", space), (1082 - 220, 1082));
}

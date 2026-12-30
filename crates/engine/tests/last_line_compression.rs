// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the last-line compression law L-COMPR-LAST (G3 math
//! laws, verbale `TMP\g3\diag-math\verbale.md` legge 1): the last
//! line of a justified paragraph under `compatibilityMode >= 15`
//! that only fits through the compression budget RENDERS compressed
//! (the integer e-rule with a NEGATIVE e squeezes the spaces to the
//! filo instead of letting the line pend past the margin). Measured
//! on the L6-240 title probes (analyze-p6/p7): the golden compresses
//! a 3.6 pt overfull to the exact need (gap 4.00 -> 3.66) and keeps
//! the graft title on ONE line ending at the filo (540.07); the old
//! engine accepted the line at the break (T30d) but rendered it
//! natural (p7a pends to 552.63 past the 549 margin) and the graft
//! path never consulted the budget (p6a wraps in both cases).
//!
//! The taratura: the budget grows from the ratified T28x-e 0.15 to
//! the measured floor 0.22 per space (LibreOffice never crosses
//! 0.77-0.78 of the natural space) - a declared calibration event
//! awaiting the reviewer's ratification of the T28x-e errata (see
//! the law report). MODE-15 (9 Dec 2026, verbale
//! `TMP\g3\mode15\verbale.md`): the flat K is retired in favour of
//! the three measured regimes (cliff, paragraph-end quarter,
//! mid-paragraph half-stretch - the `mode15_compression` and
//! `mid_line_compression` suites); these placement and graft
//! fixtures are regime-neutral, the squeeze law they pin is
//! unchanged.

mod support;

use docx_model::Alignment;
use engine::align::{ComposedLine, LineGlyph, LineRun, place_line};
use engine::{Engine, EngineOptions};
use pdf_out::{Color, PlacedRun};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

// ------------------------------------------------------ the placement law

const BOX_LEFT: i32 = 1440;

/// A plain black run at 11 pt on font `font`, 1000 units per em.
fn run(font: usize) -> LineRun {
    LineRun {
        font,
        size_pt: 11.0,
        color: Color::default(),
        underline: false,
        highlight: None,
        baseline_offset_tw: 0,
        units_per_em: 1000,
        tracking_tw: 0,
        revision: None,
        scale: 1.0,
        zero_ink: false,
        glyph_scale: 1.0,
    }
}

/// A word glyph of `units` font units on run 0.
fn glyph(id: u16, units: i32) -> LineGlyph {
    LineGlyph {
        id,
        advance_pt: units as f64 / 1000.0 * 11.0,
        run: 0,
        stretchable: false,
        advance_units: units,
        x_offset_pt: 0.0,
        gap_tw: 0,
        east_asian: false,
    }
}

/// A stretchable space glyph (id 3, the verbale convention).
fn space(units: i32) -> LineGlyph {
    LineGlyph {
        id: 3,
        stretchable: true,
        ..glyph(3, units)
    }
}

/// The line under test.
fn line(
    alignment: Alignment,
    last_line: bool,
    compressed: bool,
    glyphs: Vec<LineGlyph>,
    runs: Vec<LineRun>,
    width_pt: f64,
) -> ComposedLine {
    ComposedLine {
        centre_pt: None,
        alignment,
        last_line,
        compressed,
        marker: None,
        anchors: Vec::new(),
        runs,
        glyphs,
        actual: Vec::new(),
        uses: Vec::new(),
        images: Vec::new(),
        math: Vec::new(),
        checkboxes: Vec::new(),
        width_pt,
    }
}

/// The ENG-3 shape: three 511-unit letters, two 250-unit spaces.
fn eng3_glyphs() -> Vec<LineGlyph> {
    vec![
        glyph(40, 511),
        space(250),
        glyph(40, 511),
        space(250),
        glyph(40, 511),
    ]
}

fn eng3_width() -> f64 {
    (3.0 * 511.0 + 2.0 * 250.0) / 1000.0 * 11.0
}

/// One expected glyph: `(id, advance_pt, x_offset_pt)`.
type ExpectedGlyph = (u16, f64, f64);

fn assert_runs(placed: &[PlacedRun], expected: &[(i32, &[ExpectedGlyph])]) {
    assert_eq!(placed.len(), expected.len(), "placed run count");
    for (placed, (origin, glyphs)) in placed.iter().zip(expected) {
        assert_eq!(placed.x_tw.get(), *origin, "origin");
        assert_eq!(placed.glyphs.len(), glyphs.len(), "glyph count");
        for (glyph, (id, advance, x_offset)) in placed.glyphs.iter().zip(glyphs.iter()) {
            assert_eq!(glyph.id, *id, "glyph id");
            assert!((glyph.advance_pt - advance).abs() < 1e-9, "advance of {id}");
            assert!(
                (glyph.x_offset_pt - x_offset).abs() < 1e-9,
                "x offset of {id}"
            );
        }
    }
}

#[test]
fn the_compressed_last_line_squeezes_by_the_negative_e_rule() {
    // The compressed close of the break (T30d): N = 447 over the
    // content, box 400 -> e = floor(-46/2) = -23, split by the phi
    // after each letter (0.42 / 0.84): e_l = floor(-11.5 + 0.42) =
    // -12 / floor(-11.5 + 0.84) = -11, the spaces take the rest
    // (-11 / -12). The per-mille law rides the squeezed steps.
    let placed = place_line(
        &line(
            Alignment::Justify,
            false,
            true,
            eng3_glyphs(),
            vec![run(0)],
            eng3_width(),
        ),
        BOX_LEFT,
        400,
    );
    assert_runs(
        &placed,
        &[(
            1442,
            &[
                (40, 5.005, 0.0),
                (3, 2.2, 0.0),
                (40, 5.049, 0.0),
                (3, 2.145, 0.0),
                (40, 5.643, 0.0),
            ],
        )],
    );
}

#[test]
fn the_compressed_last_line_rides_the_paragraph_close_too() {
    // The graft-merged shape: the compressed line can also be the
    // paragraph's marked last line - the exemption must not stop the
    // squeeze (the `last_line && !compressed` guard).
    let placed = place_line(
        &line(
            Alignment::Justify,
            true,
            true,
            eng3_glyphs(),
            vec![run(0)],
            eng3_width(),
        ),
        BOX_LEFT,
        400,
    );
    assert_runs(
        &placed,
        &[(
            1442,
            &[
                (40, 5.005, 0.0),
                (3, 2.2, 0.0),
                (40, 5.049, 0.0),
                (3, 2.145, 0.0),
                (40, 5.643, 0.0),
            ],
        )],
    );
}

#[test]
fn the_unflagged_last_line_keeps_the_exemption() {
    // The control: the same overfull shape WITHOUT the compressed
    // flag keeps the T22g exemption (the ragged close, the pre-15
    // modes) - the natural advances, the line pends past the box.
    let placed = place_line(
        &line(
            Alignment::Justify,
            true,
            false,
            eng3_glyphs(),
            vec![run(0)],
            eng3_width(),
        ),
        BOX_LEFT,
        400,
    );
    assert_runs(
        &placed,
        &[(
            1442,
            &[
                (40, 5.599, 0.0),
                (3, 2.75, 0.0),
                (40, 5.599, 0.0),
                (3, 2.75, 0.0),
                (40, 5.643, 0.0),
            ],
        )],
    );
}

// ------------------------------------------------------ the end-to-end law

/// The compatibilityMode 15 settings (the T28x-e gate: without the
/// settings part LibreOffice does not compress - the p5 lesson).
fn settings_compat15() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:compat><w:compatSetting w:name="compatibilityMode""#,
        r#" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#,
        r#"</w:settings>"#,
    )
    .to_string()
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

/// Composes a justified one-paragraph document at the given thread
/// (a custom sectPr), with or without the math faces.
fn compose_justify(
    dir: &TempDir,
    body: &str,
    thread_tw: i32,
    with_math_faces: bool,
) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    if with_math_faces {
        dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
        dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    }
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_settings(&settings_compat15())
        .with_sectpr(&format!(
            concat!(
                r#"<w:sectPr><w:pgSz w:w="{}" w:h="16838"/>"#,
                r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
                r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
            ),
            thread_tw + 1440
        ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The ink end of a placed line: the last run's origin plus every
/// glyph advance, in twips.
fn line_end_tw(line: &pdf_out::RenderLine) -> i32 {
    let run = line.runs.last().expect("the line has runs");
    let advances: f64 = run.glyphs.iter().map(|glyph| glyph.advance_pt).sum();
    run.x_tw.get() + (advances * 20.0).round() as i32
}

/// 34 double-letter words and one of 12 letters on the probe face: 80
/// letters x 110 tw + 34 spaces x 55 tw = 10670 tw natural. The long last
/// word leaves the quarter of the spaces as the only bound.
fn wide_text() -> String {
    format!("{}{}", "AA ".repeat(34), "A".repeat(12))
}

#[test]
fn the_overfull_last_line_renders_compressed_to_the_filo() {
    // The p7a shape: the A4 thread (10466 tw) with a 204 tw overfull
    // inside BOTH the old and the new budget - the break keeps ONE
    // line (T30d, already ours) and the RENDER must squeeze it: the
    // ink end lands on the filo (within the e-rule's +1 tw target
    // and the per-mille quantization), where the old engine let it
    // pend ~200 tw past the margin.
    let dir = TempDir::new("compr-last-plain");
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        wide_text()
    );
    let composed = compose_justify(&dir, &body, 10466, false);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the break keeps one line");
    let end = line_end_tw(&page.lines[0]);
    let filo = 720 + 10466;
    assert!(
        end <= filo + 6,
        "the compressed ink end {end} vs the filo {filo}"
    );
    assert!(
        end >= filo - 120,
        "the compression is to the need, not the floor: {end} vs {filo}"
    );
}

#[test]
fn a_short_last_word_is_weighed_against_the_shorter_line() {
    // Erratum of L-SPACEWEIGH (`sonda603.py`): 39 words of two letters squeeze
    // by 100 tw at most, so the same 204 tw overfull wraps in LibreOffice.
    let dir = TempDir::new("compr-last-short");
    let text = "AA ".repeat(39);
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text.trim_end()
    );
    let lines = |thread_tw: i32| {
        let composed = compose_justify(&dir, &body, thread_tw, false);
        composed.document.pages[0].lines.len()
    };
    assert_eq!(lines(10466), 2);
    assert_eq!(lines(10670 - 60), 1);
}

#[test]
fn a_ragged_paragraph_never_compresses() {
    // The p6e control: jc=left keeps the natural break (two lines),
    // whatever the compatibility mode.
    let dir = TempDir::new("compr-last-left");
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="left"/></w:pPr>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        wide_text()
    );
    let composed = compose_justify(&dir, &body, 10466, false);
    assert_eq!(
        composed.document.pages[0].lines.len(),
        2,
        "the ragged break wraps at the natural width"
    );
}

#[test]
fn an_overfull_beyond_the_budget_wraps() {
    // The p6b/p6d control: 41 words (11220 tw natural, 754 tw
    // overfull) exceeds the budget of its 40 spaces (1/4 x 2200 =
    // 550 tw) - the line wraps even under compat 15. MODE-15 errata
    // (re-pin): the fixture's 40-word shape (479 tw over 39 spaces)
    // was tarated on the retired flat 0.22 (471 tw) - the measured
    // paragraph-end quarter admits it (536 tw), one more word
    // crosses the line.
    let dir = TempDir::new("compr-last-beyond");
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        "AA ".repeat(41).trim_end()
    );
    let composed = compose_justify(&dir, &body, 10466, false);
    assert_eq!(
        composed.document.pages[0].lines.len(),
        2,
        "the overfull beyond the quarter budget wraps"
    );
}

#[test]
fn the_graft_title_stays_on_one_compressed_line() {
    // The p6a shape (scenario A): a pre that fits, a zone that
    // grafts, and a post whose single piece is overfull against the
    // remaining room but inside the budget of the MERGED line's
    // spaces - ONE line, the zone riding the squeezed text.
    let dir = TempDir::new("compr-last-graft-a");
    let body = concat!(
        r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
        r#"<w:r><w:t>A</w:t></w:r>"#,
        r#"<m:oMath><m:r><m:t>a</m:t></m:r></m:oMath>"#,
        r#"<w:r><w:t xml:space="preserve">B B B B</w:t></w:r></w:p>"#,
    );
    let composed = compose_justify(&dir, body, 800, true);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the graft title keeps ONE line");
    assert_eq!(page.lines[0].math.len(), 1, "the zone rides the line");
    assert!(
        page.lines[0].math[0].graft.is_some(),
        "the zone is grafted, not on its own line"
    );
    let end = line_end_tw(&page.lines[0]);
    let filo = 720 + 800;
    assert!(
        end <= filo + 6,
        "the merged line squeezes to the filo: {end} vs {filo}"
    );
}

#[test]
fn the_graft_budget_counts_the_pre_line_spaces() {
    // The p6a arithmetic (scenario B): the post piece alone exceeds
    // its OWN budget (440 tw over 315 tw of room, the formula being an object of 120 tw, own budget 24.2
    // tw) but fits through the MERGED budget - the pre line's nine
    // spaces contribute 108.9 tw. Without the graft path reading
    // the merged budget the post wraps.
    let dir = TempDir::new("compr-last-graft-b");
    let body = concat!(
        r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
        r#"<w:r><w:t xml:space="preserve">A A A A A A A A A A</w:t></w:r>"#,
        r#"<m:oMath><m:r><m:t>a</m:t></m:r></m:oMath>"#,
        r#"<w:r><w:t xml:space="preserve">B B B</w:t></w:r></w:p>"#,
    );
    let composed = compose_justify(&dir, body, 2030, true);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the merged budget keeps ONE line");
    assert!(page.lines[0].math[0].graft.is_some(), "the zone is grafted");
    let end = line_end_tw(&page.lines[0]);
    let filo = 720 + 2030;
    assert!(
        end <= filo + 6,
        "the merged line squeezes to the filo: {end} vs {filo}"
    );
}

#[test]
fn a_line_after_a_tab_squeezes_too() {
    // L-TABSQUEEZE (`sonda244.py`): a list item typed by hand, its text
    // hanging at 720. The thread is 9746 tw, 35 words of 220 over spaces of
    // 55 are 9570: the other 36 overfill the last line by 99 tw and lean on
    // its quarter budget, as in a paragraph without the tab.
    let dir = TempDir::new("compr-tab");
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="720"/></w:tabs>"#,
            r#"<w:ind w:left="720" w:hanging="720"/><w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r><w:t>B</w:t><w:tab/><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        "AA ".repeat(71).trim_end()
    );
    let composed = compose_justify(&dir, &body, 10466, false);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 2, "the last line takes its 36 words");
    let end = line_end_tw(&page.lines[1]);
    let filo = 720 + 10466;
    assert!(end <= filo + 6, "squeezed to the filo: {end} vs {filo}");
}

#[test]
fn a_tab_line_of_two_formats_runs_past_the_margin() {
    // L-TABOVER (R-03, `sonda612.py` and `sonda613.py`): the line of the tab
    // takes a word a quarter of its spaces would make room for, and draws it
    // with natural spaces; in one format it fits or wraps.
    let dir = TempDir::new("tab-over");
    // 20 double-letter words and one of 12 letters after the tab: 20 spaces
    // of 55 tw, a quarter is 275 tw.
    let line_ends = |color: &str, tail: &str, over_tw: i32| {
        let run = |props: &str, text: &str| {
            format!(r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
        };
        let body = format!(
            r#"<w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="720"/></w:tabs><w:jc w:val="both"/></w:pPr>{}<w:r><w:tab/></w:r>{}{}{}</w:p>"#,
            run("", "A"),
            run("", &"AA ".repeat(10)),
            run(color, &format!("{}{}", "AA ".repeat(10), "A".repeat(12))),
            run(color, tail),
        );
        let natural = 720 + 52 * 110 + 20 * 55;
        let composed = compose_justify(&dir, &body, natural - over_tw, false);
        let lines = &composed.document.pages[0].lines;
        (lines.len(), line_end_tw(&lines[0]) - 720 - natural)
    };
    let red = r#"<w:color w:val="FF0000"/>"#;
    let (count, past) = line_ends(red, "", 200);
    assert_eq!(count, 1);
    assert!(past.abs() <= 3, "natural spaces: {past}");
    let (count, past) = line_ends(red, " AA AA", 200);
    assert_eq!(count, 2);
    assert!(past.abs() <= 3, "natural spaces: {past}");
    // Past the quarter, and in one format, the word wraps.
    assert_eq!(line_ends(red, "", 290).0, 2);
    assert_eq!(line_ends("", "", 200).0, 2);
    // Runs that only differ in what draws nothing are one format.
    assert_eq!(line_ends("<w:noProof/>", "", 200).0, 2);
}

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

//! L1 tests of the NBSP glue law's GATES (L-NBSPGLUE re-diagnosis,
//! G3 batch 12 follow-up; ratifica differita).
//!
//! The second diagnosis (`TMP\g3\nbsp-glue-impl\discr2\`, ~40 black-box
//! LO probes) reconciled all 9 census portators against the golden:
//! the law fires on 7 of them, and the other 2 are suppressed by
//! three independent, measured gates:
//!
//! - LEGACY MODE: a document whose `compatibilityMode` is present and
//!   < 15 turns the machine off in its table cells (`sonda518.py`; the
//!   body keeps the full law) - no break, no ghost, the tail
//!   invisible (the mode-14 A/B on the L4-121 document: the same
//!   paragraph in the same bare cell ghosts under mode 15 and renders
//!   'The quick brown fox.' as ONE line under mode 14; mode 12
//!   identical). L4-121 is the only mode-14 carrier of the census.
//! - JUSTIFIED: a `w:jc="both"` paragraph keeps the STRUCTURAL BREAK
//!   but renders the tail INLINE on the forced line, never a ghost
//!   (the mw-ust probe's raw dump - the verbale had over-read it; the
//!   L4-121 cells with modern settings confirm: NBSP+SP inline).
//! - NOT PARAGRAPH-FINAL FLOW: content after the tail (a math zone,
//!   an image) makes it mid-paragraph - the convergent ordinary law
//!   owns it, the glue must not fire (L6-236: the census
//!   misclassified it reading `w:t` only - its paragraph is really
//!   'return\u{a0} ' + an `m:oMath` zone, and the golden renders the
//!   tail inline after the word).
//!
//! The control test pins the 7 faithful carriers' shape: a modern
//! left-aligned document applies the full law (break + ghost).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The probe face plus the NBSP and the letters of the fixture texts
/// (the nbsp_glue_cell convention): 11 pt letters at 110 tw, spaces
/// and NBSPs at 55 tw.
fn probe_face() -> FaceSpec {
    FaceSpec::probe()
        .with_glyph('\u{a0}', 250)
        .with_glyph('.', 500)
}

fn styles(justified: bool) -> String {
    let jc = if justified {
        r#"<w:jc w:val="both"/>"#
    } else {
        ""
    };
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/>{}</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS,
        jc
    )
}

/// The trigger paragraph: "The quick brown fox.\u{a0} " (99.55 pt at
/// the probe face - it fits the A4 filo whole, so without the law
/// the paragraph is ONE line).
fn trigger_para() -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">The quick brown fox.{} </w:t></w:r></w:p>"#,
        ),
        "\u{a0}"
    )
}

/// The L6-236 shape: the tail followed by a math zone.
fn math_tail_para() -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">return{} </w:t></w:r>"#,
            r#"<m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p>"#,
        ),
        "\u{a0}"
    )
}

const MODE_15: &str = concat!(
    r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:compat><w:compatSetting w:name="compatibilityMode" "#,
    r#"w:uri="http://schemas.microsoft.com/office/word" w:val="15"/>"#,
    r#"</w:compat></w:settings>"#,
);

const MODE_14: &str = concat!(
    r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:compat><w:compatSetting w:name="compatibilityMode" "#,
    r#"w:uri="http://schemas.microsoft.com/office/word" w:val="14"/>"#,
    r#"</w:compat></w:settings>"#,
);

fn compose(
    dir: &TempDir,
    body: &str,
    settings: Option<&str>,
    justified: bool,
    math: bool,
) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&probe_face()));
    if math {
        dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
        dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    }
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles(justified));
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

fn glyph_count(line: &pdf_out::RenderLine) -> usize {
    line.runs.iter().map(|run| run.glyphs.len()).sum()
}

/// Control (the 7 faithful carriers): a modern left-aligned document
/// applies the full law - the structural break plus the ghost line.
#[test]
fn modern_left_document_applies_the_full_law() {
    let dir = TempDir::new("nbspglue-gate-ctl");
    let composed = compose(&dir, &trigger_para(), Some(MODE_15), false, false);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3, "break + ghost (today's law)");
    // "fox.\u{a0}" then the ghost " "
    assert_eq!(glyph_count(&lines[1]), 5);
    assert_eq!(glyph_count(&lines[2]), 1, "the ghost space");
}

/// LEGACY MODE: compatibilityMode 14 turns the machine off in a table
/// cell - the paragraph stays ONE line (the mode-14 A/B). In the body the
/// law stays whole (`sonda517.py`, L3-35).
#[test]
fn legacy_mode_turns_the_machine_off_in_a_cell() {
    let dir = TempDir::new("nbspglue-gate-mode");
    let body = compose(&dir, &trigger_para(), Some(MODE_14), false, false);
    assert_eq!(body.document.pages[0].lines.len(), 3, "break + ghost");
    let cell = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc>"#,
            r#"<w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#
        ),
        trigger_para()
    );
    let composed = compose(&dir, &cell, Some(MODE_14), false, false);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 1, "no break, no ghost - one line");
    // 17 letters/dot + 3 spaces. Errata (L-CELLTAIL, `sonda584.py`): the
    // closing NBSP and space, once held inline, are not there at all.
    assert_eq!(glyph_count(&lines[0]), 20);
}

/// JUSTIFIED: the structural break fires but the tail renders INLINE
/// on the forced line - two lines, no ghost (the mw-ust raw dump;
/// today the law produces three lines).
#[test]
fn justified_breaks_without_ghost() {
    let dir = TempDir::new("nbspglue-gate-just");
    let composed = compose(&dir, &trigger_para(), Some(MODE_15), true, false);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2, "break yes, ghost no");
    // "fox.\u{a0} " - the tail rides the forced line
    assert_eq!(glyph_count(&lines[1]), 6);
}

/// NOT PARAGRAPH-FINAL: a math zone after the tail makes it
/// mid-paragraph - the text stays on the word's line (the L6-236
/// census artifact; today the law ghosts the tail and the paragraph
/// takes two text lines).
#[test]
fn math_zone_after_the_tail_disables_the_glue() {
    let dir = TempDir::new("nbspglue-gate-math");
    let composed = compose(&dir, &math_tail_para(), Some(MODE_15), false, true);
    let lines = &composed.document.pages[0].lines;
    // "return\u{a0} " + the grafted zone: ONE line (the tail inline,
    // the zone rides the same line per T29c).
    assert_eq!(lines.len(), 1, "the tail is mid-paragraph: no ghost");
    assert_eq!(glyph_count(&lines[0]), 8, "\"return\" + NBSP + SP inline");
    assert_eq!(lines[0].math.len(), 1, "the zone rides the line");
}

/// The step from the first line of `parts`, parted by line breaks, to the
/// paragraph below.
fn step_below(parts: &[&str], in_cell: bool) -> i32 {
    let dir = TempDir::new("glue-before-break");
    let text = |text: &str| format!(r#"<w:t xml:space="preserve">{text}</w:t>"#);
    let runs: Vec<String> = parts.iter().map(|part| text(part)).collect();
    let run = |content: &str| {
        format!(
            concat!(
                r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
                r#"<w:sz w:val="22"/></w:rPr>{}</w:r></w:p>"#
            ),
            content
        )
    };
    let mut body = run(&text("top")) + &run(&runs.join("<w:br/>")) + &run(&text("end"));
    if in_cell {
        body = format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/></w:tblPr>"#,
                r#"<w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid><w:tr><w:tc>"#,
                r#"<w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#
            ),
            body
        );
    }
    let composed = compose(&dir, &body, Some(MODE_15), false, false);
    let lines = &composed.document.pages[0].lines;
    let (first, last) = (&lines[0], &lines[lines.len() - 1]);
    last.baseline_tw.get() - first.baseline_tw.get()
}

#[test]
fn a_blank_tail_before_a_line_break_keeps_its_line() {
    for in_cell in [false, true] {
        let line = step_below(&["aa", "bb", "cc"], in_cell) - step_below(&["aa", "bb"], in_cell);
        assert!(line > 0);
        for tail in ["bb\u{a0} ", "\u{a0} "] {
            let plain = step_below(&["aa", "bb", "cc"], in_cell);
            assert_eq!(step_below(&["aa", tail, "cc"], in_cell), plain + line);
            let plain = step_below(&["aa", "bb"], in_cell);
            assert_eq!(step_below(&["aa", tail], in_cell), plain + line);
        }
    }
}

#[test]
fn the_blank_line_that_closes_a_paragraph_reads_the_mark() {
    // `sonda508.py`: a mark of 22 pt makes that line as tall as itself.
    let step = |tail: &str, mark: &str| -> i32 {
        let dir = TempDir::new("glue-mark");
        let run = |text: &str| {
            format!(
                concat!(
                    r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
                    r#"</w:rPr><w:t xml:space="preserve">{}</w:t></w:r>"#
                ),
                text
            )
        };
        let body = format!(
            "<w:p><w:pPr><w:rPr>{mark}</w:rPr></w:pPr>{}</w:p><w:p>{}</w:p>",
            run(tail),
            run("end")
        );
        let composed = compose(&dir, &body, Some(MODE_15), false, false);
        let lines = &composed.document.pages[0].lines;
        lines[lines.len() - 1].baseline_tw.get() - lines[lines.len() - 2].baseline_tw.get()
    };
    let (small, large) = (r#"<w:sz w:val="22"/>"#, r#"<w:sz w:val="44"/>"#);
    assert_eq!(step("aa\u{a0}", small), step("aa\u{a0}", large));
    for tail in ["aa\u{a0} ", "\u{a0} "] {
        assert!(step(tail, large) > step(tail, small), "{tail:?}");
    }
}

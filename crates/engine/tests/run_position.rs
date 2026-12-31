// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-POSITION (R-04): `w:position` moves a run off the baseline by a whole
//! percentage of its line height and the line grows by the same amount.
//! LibreOffice probes `TMP\\confronto\\sonde\\sonda137.py`, `sonda138.py`.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The baselines of three paragraphs, the second with `ppr` and a second
/// run with `rpr`, and the offset of that run.
fn lines(ppr: &str, rpr: &str) -> ([i32; 3], i32) {
    lines_of(&ttf(&FaceSpec::probe()), ppr, rpr, "AB")
}

/// A font twice as tall as the probe, with the ideograph it lacks.
fn lender() -> Vec<u8> {
    let mut spec = FaceSpec::probe();
    spec.family = "Microsoft YaHei".to_string();
    spec.hhea = (1600, -400, 0);
    spec.glyphs.push(('注', 1000));
    ttf(&spec)
}

/// The same with the bytes of the font.
fn lines_of(font: &[u8], ppr: &str, rpr: &str, text: &str) -> ([i32; 3], i32) {
    let dir = TempDir::new("run-position");
    dir.write("Probe.ttf", font);
    dir.write("Lender.ttf", &lender());
    let line = r#"<w:p><w:r><w:t>AB</w:t></w:r></w:p>"#;
    let body = format!(
        concat!(
            r#"{}<w:p><w:pPr>{}</w:pPr><w:r><w:t>AB</w:t></w:r>"#,
            r#"<w:r><w:rPr>{}</w:rPr><w:t>{}</w:t></w:r></w:p>{}"#
        ),
        line, ppr, rpr, text, line
    );
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="character" w:styleId="Low"><w:name w:val="Low"/>"#,
            r#"<w:rPr><w:position w:val="-6"/></w:rPr></w:style></w:styles>"#
        ),
        support::W_NS
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_extra_body(&body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let tops = [0, 1, 2].map(|index| lines[index].baseline_tw.get());
    let offset = lines[1].runs.last().expect("a run").baseline_offset_tw;
    (tops.map(|top| top - tops[0]), offset.get())
}

// The line is 220 tw tall: 6 half points over 22 are 27%, 59 tw.
const UP: &str = r#"<w:position w:val="6"/>"#;
const DOWN: &str = r#"<w:position w:val="-6"/>"#;

#[test]
fn a_raised_run_grows_the_line_above_the_baseline() {
    assert_eq!(lines("", ""), ([0, 220, 440], 0));
    assert_eq!(lines("", UP), ([0, 279, 499], 59));
}

#[test]
fn a_lowered_run_grows_the_line_below_the_baseline() {
    assert_eq!(lines("", DOWN), ([0, 220, 499], -59));
    let style = r#"<w:rStyle w:val="Low"/>"#;
    assert_eq!(lines("", style), lines("", DOWN));
}

#[test]
fn an_exact_line_does_not_grow() {
    let exact = r#"<w:spacing w:line="400" w:lineRule="exact"/>"#;
    assert_eq!(lines(exact, UP).0, lines(exact, "").0);
    assert_eq!(lines(exact, UP).1, 59);
}

#[test]
fn the_position_wins_over_the_superscript() {
    let both = format!(r#"{UP}<w:vertAlign w:val="superscript"/>"#);
    assert_eq!(lines("", &both), lines("", UP));
}

/// Three numbered paragraphs whose style (20 pt) lowers the text by 6 half
/// points; the text and the mark are 11 pt. The baselines from the first
/// one, and the offsets of the marker and of the text.
fn lowered_by_style(level: &str) -> ([i32; 3], [i32; 2]) {
    let dir = TempDir::new("style-position");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let size = r#"<w:rPr><w:sz w:val="22"/></w:rPr>"#;
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="Low"/><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/>"#,
            r#"</w:numPr>{0}</w:pPr><w:r>{0}<w:t>AB</w:t></w:r></w:p>"#
        ),
        size
    )
    .repeat(3);
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Low"><w:name w:val="Low"/>"#,
            r#"<w:rPr>{}<w:sz w:val="40"/></w:rPr></w:style></w:styles>"#
        ),
        support::W_NS,
        DOWN
    );
    let numbering = format!(
        concat!(
            r#"<w:numbering xmlns:w="{}"><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0">"#,
            r#"<w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="A"/><w:lvlJc w:val="left"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr><w:rPr>{}</w:rPr></w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
        ),
        support::W_NS,
        level
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_numbering(&numbering)
        .with_extra_body(&body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let tops = [0, 1, 2].map(|index| lines[index].baseline_tw.get());
    let runs = &lines[1].runs;
    let offsets = [&runs[0], runs.last().expect("the text")];
    (
        tops.map(|top| top - tops[0]),
        offsets.map(|run| run.baseline_offset_tw.get()),
    )
}

#[test]
fn a_style_position_is_a_share_of_the_style_size() {
    // `sonda167.py`: 6 over 40 are 15%, of the 220 tw line of the text.
    assert_eq!(lowered_by_style(""), ([0, 253, 506], [-33, -33]));
}

#[test]
fn a_level_with_its_own_alignment_leaves_the_marker_on_the_baseline() {
    let level = r#"<w:vertAlign w:val="baseline"/>"#;
    assert_eq!(lowered_by_style(level), ([0, 253, 506], [0, -33]));
}

#[test]
fn a_font_of_east_asia_moves_the_run_by_its_taller_box() {
    // L-CJKLINE (R-02), `sonda671.py`, `sonda672.py`: ascent and descent
    // count 1.27 times when the font declares the Japanese code page.
    let mut font = ttf(&FaceSpec::probe());
    let entry = (12..)
        .step_by(16)
        .find(|&at| &font[at..at + 4] == b"OS/2")
        .expect("the table");
    let start = u32::from_be_bytes(font[entry + 8..entry + 12].try_into().expect("four bytes"));
    font[start as usize + 79] |= 1 << 1;
    let shift = |rpr: &str| lines_of(&font, "", rpr, "AB").1;
    assert_eq!(shift(UP), 75);
    assert_eq!(shift(r#"<w:vertAlign w:val="superscript"/>"#), 94);
    assert_eq!(shift(r#"<w:vertAlign w:val="subscript"/>"#), -24);
}

#[test]
fn a_borrowed_character_moves_by_the_font_of_its_run() {
    // L-CJKLINE (R-02), `sonda671.py`, `sonda672.py`.
    let font = ttf(&FaceSpec::probe());
    for rpr in [UP, r#"<w:vertAlign w:val="superscript"/>"#] {
        let borrowed = lines_of(&font, "", rpr, "注").1;
        assert_eq!(borrowed, lines("", rpr).1, "{rpr}");
    }
}

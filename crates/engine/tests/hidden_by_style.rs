// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-STYLEHIDDEN (R-48, probe 579): text a style hides is not printed,
//! and a paragraph that shows none of it takes no line.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const PLAIN: &str = r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"/>"#;
const HIDDEN: &str = concat!(
    r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
    r#"<w:rPr><w:vanish/></w:rPr></w:style>"#
);

/// The baseline and the number of glyphs of every line of the page.
fn lines(tag: &str, normal: &str, body: &str) -> Vec<(i32, usize)> {
    let style = |kind: &str, id: &str, base: &str, rpr: &str| {
        format!(
            concat!(
                r#"<w:style w:type="{}" w:styleId="{}"><w:basedOn w:val="{}"/>"#,
                r#"<w:rPr>{}</w:rPr></w:style>"#
            ),
            kind, id, base, rpr
        )
    };
    let shown = r#"<w:vanish w:val="0"/>"#;
    let styles = [
        format!(
            concat!(
                r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
                r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:vanish/>"#,
                r#"</w:rPr></w:rPrDefault></w:docDefaults>"#
            ),
            support::W_NS
        ),
        normal.to_string(),
        style("paragraph", "Hidden", "Normal", "<w:vanish/>"),
        style("paragraph", "Child", "Hidden", ""),
        style("paragraph", "Shown", "Hidden", shown),
        // A loop of styles must not hang.
        style("paragraph", "Loop", "Loop", ""),
        style("character", "HiddenText", "", "<w:vanish/>"),
        style("character", "ShownText", "", shown),
        "</w:styles>".to_string(),
    ]
    .concat();
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&[]).with_styles(&styles).with_extra_body(body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = composed.document.pages[0].lines.iter();
    lines
        .map(|line| {
            let glyphs = line.runs.iter().map(|run| run.glyphs.len()).sum();
            (line.baseline_tw.get(), glyphs)
        })
        .collect()
}

fn run(rpr: &str, text: &str) -> String {
    format!("<w:r><w:rPr>{rpr}</w:rPr><w:t>{text}</w:t></w:r>")
}

fn paragraph(style: &str, runs: &str) -> String {
    let style = match style {
        "" => String::new(),
        id => format!(r#"<w:pStyle w:val="{id}"/>"#),
    };
    format!("<w:p><w:pPr>{style}</w:pPr>{runs}</w:p>")
}

/// The glyphs of the lines of `middle` between two plain paragraphs, and
/// how many lines it takes.
fn between(tag: &str, middle: &str) -> (usize, i32) {
    let (first, last) = (run("", "A"), run("", "BB"));
    let body = [paragraph("", &first), middle.into(), paragraph("", &last)].concat();
    let lines = lines(tag, PLAIN, &body);
    let (top, bottom) = (lines[0].0, lines[lines.len() - 1].0);
    let glyphs = lines.iter().map(|line| line.1).sum::<usize>() - 3;
    (glyphs, (bottom - top) / 220 - 1)
}

const HIDDEN_TEXT: &str = r#"<w:rStyle w:val="HiddenText"/>"#;
const SHOWN_TEXT: &str = r#"<w:rStyle w:val="ShownText"/>"#;
const SHOWN: &str = r#"<w:vanish w:val="0"/>"#;

#[test]
fn a_paragraph_hidden_by_its_style_is_gone() {
    for style in ["Hidden", "Child"] {
        let text = paragraph(style, &run("", "ABAB"));
        assert_eq!(between("style-hidden", &text), (0, 0), "{style}");
        assert_eq!(between("style-hidden-empty", &paragraph(style, "")), (0, 0));
    }
    for style in ["Shown", "Loop"] {
        let text = paragraph(style, &run("", "ABAB"));
        assert_eq!(between("style-shown", &text), (4, 1), "{style}");
    }
}

#[test]
fn a_run_that_shows_itself_keeps_the_paragraph() {
    let runs = run(SHOWN, "AB") + &run("", "ABAB");
    assert_eq!(between("run-shown", &paragraph("Hidden", &runs)), (2, 1));
    // The mark too: the line stays, empty.
    let marked = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Hidden"/><w:rPr>{SHOWN}</w:rPr></w:pPr>{}</w:p>"#,
        run("", "ABAB")
    );
    assert_eq!(between("mark-shown", &marked), (0, 1));
}

#[test]
fn a_style_of_the_characters_hides_its_text_only() {
    let runs = run(HIDDEN_TEXT, "ABAB") + &run("", "AB");
    assert_eq!(between("text-hidden", &paragraph("", &runs)), (2, 1));
    let alone = paragraph("", &run(HIDDEN_TEXT, "ABAB"));
    assert_eq!(between("text-hidden-alone", &alone), (0, 1));
    let shown = run(&format!("{HIDDEN_TEXT}{SHOWN}"), "ABAB");
    assert_eq!(between("text-shown", &paragraph("", &shown)), (4, 1));
}

#[test]
fn a_style_of_the_characters_shows_the_text_of_a_hidden_paragraph() {
    let runs = run(HIDDEN_TEXT, "A") + &run(SHOWN_TEXT, "A") + &run("", "ABAB");
    assert_eq!(between("text-over", &paragraph("Hidden", &runs)), (2, 1));
}

#[test]
fn the_default_paragraph_style_hides_the_paragraphs_without_one() {
    let body = paragraph("", &run("", "ABAB")) + &paragraph("Shown", &run("", "AB"));
    let glyphs: Vec<usize> = lines("style-default", HIDDEN, &body)
        .iter()
        .map(|line| line.1)
        .collect();
    assert_eq!(glyphs, [2]);
}

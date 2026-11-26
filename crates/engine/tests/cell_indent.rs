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

//! L1 tests of the paragraph indent inside table cells (task T28l,
//! DOCK-ADV series - ratifica differita alla revisione di serie). The
//! laws come from the T28l passo 0 probes (`TMP\t28\t28l\passo0\
//! verbale-passo0.md`, black-box on the golden master): a cell
//! paragraph threads through the SAME indent law as the body (R-05 +
//! T18a) applied to the cell CONTENT box (cell width minus the
//! resolved margins, T28j law L5):
//!
//! - CI1: `w:ind left` shifts the pen `left` tw from the content-box
//!   left and narrows the thread by the same amount;
//! - CI2: `w:ind right` narrows the thread from the right;
//! - CI3: `w:firstLine` shifts only the first line and narrows its
//!   own box (`firstLine` wins over `hanging`, R-05 D3);
//! - CI4: `w:hanging` extends the first line into the zone and
//!   widens its own box.
//!
//! Fixture arithmetic (probe face at 11 pt: letter 110 tw, space
//! 55 tw, six-letter word 660 tw): one 4000 tw column, default
//! margins 108/108, tblInd 0 - the content box is [720, 4504], the
//! thread 3784 tw = 5 words + 4 spaces (3520) per line, 6 words
//! (4235) do not fit. Every placed origin carries the +2 twips bias
//! of the T22g emission law.
//!
//! RED stage: runtime - `compose_cell_paragraph` breaks at the full
//! box width and places every line at the box left (the T18a point 4
//! amendment: the corpus vocabulary carries no `w:ind` inside a
//! cell), so every expectation below observes that behavior instead.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// `n` six-letter words separated by single spaces.
fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
}

/// One cell paragraph with a raw `w:ind` and one probe run.
fn para(ind: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>{ind}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        ind = ind,
        text = text,
    )
}

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing; the default table
/// style carries the corpus margins (tblInd 0, cellMar 0/108/0/108).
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
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// Composes one borderless 4000 tw table whose single cell holds the
/// given paragraph.
fn compose(dir: &TempDir, paragraph: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"{paragraph}</w:tc></w:tr></w:tbl>"#,
        ),
        paragraph = paragraph,
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn left_indent_shifts_the_cell_pen_and_thread() {
    // CI1 (the ATT2 root cause, `w:ind left="142"`): the pen moves to
    // 828 + 142 = 970 (plus the bias; the T28x-d styleless edge law
    // moved the content box from 720 to margin + cellMar = 828) and the thread narrows to 3642
    // tw - still 5 words + 4 spaces (3520), so 10 words break 5/5 on
    // two lines, every line at the same pen.
    let dir = TempDir::new("cell-left142");
    let composed = compose(&dir, &para(r#"<w:ind w:left="142"/>"#, &words(10)));
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2, "5 + 5 words on two lines");
    for line in lines {
        assert_eq!(
            line.runs[0].x_tw.get(),
            972,
            "the pen sits at the content box plus the indent (plus the bias)"
        );
    }
    assert_eq!(lines[0].runs[0].glyphs.len(), 34, "5 words + 4 spaces");
}

#[test]
fn left_indent_narrows_the_cell_wrap() {
    // CI1 with a wide indent: left=800 moves the pen to 1628 (plus
    // the bias, the T28x-d box at 828) and narrows the thread to 2984 tw - 4 words + 3
    // spaces (2805) fit, 5 (3520) do not - so 10 words break 4/4/2.
    let dir = TempDir::new("cell-left800");
    let composed = compose(&dir, &para(r#"<w:ind w:left="800"/>"#, &words(10)));
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3, "4 + 4 + 2 words on three lines");
    for line in lines {
        assert_eq!(
            line.runs[0].x_tw.get(),
            1630,
            "the pen sits at box + 800 + bias"
        );
    }
    assert_eq!(lines[0].runs[0].glyphs.len(), 27, "4 words + 3 spaces");
}

#[test]
fn right_indent_narrows_the_cell_wrap_from_the_right() {
    // CI2 (the cellind2 probe): right=800 keeps the pen at the box
    // left (plus the bias) and narrows the thread to 2984 tw - 10
    // words break 4/4/2 with the pen unmoved.
    let dir = TempDir::new("cell-right800");
    let composed = compose(&dir, &para(r#"<w:ind w:right="800"/>"#, &words(10)));
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3, "4 + 4 + 2 words on three lines");
    for line in lines {
        assert_eq!(
            line.runs[0].x_tw.get(),
            830,
            "the pen stays at the box left"
        );
    }
    assert_eq!(lines[0].runs[0].glyphs.len(), 27, "4 words + 3 spaces");
}

#[test]
fn first_line_indents_only_the_first_cell_line() {
    // CI3 (the cellind probe): firstLine=800 shifts ONLY the first
    // line to 1628 (plus the bias, the T28x-d box at 828) inside its own 2984 tw box (4
    // words); the wrapped lines sit at the box left (plus the bias)
    // on the full 3784 tw thread (5 words) - 10 words break 4/5/1.
    let dir = TempDir::new("cell-firstline");
    let composed = compose(&dir, &para(r#"<w:ind w:firstLine="800"/>"#, &words(10)));
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3, "4 + 5 + 1 words on three lines");
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        1630,
        "the first line sits at box + firstLine + bias"
    );
    assert_eq!(lines[0].runs[0].glyphs.len(), 27, "4 words + 3 spaces");
    for line in &lines[1..] {
        assert_eq!(
            line.runs[0].x_tw.get(),
            830,
            "the wrapped lines sit at the box left"
        );
    }
    assert_eq!(lines[1].runs[0].glyphs.len(), 34, "5 words + 4 spaces");
}

#[test]
fn hanging_extends_the_first_cell_line_into_the_zone() {
    // CI4 (the cellind probe): left=400 hanging=1000 - the first line
    // boxes at 828 + 400 - 1000 = 228 (plus the bias, the T28x-d box) on a 4384 tw
    // thread (6 words + 5 spaces = 4235), the wrapped lines at 1228
    // (plus the bias) on 3384 tw (4 words) - 10 words break 6/4.
    // (Fixture correction: the first-line width is
    // box - left + hanging - the zone is the indent area, the frozen
    // body law of `first_line_indent.rs` - so `left == hanging` can
    // never push the first line past the content box.)
    let dir = TempDir::new("cell-hanging");
    let composed = compose(
        &dir,
        &para(r#"<w:ind w:left="400" w:hanging="1000"/>"#, &words(10)),
    );
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2, "6 + 4 words on two lines");
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        230,
        "the first line reaches into the zone up to box + left - hanging + bias"
    );
    assert_eq!(lines[0].runs[0].glyphs.len(), 41, "6 words + 5 spaces");
    assert_eq!(
        lines[1].runs[0].x_tw.get(),
        1230,
        "the wrapped line sits at box + left + bias"
    );
    assert_eq!(lines[1].runs[0].glyphs.len(), 27, "4 words + 3 spaces");
}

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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the hard LINE break inside a TABLE CELL (G3 batch 13,
//! law L-BRCELL, the diag-c6 verbale family F1 -
//! `TMP\g3\diag-c6\verbale.md` par.2): a `w:br` without `w:type`
//! (textWrapping) inside a cell paragraph closes the cell's line -
//! the text after it starts a new line at the thread box, the body's
//! own T18b law mirrored to `compose_cell_paragraph` (the cell walk
//! already splits the segments at the break; it only forgot to clear
//! the inline graft state, so the post-break unit GRAFTED onto the
//! previous line whenever it fit). The measured defect: the L2-019
//! pro-forma renders `Frequency:Weekly,` as ONE fused word where
//! LibreOffice draws two lines (`Frequency:`@77.8,683.9 and
//! `Weekly,`@77.8,697.7), the block below riding one line lower.
//!
//! Census (`TMP\g3\brcell-impl\census.txt`): 31 G3 docs / 491
//! instances (top L4-149 x266, L4-137 x125, L2-019 x1), ZERO on the
//! certified 128 (corpus 78 + laundered 50) - the certified gates are
//! immune by construction.
//!
//! Fixture arithmetic: the Grigliatabella cell is 4000 tw wide with
//! 108 tw side margins -> the content box is 3784 tw = 189.2 pt; the
//! probe face advances 5.5 pt per letter and 2.75 pt per space at
//! 11 pt, so PRETXT (6 letters) = 33 pt and POSTTXT (7) = 38.5 pt:
//! joined they measure 71.5 pt and FIT the box (the fused defect),
//! with the law they ride two lines.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the cell fixtures: docDefaults probe face at
/// 11 pt, the Grigliatabella grid with zero-spacing cell paragraphs.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Grigliatabella">"#,
            r#"<w:name w:val="Table Grid"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// One 1x1 table whose cell paragraph is `pre` + a hard line break +
/// `post`, with the raw `ppr` on the paragraph.
fn br_table(ppr: &str, pre: &str, post: &str) -> String {
    let cell_para = format!(
        concat!(
            r#"<w:p><w:pPr>{ppr}<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{pre}</w:t></w:r>"#,
            r#"<w:r>{rpr}<w:br/></w:r>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{post}</w:t></w:r></w:p>"#,
        ),
        ppr = ppr,
        rpr = RPR,
        pre = pre,
        post = post,
    );
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"</w:tbl>"#,
        ),
        cell_para
    )
}

/// One 1x1 table whose cell paragraph is a single text run (the
/// natural-wrap control: the same cell, no break).
fn plain_table(text: &str) -> String {
    let cell_para = format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        rpr = RPR,
        text = text,
    );
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="4000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"</w:tbl>"#,
        ),
        cell_para
    )
}

/// Composes `body` (raw table XML) on the page.
fn compose(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: Vec::new(),
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: Vec::new(),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// Total glyphs of a line across its runs.
fn glyph_count(line: &pdf_out::RenderLine) -> usize {
    line.runs.iter().map(|run| run.glyphs.len()).sum()
}

/// `n` six-letter words separated by single spaces.
fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
}

#[test]
fn br_in_cell_breaks_the_line() {
    // The core law: PRETXT + br + POSTTXT. Joined they measure
    // 71.5 pt and FIT the 189.2 pt box, so the defect (the uncleaned
    // graft state) fuses them into ONE line of 13 glyphs; with the
    // law the line closes at the br: two lines at the cell's content
    // box, 6 glyphs then 7.
    let dir = TempDir::new("brcell-core");
    let composed = compose(&dir, &br_table("", "PRETXT", "POSTTXT"));
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2, "the br closes the cell line");
    assert_eq!(glyph_count(&lines[0]), 6, "PRETXT on the first line");
    assert_eq!(glyph_count(&lines[1]), 7, "POSTTXT on the second line");
    assert_eq!(
        lines[1].runs[0].x_tw.get(),
        lines[0].runs[0].x_tw.get(),
        "both lines sit at the cell's content box"
    );
}

#[test]
fn post_br_line_resumes_the_thread_box() {
    // The T18a law meets the cell br: `left=567 hanging=567` boxes
    // the first line at the content box and the thread 567 tw right
    // of it; the unit after the br resumes the THREAD (the
    // first-line box belongs to the paragraph's first line only).
    let dir = TempDir::new("brcell-thread");
    let composed = compose(
        &dir,
        &br_table(
            r#"<w:ind w:left="567" w:hanging="567"/>"#,
            "PRETXT",
            "POSTTXT",
        ),
    );
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[1].runs[0].x_tw.get() - lines[0].runs[0].x_tw.get(),
        567,
        "the line after the br resumes the thread box"
    );
}

#[test]
fn the_br_line_steps_like_a_wrapped_line() {
    // The verbale's measured-baseline pin: the metrics of the line
    // after the br are the line's own - the br fixture's baseline
    // step equals the step of a NATURAL wrap in the same cell (same
    // font, same rule). Six words measure 208.75 pt > 189.2, so the
    // control wraps 5 + 1 words onto two lines.
    let wrap_dir = TempDir::new("brcell-wrap");
    let wrap = compose(&wrap_dir, &plain_table(&words(6)));
    let wrap_lines = &wrap.document.pages[0].lines;
    assert_eq!(wrap_lines.len(), 2, "the control wraps 5 + 1 words");
    let wrap_step = wrap_lines[1].baseline_tw.get() - wrap_lines[0].baseline_tw.get();

    let br_dir = TempDir::new("brcell-step");
    let broken = compose(&br_dir, &br_table("", "PRETXT", "POSTTXT"));
    let br_lines = &broken.document.pages[0].lines;
    assert_eq!(br_lines.len(), 2);
    let br_step = br_lines[1].baseline_tw.get() - br_lines[0].baseline_tw.get();
    assert_eq!(
        br_step, wrap_step,
        "the br line steps exactly like a wrapped line: {br_step} vs {wrap_step}"
    );
}

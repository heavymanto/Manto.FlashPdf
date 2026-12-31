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

//! L1 tests of the hard line break (task T18b, campaign «50 uguali»,
//! cause C2 of the T18 passo-0 diagnosis - the frozen `br-line` class
//! of the lines-L3 gate): a `w:br` without `w:type` (textWrapping,
//! the Shift+Enter of the signature blocks) closes the line there -
//! the text after it starts a new line at the thread box, like a
//! wrapped line, NOT at the first-line box (the T18a law: the
//! first-line box belongs to the paragraph's first line only).
//!
//! Sub-laws pinned by consistency and declared as lacunae (the corpus
//! census `TMP\t18\t18b\census-br.txt` found 11 br-line paragraphs,
//! all mid-paragraph signature blocks: zero trailing, zero justified,
//! so the gates cannot observe these):
//! - a TRAILING br-line places one empty line (the pilcrow step of an
//!   empty unit), like the reference renders an empty last line;
//! - the line before a br-line of a justified paragraph fills the box,
//!   unless the document sets `w:doNotExpandShiftReturn` (L-SHIFTRETURN,
//!   R-05); the line before an embedded page break stays exempt;
//! - `w:br type="column"` keeps the T10 space mirror (out of
//!   vocabulary, control test below).
//!
//! A br-line never closes the page (only `w:br type="page"` does,
//! R-12 D8).
//!
//! Fixture arithmetic (same as the T18a suite): page width 5000 tw,
//! margins 720 -> the column is 3560 tw = 178.0 pt; the probe face
//! advances 5.5 pt per letter and 2.75 pt per space at 11 pt, so
//! `k` six-letter words with `k - 1` spaces measure `33k + 2.75(k -
//! 1)` pt: 5 words = 176.0, 4 = 140.25, 3 = 104.5, 2 = 68.75. With
//! `w:ind w:left="567" w:hanging="567"` the first line boxes at the
//! column (178.0 pt, x 720) and the thread is 149.65 pt (x 1287).

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// Page width chosen for small arithmetic (margins stay 720).
const PAGE_W: i32 = 5000;

/// `n` six-letter words separated by single spaces.
fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
}

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// One paragraph with a raw `w:pPr`, a text run, one hard break of
/// `kind` (the raw `w:br` element) and a second text run.
fn para_br(ppr: &str, kind: &str, pre: &str, post: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>{ppr}</w:pPr>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{pre}</w:t></w:r>"#,
            r#"<w:r>{rpr}{br}</w:r>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{post}</w:t></w:r></w:p>"#,
        ),
        ppr = ppr,
        rpr = RPR,
        br = kind,
        pre = pre,
        post = post,
    )
}

/// One paragraph with a raw `w:pPr`, a text run and a trailing hard
/// break of `kind`.
fn para_trailing_br(ppr: &str, kind: &str, pre: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>{ppr}</w:pPr>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{pre}</w:t></w:r>"#,
            r#"<w:r>{rpr}{br}</w:r></w:p>"#,
        ),
        ppr = ppr,
        rpr = RPR,
        br = kind,
        pre = pre,
    )
}

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing.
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

/// Composes `body` (raw paragraph XML) on the narrow fixture page.
fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    compose_with(dir, body, "")
}

/// The same with the `w:compat` content of the settings.
fn compose_with(dir: &TempDir, body: &str, compat: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_settings(&format!(
            r#"<w:settings xmlns:w="{}"><w:compat>{compat}</w:compat></w:settings>"#,
            support::W_NS
        ));
    spec.page = (PAGE_W, 16838);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// Sum of the glyph advances of a line, in pt.
fn advance_sum(line: &pdf_out::RenderLine) -> f64 {
    line.runs
        .iter()
        .flat_map(|run| &run.glyphs)
        .map(|glyph| glyph.advance_pt)
        .sum()
}

/// Total glyphs of a line across its runs (a joined line carries one
/// run per source run; a law-state line carries one).
fn glyph_count(line: &pdf_out::RenderLine) -> usize {
    line.runs.iter().map(|run| run.glyphs.len()).sum()
}

/// The plain `w:br` (no `w:type`): textWrapping.
const BR: &str = r#"<w:br/>"#;

#[test]
fn br_line_breaks_the_line_end_to_end() {
    // The core law: 2 words + br + 2 words. Joined (the current space
    // mirror) the four words fit one line (140.25 pt <= 178.0); with
    // the law the line closes at the br: two lines of 13 glyphs each
    // (2 words = 12 letters + 1 space, the br itself contributes no
    // glyph), both at the column (plus the T22g +2 bias), and the
    // page does NOT close.
    let dir = TempDir::new("br-core");
    let body = para_br("", BR, &words(2), &words(2));
    let composed = compose(&dir, &body);
    assert_eq!(
        composed.document.pages.len(),
        1,
        "a br-line never closes the page"
    );
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2, "the line closes at the br");
    for line in lines {
        assert_eq!(line.runs[0].x_tw.get(), 722, "both lines sit at the column");
        assert_eq!(
            line.runs[0].glyphs.len(),
            13,
            "2 words = 12 letters + 1 space, no glyph for the br"
        );
    }
}

#[test]
fn br_line_resumes_the_thread_box_not_the_first_line() {
    // The T18a law meets the br: `left=567 hanging=567` gives the
    // first line the column box (178.0 pt, x 722 with the T22g bias)
    // and the thread 149.65 pt (x 1289). Four words before the br fit
    // the first box (140.25); the unit after the br breaks at the
    // THREAD - four words (140.25 <= 149.65) on one line at x 1289.
    // Joined, the eight words would wrap 5 + 3 (the second line
    // carrying 20 glyphs, not 27).
    let dir = TempDir::new("br-thread");
    let body = para_br(
        r#"<w:ind w:left="567" w:hanging="567"/>"#,
        BR,
        &words(4),
        &words(4),
    );
    let composed = compose(&dir, &body);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        722,
        "the first line keeps the first box"
    );
    assert_eq!(lines[0].runs[0].glyphs.len(), 27, "4 words before the br");
    assert_eq!(
        lines[1].runs[0].x_tw.get(),
        1289,
        "the line after the br resumes the thread box"
    );
    assert_eq!(
        lines[1].runs[0].glyphs.len(),
        27,
        "4 words after the br, not the 3 a joined wrap would give"
    );
}

#[test]
fn text_before_br_wraps_first_when_too_long() {
    // The unit before the br wraps on its own: with the hanging
    // fixture 10 words break 5 (first box) + 4 + 1 (thread), then the
    // br closes the last line and the 2 words after it form one more
    // line at the thread. Joined, the 12 words would wrap 5 + 4 + 3.
    let dir = TempDir::new("br-wrap");
    let body = para_br(
        r#"<w:ind w:left="567" w:hanging="567"/>"#,
        BR,
        &words(10),
        &words(2),
    );
    let composed = compose(&dir, &body);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 4, "5 + 4 + 1 wrapped, then the post-br line");
    let expected = [(722, 34), (1289, 27), (1289, 6), (1289, 13)];
    for (line, (x, glyphs)) in lines.iter().zip(expected) {
        assert_eq!(line.runs[0].x_tw.get(), x);
        assert_eq!(line.runs[0].glyphs.len(), glyphs);
    }
}

#[test]
fn trailing_br_line_places_an_empty_line() {
    // A trailing br-line closes the line and the paragraph ends on an
    // empty unit: one pilcrow step, no visible glyph (Word-faithful;
    // declared lacuna - the corpus has no trailing br-line). Joined
    // today the trailing space keeps everything on one line.
    let dir = TempDir::new("br-trailing");
    let body = para_trailing_br("", BR, &words(2));
    let composed = compose(&dir, &body);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2, "the text line plus the empty closing line");
    assert_eq!(lines[0].runs[0].glyphs.len(), 13);
    assert!(
        lines[1].runs.iter().all(|run| run.glyphs.is_empty()),
        "the empty line carries no glyph"
    );
}

/// The widths of the lines of the first page.
fn widths(composed: &engine::Composed) -> Vec<f64> {
    let lines = &composed.document.pages[0].lines;
    lines.iter().map(advance_sum).collect()
}

fn justified_br() -> String {
    para_br(r#"<w:jc w:val="both"/>"#, BR, &words(2), &words(2))
}

#[test]
fn justified_line_before_br_fills_the_box() {
    // `sonda677.py`: the 68.75 pt of 2 words grow to the 178 pt column, the
    // last line of the paragraph keeps its own width. The placement floors
    // the glyphs, hence the tolerance.
    let dir = TempDir::new("br-justify");
    let widths = widths(&compose(&dir, &justified_br()));
    assert_eq!(widths.len(), 2);
    assert!((widths[0] - 178.0).abs() < 0.6, "got {}", widths[0]);
    assert!((widths[1] - 68.75).abs() < 1e-6, "got {}", widths[1]);
}

#[test]
fn the_blank_before_the_br_takes_no_share() {
    let dir = TempDir::new("br-justify-blank");
    let pre = format!("{} ", words(2));
    let body = para_br(r#"<w:jc w:val="both"/>"#, BR, &pre, &words(2));
    let composed = compose(&dir, &body);
    let line = &composed.document.pages[0].lines[0];
    let glyphs: Vec<f64> = line.runs[0].glyphs.iter().map(|g| g.advance_pt).collect();
    let drawn: f64 = glyphs[..13].iter().sum();
    assert!((drawn - 178.0).abs() < 0.6, "got {drawn}");
}

#[test]
fn the_document_can_forbid_the_stretch() {
    let dir = TempDir::new("br-justify-off");
    for (compat, stretched) in [
        ("<w:doNotExpandShiftReturn/>", false),
        (r#"<w:doNotExpandShiftReturn w:val="1"/>"#, false),
        (r#"<w:doNotExpandShiftReturn w:val="0"/>"#, true),
    ] {
        let widths = widths(&compose_with(&dir, &justified_br(), compat));
        assert_eq!(widths[0] > 100.0, stretched, "{compat}: {}", widths[0]);
    }
}

#[test]
fn justified_line_before_a_page_break_is_not_stretched() {
    let dir = TempDir::new("br-justify-page");
    let page = r#"<w:br w:type="page"/>"#;
    let body = para_br(r#"<w:jc w:val="both"/>"#, page, &words(2), &words(2));
    let widths = widths(&compose(&dir, &body));
    assert!((widths[0] - 68.75).abs() < 1e-6, "got {}", widths[0]);
}

#[test]
fn a_cell_stretches_the_line_before_br_too() {
    let dir = TempDir::new("br-justify-cell");
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="3000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:tc>"#,
            r#"<w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl><w:p/>"#
        ),
        justified_br()
    );
    let composed = compose(&dir, &body);
    let page = &composed.document.pages[0];
    let cell = page.lines.iter().map(advance_sum);
    let widths: Vec<f64> = cell.collect();
    assert!(widths[0] > 100.0, "got {}", widths[0]);
    assert!((widths[1] - 68.75).abs() < 1e-6, "got {}", widths[1]);
}

#[test]
fn column_break_in_a_single_column_closes_the_page() {
    // L-COLW, measured on LibreOffice 26.2 (`TMP\l-likert-final\probe`,
    // sonda colbreak vs plain): in a single-column section
    // `w:br type="column"` is a PAGE break - "AAA <br column> BBB"
    // puts BBB on page 2, while the same text without the break keeps
    // "AAA BBB" on one line. The break is structure, not text: no
    // mirror space joins the halves, so the post words open the next
    // page at its top.
    let dir = TempDir::new("br-column");
    let body = para_br(r#""#, r#"<w:br w:type="column"/>"#, &words(2), &words(2));
    let composed = compose(&dir, &body);
    let pages = &composed.document.pages;
    assert_eq!(
        pages.len(),
        2,
        "the column break closes the single column's page"
    );
    assert_eq!(
        glyph_count(&pages[0].lines[0]),
        13,
        "the pre-break words fill page 1 alone: 12 letters + 1 trailing space, no mirrored break space"
    );
    assert_eq!(
        glyph_count(&pages[1].lines[0]),
        13,
        "the post-break words open page 2: 12 letters + 1 trailing space"
    );
}

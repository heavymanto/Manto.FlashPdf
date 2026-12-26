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

//! L1 tests of the first-line/hanging indent geometry (task T18a,
//! campaign «50 uguali», rule R-05 par. 4.3 - the f-05 lacuna
//! declared at T12): a paragraph's first line owns its own box -
//! `left - hanging` (a thread widened by `hanging`) or
//! `left + firstLine` (narrowed, and `firstLine` wins over `hanging`,
//! R-05 D3) - and the breaking follows it: the first line breaks
//! against the first-line width, the following lines against the
//! thread (I-05 amendment `break_lines_with`, ratifica differita).
//!
//! The numbering discriminator (I-08 amendment, ratifica differita):
//! a paragraph whose numbering is effective - a numId defined in
//! `word/numbering.xml`, bullet levels included - keeps the T16
//! marker-zone law (the level `hanging` is the marker zone, the text
//! stays at `left` on every line); only a paragraph without effective
//! numbering shifts its first line.
//!
//! Fixture arithmetic: page width 5000 tw, margins 720 -> the column
//! is 3560 tw = 178.0 pt; the probe face advances 5.5 pt per letter
//! and 2.75 pt per space at 11 pt, so a 6-letter word is 33 pt and
//! `k` words with `k - 1` spaces measure `33k + 2.75(k - 1)` pt:
//! 5 words = 176.0, 4 words = 140.25, 3 words = 104.5. With
//! `w:ind w:left="567" w:hanging="567"` the thread is 2993 tw =
//! 149.65 pt and the first line boxes at the column (178.0 pt):
//! first line 5 words, following lines 4.
//!
//! T22g regeneration: every placed origin carries the +2 twips bias
//! of the LO emission law (the glyphs are law-neutral, so only the
//! origins and the stretched sum move).

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// Page width chosen for small arithmetic (margins stay 720).
const PAGE_W: i32 = 5000;

/// `n` six-letter words separated by single spaces.
fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
}

/// One paragraph with a raw `w:pPr` inner XML and one probe run.
fn para(ppr: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>{ppr}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        ppr = ppr,
        text = text,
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

/// The bullet-only numbering fixture: level 0 of abstract 8 counts
/// as a bullet with `left=720 hanging=360`, numId 12 defined.
fn bullet_numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="8">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="o"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="12"><w:abstractNumId w:val="8"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

/// Composes `body` (raw paragraph XML) on the narrow fixture page.
fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    spec = spec.with_narrow_page(PAGE_W);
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

#[test]
fn hanging_pulls_the_first_line_into_the_zone() {
    // R-05 par. 4.3: `left=567 hanging=567` - the first line boxes at
    // the column (x 720, width 178.0 pt -> 5 words), the following
    // lines at the thread (x 1287, width 149.65 pt -> 4 words). The
    // wrap point moves with the box: 10 words break 5/4/1.
    let dir = TempDir::new("hanging-first");
    let body = para(r#"<w:ind w:left="567" w:hanging="567"/>"#, &words(10));
    let composed = compose(&dir, &body);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3, "5 + 4 + 1 words on three lines");
    assert_eq!(lines[0].runs.len(), 1);
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        722,
        "the first line sits at the column (plus the T22g bias)"
    );
    assert_eq!(
        lines[0].runs[0].glyphs.len(),
        34,
        "5 words = 30 letters + 4 spaces"
    );
    assert_eq!(
        lines[1].runs[0].x_tw.get(),
        1289,
        "the second line sits at left (plus the bias)"
    );
    assert_eq!(
        lines[1].runs[0].glyphs.len(),
        27,
        "4 words = 24 letters + 3 spaces"
    );
    assert_eq!(lines[2].runs[0].x_tw.get(), 1289);
    assert_eq!(lines[2].runs[0].glyphs.len(), 6);
}

#[test]
fn first_line_pushes_right_and_wins_over_hanging() {
    // R-05 D3: `firstLine` wins over `hanging` when both are present.
    // left=567 firstLine=567 (hanging=1134 ignored): the first line
    // boxes at left+firstLine (x 1854, width 121.3 pt -> 3 words),
    // the following lines at the thread (x 1287 -> 4 words).
    let dir = TempDir::new("firstline-wins");
    let body = para(
        r#"<w:ind w:left="567" w:firstLine="567" w:hanging="1134"/>"#,
        &words(8),
    );
    let composed = compose(&dir, &body);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3, "3 + 4 + 1 words on three lines");
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        1856,
        "the first line sits at left + firstLine (plus the bias)"
    );
    assert_eq!(
        lines[0].runs[0].glyphs.len(),
        20,
        "3 words = 18 letters + 2 spaces"
    );
    assert_eq!(lines[1].runs[0].x_tw.get(), 1289);
    assert_eq!(
        lines[1].runs[0].glyphs.len(),
        27,
        "4 words = 24 letters + 3 spaces"
    );
    assert_eq!(lines[2].runs[0].x_tw.get(), 1289);
    assert_eq!(lines[2].runs[0].glyphs.len(), 6);
}

#[test]
fn paragraph_without_indent_keeps_one_box() {
    // Control: no indent, one box for every line - 10 words at the
    // full column (178.0 pt) break 5/5, every line at the margin.
    let dir = TempDir::new("plain-control");
    let body = para("", &words(10));
    let composed = compose(&dir, &body);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 2);
    for line in lines {
        assert_eq!(line.runs[0].x_tw.get(), 722);
        assert_eq!(line.runs[0].glyphs.len(), 34);
    }
}

#[test]
fn effective_numbering_keeps_the_marker_zone_law() {
    // The I-08 amendment discriminator: a bullet paragraph (numId 12
    // defined, level left=720 hanging=360) does NOT shift its first
    // line - the level `hanging` is the marker zone of the T16 law,
    // the text stays at `left` (1440) on every line. The thread is
    // 2840 tw = 142.0 pt, so 10 words break 4/4/2.
    let dir = TempDir::new("bullet-zone");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = para(
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="12"/></w:numPr>"#,
        &words(10),
    );
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_numbering(&bullet_numbering());
    spec = spec.with_narrow_page(PAGE_W);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");

    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3, "4 + 4 + 2 words on three lines");
    // T28i (law B1): the bullet marker now renders - a run of its
    // own in the hanging zone (720 + 720 - 360 + the T22g bias)
    // riding the first line, the text staying at the level left.
    assert_eq!(lines[0].runs.len(), 2, "the marker rides the first line");
    assert_eq!(
        lines[0].runs[0].x_tw.get(),
        1082,
        "the marker sits in the zone"
    );
    assert_eq!(
        lines[0].runs[1].x_tw.get(),
        1442,
        "the first-line text stays at left"
    );
    assert_eq!(lines[0].runs[1].glyphs.len(), 27);
    for line in &lines[1..] {
        assert_eq!(
            line.runs[0].x_tw.get(),
            1442,
            "every wrapped line sits at the level left (plus the bias)"
        );
    }
}

#[test]
fn page_break_segment_resumes_the_thread_box() {
    // The first-line box belongs to the first line of the FIRST
    // segment: after an embedded page break the lines box and break
    // at the thread again. Five words before the break (one line at
    // the first box, x 720), eight after (two lines 4/4 at x 1287).
    let dir = TempDir::new("break-segment");
    let rpr = concat!(
        r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
    );
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:ind w:left="567" w:hanging="567"/></w:pPr>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{}</w:t></w:r>"#,
            r#"<w:r>{rpr}<w:br w:type="page"/></w:r>"#,
            r#"<w:r>{rpr}<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        words(5),
        words(8),
        rpr = rpr,
    );
    let composed = compose(&dir, &body);
    let first = &composed.document.pages[0].lines;
    assert_eq!(first.len(), 1, "the pre-break segment fits one line");
    assert_eq!(first[0].runs[0].x_tw.get(), 722);
    assert_eq!(
        first[0].runs[0].glyphs.len(),
        34,
        "5 words on the first box"
    );
    let second = &composed.document.pages[1].lines;
    assert_eq!(
        second.len(),
        2,
        "the post-break segment breaks at the thread"
    );
    for line in second {
        assert_eq!(line.runs[0].x_tw.get(), 1289);
        assert_eq!(line.runs[0].glyphs.len(), 27);
    }
}

#[test]
fn justified_first_line_stretches_against_the_first_box() {
    // The `w:jc` law meets the first-line box: a justified first
    // line of 5 words (176.0 pt) stretches its 4 spaces to fill the
    // 178.0 pt first box; the closing line of the paragraph is
    // exempt (R-03 `ParagraphEnd`) and keeps its natural 33.0 pt.
    let dir = TempDir::new("justify-first");
    let body = para(
        concat!(
            r#"<w:ind w:left="567" w:hanging="567"/>"#,
            r#"<w:jc w:val="both"/>"#,
        ),
        &words(10),
    );
    let composed = compose(&dir, &body);
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].runs[0].x_tw.get(), 722);
    // T22g: the e-rule gives N = 3520, e = floor(41/4) = 10 split
    // 5/5 per gap; the emitted sum is 26*5.5 + 4*5.742 + 4*2.992 =
    // 177.936 pt (the per-mille law drifts a hair under the box,
    // like the golden master).
    assert!(
        (advance_sum(&lines[0]) - 177.936).abs() < 1e-6,
        "the first line stretches to the first box, got {}",
        advance_sum(&lines[0])
    );
    assert!(
        (advance_sum(&lines[2]) - 33.0).abs() < 1e-6,
        "the closing line keeps its natural width, got {}",
        advance_sum(&lines[2])
    );
}

/// A level with `left=720 firstLine=360` (L4-093 abstract 6, level 0),
/// numId 13 defined - a paragraph that overrides it with a direct hanging.
fn firstline_level_numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="6">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:firstLine="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="13"><w:abstractNumId w:val="6"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

#[test]
fn direct_hanging_replaces_the_inherited_first_line() {
    // L4-093 (55 paragraphs): the level carries `firstLine=360`, the
    // paragraph a direct `hanging=360`. The direct hanging replaces the
    // level's firstLine (golden: marker at left-hanging, text at left),
    // so the first line sits one hanging left of the thread.
    let dir = TempDir::new("direct-hanging-level");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = para(
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="13"/></w:numPr><w:ind w:hanging="360"/>"#,
        &words(10),
    );
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_numbering(&firstline_level_numbering());
    spec = spec.with_narrow_page(PAGE_W);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    assert!(lines.len() >= 2, "the paragraph wraps");
    assert_eq!(
        lines[1].runs[0].x_tw.get() - lines[0].runs[0].x_tw.get(),
        360,
        "the first line sits one hanging left of the thread"
    );
}

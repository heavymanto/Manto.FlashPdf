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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the `w:pageBreakBefore` feed through the engine (G3
//! batch 1, law L-PBB of `TMP\g3\diag-pagina\verbale.md`): the direct
//! declaration in `w:pPr` (the L4-165/L4-166 shape) and the
//! style-declared flag (the L5-199 shape: TOCHeading carries it in
//! the style, not in the paragraph) both travel the cascade into the
//! paginator's page opening. The paginator law itself has its own
//! suite in `layout` (tests/page_break_before.rs); here only the
//! composition contract, end to end on the probe face.
//!
//! Measured ground (the verbale): LibreOffice honors both shapes -
//! without the three flags of L4-165 it renders 11 pages (our exact
//! current count, the flag is parsed but not consumed); with them 13.
//!
//! RED stage: runtime - both documents compose to ONE page today
//! (the flag is dropped on the floor by the `ParagraphFlow`
//! construction of compose.rs).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The fixture styles: a default Normal plus a `BreakBefore` style
/// carrying `w:pageBreakBefore` in its `w:pPr` (the TOCHeading shape
/// of L5-199 - the flag lives in the STYLE, the paragraph only
/// references it).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="BreakBefore">"#,
            r#"<w:name w:val="Break Before"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:pageBreakBefore/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One body paragraph at 11 pt on the probe face, with the given
/// raw `w:pPr` inner XML (a style reference or the direct flag).
fn para(ppr: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        ppr, text,
    )
}

/// Two one-line paragraphs that trivially fit ONE A4 page (the
/// fixture-validity ground: without the law the document is a single
/// page, so a 2-page outcome can only come from the flag).
fn compose_two(dir: &TempDir, second_ppr: &str) -> engine::Composed {
    write_probe_font(dir);
    let body = para("", "First") + &para(second_ppr, "Second");
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn direct_page_break_before_opens_a_new_page() {
    // The L4-165 shape: `<w:pageBreakBefore/>` directly in the
    // paragraph's own `w:pPr`. "Second" must open page 2 and anchor
    // at the same text-top baseline as "First" (page top 720 + A 176
    // = 896 tw on the A4 fixture with 720-tw margins).
    let dir = TempDir::new("pbb-direct");
    let composed = compose_two(&dir, r#"<w:pageBreakBefore/>"#);
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 2, "the direct flag opens a new page");
    assert_eq!(pages[0].lines.len(), 1);
    assert_eq!(
        pages[1].lines.len(),
        1,
        "the flagged paragraph is alone on page 2"
    );
    assert_eq!(
        pages[1].lines[0].baseline_tw.get(),
        pages[0].lines[0].baseline_tw.get(),
        "page 2 anchors at the plain text-top baseline"
    );
}

#[test]
fn style_declared_page_break_before_opens_a_new_page() {
    // The L5-199 shape: the paragraph carries NO direct flag, only
    // `<w:pStyle w:val="BreakBefore"/>` - the flag must arrive
    // through the style cascade (docx-styles already resolves it;
    // only the engine feed is missing).
    let dir = TempDir::new("pbb-style");
    let composed = compose_two(&dir, r#"<w:pStyle w:val="BreakBefore"/>"#);
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 2, "the style-declared flag opens a new page");
    assert_eq!(pages[0].lines.len(), 1);
    assert_eq!(pages[1].lines.len(), 1);
    assert_eq!(
        pages[1].lines[0].baseline_tw.get(),
        pages[0].lines[0].baseline_tw.get(),
        "page 2 anchors at the plain text-top baseline"
    );
}

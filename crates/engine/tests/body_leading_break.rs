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

//! L1 tests of the leading hard page break in the BODY (G3 batch 1,
//! law L-BRSEG of `TMP\g3\diag-pagina\verbale.md`): the mirror of
//! the T28r cell law (`engine\tests\cell_break.rs`) on the body
//! flow. A paragraph that OPENS with `w:br type="page"` and whose
//! first (empty) segment does not fit the current page must not cost
//! an intermediate page for the empty segment alone: the break opens
//! the new page and the content follows there.
//!
//! Measured ground (the verbale, L4-167-phs398): the cover ends at
//! 732.5 pt of a 734.4-pt text area - 1.9 pt free, the empty segment
//! (~16 pt) does not fit. We move the segment to a page of its own
//! and then the break closes THAT page: a ghost page "ii" (footer
//! only) and the TOC on page 3 (64 pages vs LibreOffice's 63, which
//! puts the TOC directly on page 2).
//!
//! Fixture geometry (probe face 11 pt: A=176, D=44, single=220,
//! extra auto-276 = 33; docDefaults after=200 line=276; A4 with
//! 720-tw margins, text bottom 16118): the paragraph boundary is
//! 220 + 33 + 200 = 453 tw, so 34 one-line filler paragraphs fill
//! page 1 (last baseline 15845, bottom edge 15889, 229 tw free) and
//! the next unit cannot fit - the same 34-filler shape of the
//! verified T28r fixture.
//!
//! RED stage: runtime - the body walk emits the pilcrow of the empty
//! leading segment (`compose_segment` -> `walk.pilcrow`) and flags it
//! `page_break_after`, so the near-full fixture renders THREE pages
//! today (ghost page in the middle) and the roomy fixture carries a
//! phantom third line on page 1.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The T28r corpus styles (`cell_break.rs` verbatim, table styles
/// trimmed): probe docDefaults with after=200 / line=276 auto - the
/// spacing that makes the 34 fillers fill page 1 exactly.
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
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// The final paragraph, optionally opening with the hard page break
/// before TXTOBJ (the L4-167 TOCHead shape: the break leads a full
/// paragraph).
fn final_para(with_break: bool) -> String {
    let br = if with_break {
        r#"<w:r><w:br w:type="page"/></w:r>"#
    } else {
        ""
    };
    format!(
        concat!(
            r#"<w:p>{}"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">TXTOBJ</w:t></w:r></w:p>"#,
        ),
        br,
    )
}

/// `filler` one-line body paragraphs, then the final paragraph
/// (broken or plain). With 34 fillers page 1 is full (the next unit
/// cannot fit); with 2 there is plenty of room.
fn fixture(dir: &TempDir, fillers: usize, with_break: bool) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body: Vec<String> = (0..fillers).map(|i| para(&format!("B{i:02}"))).collect();
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: body,
            extra_body: final_para(with_break),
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

/// Every text-line baseline of the last page, sorted.
fn last_page_baselines(composed: &Composed) -> Vec<i32> {
    let mut v: Vec<i32> = composed
        .document
        .pages
        .last()
        .expect("at least one page")
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    v.sort();
    v
}

#[test]
fn a_leading_page_break_near_the_bottom_opens_the_page_the_content_follows() {
    // Law L-BRSEG (the L4-167 shape): page 1 filled to 229 tw free,
    // the empty leading segment does not fit - the break must open
    // page 2 with the content following there, NEVER an intermediate
    // page for the empty segment alone. Today the phantom segment
    // rides onto page 2 and the break closes it: THREE pages.
    let plain = TempDir::new("bodybr-nobr");
    let broken = TempDir::new("bodybr-br");
    let plain_composed = fixture(&plain, 34, false);
    let broken_composed = fixture(&broken, 34, true);
    assert_eq!(
        plain_composed.document.pages.len(),
        2,
        "fixture validity: the 34 fillers fill page 1, the paragraph opens page 2 by fit"
    );
    assert_eq!(
        broken_composed.document.pages.len(),
        2,
        "no ghost page between the filler page and the opened page (today: 3)"
    );
    assert_eq!(
        last_page_baselines(&broken_composed),
        last_page_baselines(&plain_composed),
        "the content follows on the opened page at the natural text-top baseline"
    );
}

#[test]
fn a_leading_page_break_with_room_costs_no_phantom_line() {
    // Law L-BRSEG, the room side: with space left on page 1 the
    // break still opens page 2 (a GREEN that simply drops the break
    // would keep TXTOBJ on page 1) AND the empty leading segment
    // costs no line: page 1 keeps exactly the two fillers. Today the
    // pilcrow of the empty segment places on page 1 (a phantom third
    // line) before the break closes it.
    let dir = TempDir::new("bodybr-room");
    let composed = fixture(&dir, 2, true);
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 2, "the break opens page 2 even with room");
    assert_eq!(
        pages[0].lines.len(),
        2,
        "no phantom line for the empty leading segment on page 1 (today: 3)"
    );
    assert_eq!(pages[1].lines.len(), 1);
    assert_eq!(
        pages[1].lines[0].baseline_tw.get(),
        pages[0].lines[0].baseline_tw.get(),
        "TXTOBJ anchors at the plain text-top baseline of page 2"
    );
}

#[test]
fn without_the_break_the_paragraph_opens_page_two_naturally() {
    // Control (passes today): the same near-full fixture without the
    // break - the paragraph opens page 2 by fit alone, one line at
    // the text-top baseline. The fixture-validity ground of the
    // first test.
    let dir = TempDir::new("bodybr-ctrl");
    let composed = fixture(&dir, 34, false);
    let pages = &composed.document.pages;
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[1].lines.len(), 1);
    assert_eq!(last_page_baselines(&composed), vec![896]);
}

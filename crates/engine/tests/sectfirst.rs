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

//! L-SECTFIRST (G3 campaign, law B3 of the hf/txbx verbale
//! `TMP\g3\diag-hftxbx\verbale.md`, refined by the black-box sondas
//! `TMP\g3\engine-laws\sonda-sectfirst*.py` and the re-reading of the
//! verbale's own t1/t2 artifacts):
//!
//! - the FIRST (`w:titlePg`) slot activates only on the page a
//!   section OPENS through the document start or a `nextPage` break
//!   (the document's first section always honors `titlePg` - a
//!   `continuous` declaration on it is inert, the real L4-161
//!   shape). A `continuous` section NEVER activates the first slot,
//!   not even when its content starts at a page top or a hard break
//!   opens a page inside it (t2: the H3 first header never renders,
//!   the D pages after the hard break carry D's DEFAULT);
//! - the page's header follows the section whose PAGE STYLE an
//!   EXPLICIT boundary established: the document start, a `nextPage`
//!   section break, a hard page break or `w:pageBreakBefore` (the
//!   style becomes the section live at the break). A `continuous`
//!   section switch never changes it - neither mid-page (the L-WT5
//!   opener law) nor at a natural page boundary (the sonda: A's
//!   default persists through the whole run of a mid-page
//!   continuous B; the v2 variant: even when B's content starts
//!   exactly at a page top, A's default persists), and the pages
//!   after a continuous start keep the previous style until the
//!   next explicit boundary (t2: the D default enters only at the
//!   page the hard break before "Section 5" opens, five pages after
//!   D's start).
//!
//! The fixture (four sections, probe face, 70 lines per page): A
//! (first, `continuous`-declared, titlePg) fills 30 lines of p1;
//! B (`continuous`, titlePg) starts mid-p1 and runs to mid-p2; C
//! (`nextPage`) fills 30 lines of p3; D (`continuous`, titlePg)
//! starts mid-p3 and carries a hard page break. Every slot is a
//! header of its own size, so the page's header identifies by the
//! first line's run size: AF 10, AD 11, BF 12, BD 13, CD 14,
//! DF 15, DD 16 pt.
//!
//! Expected: p1 = AF (the document start honors A's titlePg), p2 =
//! AD (the natural boundary keeps A's style through B's run), p3 =
//! CD (the nextPage break), p4 = DD (the hard break inside the
//! continuous D switches the style to D's DEFAULT - never D's
//! first).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One header part: the probe face at the slot's own size (the page
/// header identifies by its run size).
fn header(half_points: u32) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">"#,
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"<w:rPr><w:sz w:val="{}"/><w:szCs w:val="{}"/></w:rPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="{}"/><w:szCs w:val="{}"/></w:rPr>"#,
            r#"<w:t>H</w:t></w:r></w:p></w:hdr>"#,
        ),
        support::W_NS,
        half_points,
        half_points,
        half_points,
        half_points,
    )
}

/// One body paragraph: probe face, one line.
fn para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"<w:rPr><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text,
    )
}

/// `n` filler paragraphs.
fn lines(tag: &str, n: usize) -> String {
    (0..n).map(|i| para(&format!("{tag}{i:03}"))).collect()
}

fn sectpr(first: Option<&str>, default: &str, kind: &str, title_pg: bool) -> String {
    let refs = match first {
        Some(first) => format!(
            concat!(
                r#"<w:headerReference w:type="first" r:id="{}"/>"#,
                r#"<w:headerReference w:type="default" r:id="{}"/>"#,
            ),
            first, default,
        ),
        None => format!(
            r#"<w:headerReference w:type="default" r:id="{}"/>"#,
            default
        ),
    };
    format!(
        concat!(
            r#"<w:sectPr>{}"#,
            r#"<w:type w:val="{}"/>"#,
            r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/>{}"#,
            r#"</w:sectPr>"#,
        ),
        refs,
        kind,
        if title_pg { "<w:titlePg/>" } else { "" },
    )
}

/// A paragraph carrying an inline sectPr (the section's closing
/// paragraph).
fn closing_para(text: &str, sectpr: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"<w:rPr><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>{}"#,
            r#"</w:pPr><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        sectpr, text,
    )
}

/// The hard-break paragraph of section D: the break closes p3, the
/// trailing text opens p4.
fn break_para() -> String {
    concat!(
        r#"<w:p><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
        r#"<w:rPr><w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:pPr>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
        r#"<w:t>prima</w:t><w:br w:type="page"/><w:t>dopo</w:t></w:r></w:p>"#,
    )
    .to_string()
}

fn spec() -> DocxSpec {
    let body = format!(
        "{}{}{}{}{}{}",
        // A: 29 fillers + the closing paragraph = 30 lines of p1.
        lines("a", 29),
        closing_para("afine", &sectpr(Some("rIdH1"), "rIdH2", "continuous", true)),
        // B (continuous): 99 fillers + the closing paragraph = 100
        // lines - 40 close p1, 60 land on p2 (mid-page).
        lines("b", 99),
        closing_para("bfine", &sectpr(Some("rIdH3"), "rIdH4", "continuous", true)),
        // C (nextPage): 29 fillers + the closing paragraph = 30
        // lines of p3 (mid-page).
        lines("c", 29),
        closing_para("cfine", &sectpr(None, "rIdH5", "nextPage", false)),
        // D (continuous): 10 lines close p3's tail, the hard break
        // opens p4, 30 more lines ride it.
    ) + &lines("d", 10)
        + &break_para()
        + &lines("e", 29);
    DocxSpec::a4(&[])
        .with_styles(&styles())
        .with_header(&header(20)) // rIdH1: A-first, 10 pt
        .with_header(&header(22)) // rIdH2: A-default, 11 pt
        .with_header(&header(24)) // rIdH3: B-first, 12 pt
        .with_header(&header(26)) // rIdH4: B-default, 13 pt
        .with_header(&header(28)) // rIdH5: C-default, 14 pt
        .with_header(&header(30)) // rIdH6: D-first, 15 pt
        .with_header(&header(32)) // rIdH7: D-default, 16 pt
        .with_extra_body(&body)
        .with_sectpr(&sectpr(Some("rIdH6"), "rIdH7", "continuous", true))
}

fn compose(dir: &TempDir) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(&spec()));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The run size of a page's header line (the first line - the
/// header baseline sits above the body zone).
fn header_size(page: &pdf_out::RenderPage) -> f64 {
    page.lines
        .first()
        .and_then(|line| line.runs.first())
        .map(|run| run.size_pt)
        .unwrap_or(0.0)
}

#[test]
fn the_first_slot_and_the_page_style_follow_the_explicit_boundaries() {
    let dir = TempDir::new("sectfirst");
    let composed = compose(&dir);
    let pages = &composed.document.pages;
    assert_eq!(
        pages.len(),
        4,
        "four pages: 70 lines each, D's break opens p4"
    );
    // p1: the document start opens it with A - A's titlePg is
    // honored (the continuous declaration on the FIRST section is
    // inert), so the FIRST header renders.
    assert_eq!(header_size(&pages[0]), 10.0, "p1 carries A-first");
    // p2: the NATURAL boundary keeps A's page style through B's
    // whole run (the continuous section never claims it) - A's
    // DEFAULT, never B's first.
    assert_eq!(header_size(&pages[1]), 11.0, "p2 carries A-default");
    // p3: the nextPage break of C opens it - C's default.
    assert_eq!(header_size(&pages[2]), 14.0, "p3 carries C-default");
    // p4: the HARD BREAK inside the continuous D opens it with D
    // live - D's DEFAULT (a continuous section never activates its
    // first slot).
    assert_eq!(header_size(&pages[3]), 16.0, "p4 carries D-default");
}

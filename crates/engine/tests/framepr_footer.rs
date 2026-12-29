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

//! L1 tests of the `w:framePr` paragraph frame inside a FOOTER part
//! (L-DIAG-093-B, measured black-box on the LO golden master of the
//! G3 document L4-093, verbale `TMP\diag-093\verbale-giro3.md`):
//!
//! - a footer paragraph whose frame is `wrap="around"` with
//!   `vAnchor="text"` and `hAnchor="margin"` is taken OUT of the
//!   footer flow: it reserves no line of the footer stack;
//! - its x follows `xAlign`: `right` puts the frame's right edge on
//!   the right margin (the golden page number at x 499,4 pt);
//! - its baseline is shared with the NEXT paragraph of the part (the
//!   golden 38,5 pt against 38,6 pt): the frame has no line of its
//!   own;
//! - without the frame the same number is a flow line and the
//!   footer grows (the noframe twin, 40 pages in LO against the 41
//!   of the unmodelled frame).

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the T20a fixture (docDefaults Probe 11 pt,
/// after=0, an empty default paragraph style).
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

/// One footer paragraph: an optional frame, then the run `text`.
fn footer_para(frame: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        frame, text
    )
}

/// A footer part holding the given paragraphs in order.
fn footer_xml(paragraphs: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:ftr xmlns:w="{}" xmlns:r="{}">{}</w:ftr>"#,
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        paragraphs,
    )
}

/// Two body pages of "corpo" words, the footer part and its sectPr.
fn compose_fixture(dir: &TempDir, part_xml: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body: Vec<&str> = (0..150).map(|_| "corpo").collect();
    let mut spec = DocxSpec::a4(&body)
        .with_styles(&styles())
        .with_sectpr(&sectpr());
    spec.hf_parts
        .push(("word/footer1.xml".to_string(), part_xml.to_string()));
    spec.footer_refs.push("footer1.xml".to_string());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn sectpr() -> String {
    concat!(
        r#"<w:sectPr><w:footerReference w:type="default" r:id="rIdF1"/>"#,
        r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1440" w:right="720" w:bottom="1440" w:left="720""#,
        r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
    )
    .to_string()
}

/// The footer frame of the L4-093 shape: around / text / margin /
/// xAlign right. The word fits its width: a narrower frame breaks it, as
/// in LibreOffice (`sonda558.py`).
const FRAME_RIGHT: &str = r#"<w:framePr w:w="2000" w:h="300" w:wrap="around" w:vAnchor="text" w:hAnchor="margin" w:xAlign="right" w:y="1"/>"#;

/// The footer lines of page 0: the lines below the body's last
/// baseline (the footer is the bottom-anchored stack). The body
/// fixture fills the first page, so the footer is the tail of
/// `lines` on the page's bottom band.
fn footer_lines(composed: &Composed) -> Vec<&pdf_out::RenderLine> {
    let page = &composed.document.pages[0];
    let footer_top = page.height_tw.get() * 9 / 10;
    page.lines
        .iter()
        .filter(|line| line.baseline_tw.get() > footer_top)
        .collect()
}

/// Baseline (twips) of the footer line carrying `glyphs` glyphs. The
/// fixture strings have distinct lengths ("after" 5, "PAGENUM" 7), so
/// the glyph count identifies the line by its content, never by a
/// position tolerance.
fn footer_baseline_of(composed: &Composed, glyphs: usize) -> Option<i32> {
    footer_lines(composed)
        .into_iter()
        .find(|line| line.runs.iter().any(|run| run.glyphs.len() == glyphs))
        .map(|line| line.baseline_tw.get())
}

/// X origin (twips) of the first run of the footer line carrying
/// `glyphs` glyphs.
fn footer_x_of(composed: &Composed, glyphs: usize) -> Option<i32> {
    footer_lines(composed)
        .into_iter()
        .flat_map(|line| line.runs.iter())
        .find(|run| run.glyphs.len() == glyphs)
        .map(|run| run.x_tw.get())
}

#[test]
fn a_footer_frame_leaves_the_footer_flow_and_reserves_no_height() {
    // The frame paragraph and a plain "after" paragraph: the stack
    // holds ONE line (the "after" line), as if the frame were absent.
    let dir = TempDir::new("framepr-footer-height");
    let with_frame = compose_fixture(
        &dir,
        &footer_xml(&format!(
            "{}{}",
            footer_para(FRAME_RIGHT, "PAGENUM"),
            footer_para("", "after")
        )),
    );
    let dir2 = TempDir::new("framepr-footer-noframe");
    let without_frame = compose_fixture(&dir2, &footer_xml(&footer_para("", "after")));
    assert_eq!(with_frame.decision, FallbackDecision::Convert);
    assert_eq!(
        with_frame.document.pages.len(),
        without_frame.document.pages.len(),
        "the out-of-flow frame must not change the page count"
    );
    let mut with_bl: Vec<i32> = footer_lines(&with_frame)
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    let mut without_bl: Vec<i32> = footer_lines(&without_frame)
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    // The number stands its `w:y`, one twip, below the "after" line.
    let own = with_bl.iter().max().copied().expect("the footer");
    with_bl.retain(|baseline| *baseline != own);
    assert_eq!(Some(&(own - 1)), without_bl.iter().max());
    with_bl.sort_unstable();
    with_bl.dedup();
    without_bl.sort_unstable();
    without_bl.dedup();
    assert_eq!(
        with_bl, without_bl,
        "the frame paragraph must not occupy a footer baseline of its own"
    );
}

#[test]
fn a_footer_frame_sits_on_the_right_margin_and_shares_the_next_baseline() {
    // xAlign right: the frame's right edge meets the right margin
    // (page 11906 - 720 = 11186 tw). The number shares the baseline
    // of the next paragraph "ends", found by its glyph count: the
    // body words are all "corpo" (5 glyphs), so 4 is unique to the
    // footer.
    let dir = TempDir::new("framepr-footer-right");
    let composed = compose_fixture(
        &dir,
        &footer_xml(&format!(
            "{}{}",
            footer_para(FRAME_RIGHT, "PAGENUM"),
            footer_para("", "ends")
        )),
    );
    let after_bl = footer_baseline_of(&composed, 4).expect("the 'ends' paragraph is composed");
    let num_bl = footer_baseline_of(&composed, 7).expect("the frame number is composed");
    assert_eq!(
        num_bl,
        after_bl + 1,
        "the frame number stands its `w:y` below the next paragraph"
    );
    let right_edge = footer_x_of(&composed, 7).expect("the number run exists");
    assert!(
        right_edge > 6_000,
        "the frame number sits on the right half of the page, got {right_edge}"
    );
    assert!(
        (right_edge - (11_186 - 2_000)).abs() < 40,
        "the frame's left edge sits 2000 tw left of the right margin, got {right_edge}"
    );
}

const FRAME_RIGHT_NO_WIDTH: &str =
    r#"<w:framePr w:wrap="around" w:vAnchor="text" w:hAnchor="margin" w:xAlign="right" w:y="1"/>"#;

#[test]
fn a_footer_frame_without_width_hugs_its_content_on_the_right_margin() {
    // Without `w:w` the frame is as wide as its content (LO, probe_frame):
    // its right edge meets the right margin, so the number run starts
    // well right of the left margin (90 pt = 1800 tw).
    let dir = TempDir::new("framepr-footer-no-width");
    let composed = compose_fixture(
        &dir,
        &footer_xml(&format!(
            "{}{}",
            footer_para(FRAME_RIGHT_NO_WIDTH, "PAGENUM"),
            footer_para("", "ends")
        )),
    );
    let number_x = footer_x_of(&composed, 7).expect("the number run exists");
    assert!(
        number_x > 6_000,
        "the frame number hugs the right margin, not the left one, got {number_x}"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the floating-table placement inside header/footer
//! parts (DOCX-NEW campaign, causa 16, law L-PARTTBLFLOAT): a part
//! table whose `w:tblpPr` carries `vertAnchor="text"` and no
//! `w:horzAnchor` ESCAPES the part's text stack. The measured law
//! (`TMP\docx-new\probe_c16_law*.py`, the L3-27 footer golden):
//!
//! - the anchor paragraph composes ALONE (the c15 footer law, the
//!   header stack law) - the float consumes no stack space;
//! - the table's TOP sits at the anchor paragraph's LINE TOP plus
//!   `tblpY` (probes v7/v11: the rows grow below an immovable top);
//! - the table's BORDER sits at the anchor text left minus the FIRST
//!   cell margin plus `tblpX` (probe v13: tblpX shifts the border
//!   linearly) - the float's CONTENT aligns with the anchor
//!   paragraph's text;
//! - without an anchor paragraph the float renders NOTHING (probe
//!   v4: LO drops the table when the part has no paragraph).
//!
//! The probe-face numbers, frozen by the T20a fixtures: A = 176 and
//! D = 44 at 11 pt; header anchor 360, footer anchor 16478. A4 with
//! the 720 tw margins: the filo starts at 720. The fixture grid is
//! [4000, 4000] with the declared cell margins 0/108/0/108: the
//! float's border sits at 720 - 108 = 612, the first cell's content
//! box at 612 + 108 = 720 (the anchor text left), the runs at the
//! +2 tw emission calibration - 722 and 4722.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderPage;

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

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

fn text_run(text: &str) -> String {
    format!(
        r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#,
        RPR, text
    )
}

/// One floating fixture table (`vertAnchor="text"`, no horzAnchor)
/// followed by the anchor paragraph.
fn float_table_and_paragraph(tblppr: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{tblppr}"#,
            r#"<w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/>"#,
            r#"<w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p>{}</w:p></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p>{}</w:p></w:tc>"#,
            r#"</w:tr></w:tbl>"#,
            r#"<w:p>{}</w:p>"#,
        ),
        text_run("aaaa"),
        text_run("bbbb"),
        text_run("coda"),
        tblppr = tblppr,
    )
}

fn part(root: &str, inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:{root} xmlns:w="{}">{inner}</w:{root}>"#,
        support::W_NS
    )
}

fn base(paragraphs: &[&str]) -> DocxSpec {
    DocxSpec::a4(paragraphs).with_styles(&styles())
}

fn compose(dir: &TempDir, spec: &DocxSpec) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn xs_at(page: &RenderPage, baseline: i32) -> Vec<i32> {
    page.lines
        .iter()
        .filter(|line| line.baseline_tw.get() == baseline)
        .map(|line| {
            line.runs
                .first()
                .unwrap_or_else(|| panic!("a line at {baseline} carries no run"))
                .x_tw
                .get()
        })
        .collect()
}

#[test]
fn footer_float_escapes_the_stack_and_anchors_on_the_line_top() {
    // The L3-27 law: the paragraph bottom-anchors ALONE (c15:
    // 16478 - 44 = 16434) and the table floats with its top at the
    // paragraph's line top plus tblpY = 16258 + 1 = 16259, so the
    // cell line anchors at 16259 + 176 = 16435 - ONE twip BELOW the
    // paragraph baseline, not stacked above it. The border sits at
    // 720 - 108 = 612, the cell contents at 722 and 4722 (the
    // float's content aligned with the anchor text).
    let dir = TempDir::new("part-tblfloat-ftr");
    let footer = part(
        "ftr",
        &float_table_and_paragraph(r#"<w:tblpPr w:vertAnchor="text" w:tblpY="1"/>"#),
    );
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the part float discharges every honest reason"
    );
    let page = &composed.document.pages[0];
    assert_eq!(
        xs_at(page, 16434),
        vec![722],
        "the anchor paragraph bottom-anchors alone (c15)"
    );
    assert_eq!(
        xs_at(page, 16435),
        vec![722, 4722],
        "the float's cell lines: top at the anchor line top + tblpY"
    );
}

#[test]
fn header_float_anchors_on_the_header_line_top() {
    // The L4-95 shape: a HEADER float with a negative tblpY. The
    // paragraph anchors at 360 + 176 = 536 (the header law), its
    // line top is 360, the float top 360 - 27 = 333 and the cell
    // line at 333 + 176 = 509.
    let dir = TempDir::new("part-tblfloat-hdr");
    let header = part(
        "hdr",
        &float_table_and_paragraph(r#"<w:tblpPr w:vertAnchor="text" w:tblpY="-27"/>"#),
    );
    let spec = base(&["Corpo"]).with_header(&header);
    let composed = compose(&dir, &spec);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let page = &composed.document.pages[0];
    assert_eq!(xs_at(page, 536), vec![722], "the anchor paragraph");
    assert_eq!(
        xs_at(page, 509),
        vec![722, 4722],
        "the float: header line top 360 + tblpY -27"
    );
}

#[test]
fn float_without_an_anchor_paragraph_renders_nothing() {
    // Probe v4: LO drops the table when the part carries no
    // paragraph to anchor it - the float never resolves and the
    // part stays empty (no line in the footer zone).
    let dir = TempDir::new("part-tblfloat-noanchor");
    let table_only = float_table_and_paragraph(r#"<w:tblpPr w:vertAnchor="text" w:tblpY="1"/>"#)
        .rsplit_once("</w:tbl>")
        .map(|(head, _)| format!("{head}</w:tbl>"))
        .expect("the fixture splits");
    let footer = part("ftr", &table_only);
    let spec = base(&["Corpo"]).with_footer(&footer);
    let composed = compose(&dir, &spec);
    let page = &composed.document.pages[0];
    assert!(
        page.lines
            .iter()
            .all(|line| line.baseline_tw.get() < 1000),
        "no line in the footer zone without an anchor paragraph"
    );
}

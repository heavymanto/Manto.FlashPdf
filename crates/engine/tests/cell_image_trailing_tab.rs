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

//! L1 test of the trailing-tab law in a cell image row (L-SSIM-077).
//!
//! A cell paragraph holding an inline image followed by a run that is only
//! a tab with no post text (the L4-077 shape, no declared stops) must not
//! open a line of its own: LibreOffice ignores the isolated tab, and the
//! row costs the image line alone - the same rows as the no-tab twin.
//!
//! RED stage: runtime - today the tab segment mirrors to a space and
//! composes its own line.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The cell-space styles: docDefaults (Probe 11 pt, after=200,
/// line=276), the Grigliatabella chain with the cell pPr rhythm.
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
            r#"</w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One inline drawing referencing `embed` (3000 x 1500 tw).
fn inline_drawing(embed: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Immagine 1"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="immagine.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{}"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r>"#,
        ),
        embed
    )
}

/// One in-vocabulary single-cell table (grid 4675) carrying `content`.
fn table_with_cell(content: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4675"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        content
    )
}

/// The image followed by `tail` runs, all in one cell paragraph.
fn image_paragraph(embed: &str, tail: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{}{}</w:p>"#,
        ),
        inline_drawing(embed),
        tail
    )
}

fn compose_baselines(tail: &str) -> Vec<i32> {
    let dir = TempDir::new("cell-image-trailing-tab");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = table_with_cell(&image_paragraph("rIdMedia1", tail));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: body,
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: vec![("word/media/image1.png".to_string(), flat_png(6, 3, 2, 0x7B))],
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn a_trailing_tab_after_a_cell_image_owns_no_line() {
    let without_tab = compose_baselines("");
    let with_tab = compose_baselines(r#"<w:r><w:tab/></w:r>"#);
    assert_eq!(
        with_tab, without_tab,
        "the isolated trailing tab opens no line - the rows match the no-tab twin"
    );
}

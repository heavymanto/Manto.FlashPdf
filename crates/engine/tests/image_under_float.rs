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

//! L-RIGHE-242 (engine half): an inline image paragraph that follows a
//! PAGE-anchored top-level floating table must not land on the float's
//! footprint. Calibrated on the real letter's geometry (golden master
//! L6-242): text area bottom 785 pt (A4, 1134 tw margins), the table's
//! footprint ends near 761 pt, the residual under it on page 1 is about
//! 24 pt, the figure is 394 x 594 pt. The golden keeps the figure whole
//! on page 2; the render kept it on page 1 over the table.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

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

/// A page-anchored top-level table (tblpY 2101 = 105 pt below the page
/// top) of `rows` rows, each an exact 320 tw row (16 pt).
fn page_table(rows: usize) -> String {
    let row = |i: usize| {
        format!(
            concat!(
                r#"<w:tr><w:trPr><w:trHeight w:val="320" w:hRule="exact"/></w:trPr>"#,
                r#"<w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            ),
            para(&format!("R{i}")),
        )
    };
    let body: String = (0..rows).map(row).collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>"#,
            r#"<w:tblpPr w:leftFromText="141" w:rightFromText="141" w:vertAnchor="page""#,
            r#" w:horzAnchor="margin" w:tblpY="2101"/>"#,
            r#"<w:tblW w:w="9000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>{}</w:tbl>"#,
        ),
        body
    )
}

/// The inline figure paragraph, the letter's extent (394 x 594 pt).
fn figure_paragraph() -> String {
    concat!(
        r#"<w:p><w:r><w:drawing>"#,
        r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
        r#"<wp:extent cx="5008678" cy="7547877"/>"#,
        r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
        r#"<wp:docPr id="1" name="Figura 1"/>"#,
        r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
        r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="figura.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
        r#"<pic:blipFill><a:blip r:embed="rIdMedia1"/>"#,
        r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
        r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="5008678" cy="7547877"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
        r#"</pic:pic></a:graphicData></a:graphic>"#,
        r#"</wp:inline></w:drawing></w:r></w:p>"#,
    )
    .to_string()
}

fn compose(body: &str, dir: &TempDir) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec {
        paragraphs: vec!["Body text".to_string()],
        extra_body: body.to_string(),
        styles_xml: Some(styles()),
        media: vec![("word/media/image1.png".to_string(), flat_png(6, 3, 2, 0x7B))],
        sectpr: Some(
            concat!(
                r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
                r#"<w:pgMar w:top="1134" w:right="1134" w:bottom="1134" w:left="1134""#,
                r#" w:header="709" w:footer="709" w:gutter="0"/></w:sectPr>"#,
            )
            .to_string(),
        ),
        ..DocxSpec::a4(&[])
    };
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The page indices that carry an inline image line.
fn image_pages(composed: &Composed) -> Vec<usize> {
    composed
        .document
        .pages
        .iter()
        .enumerate()
        .filter(|(_, page)| page.lines.iter().any(|line| !line.images.is_empty()))
        .map(|(index, _)| index)
        .collect()
}

#[test]
fn the_figure_after_a_page_float_does_not_overlay_it() {
    let dir = TempDir::new("image-under-float");
    let body = format!(
        "{}{}{}",
        page_table(41),
        para("Table caption"),
        figure_paragraph()
    );
    let composed = compose(&body, &dir);
    assert_eq!(
        image_pages(&composed),
        vec![1],
        "the 594 pt figure does not fit the residual under the page float: it opens page 2"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-HFTBLINK (R-33): a table of a header or footer paints its borders and
//! cell fills exactly like a table of the body. Carriers L4-120, L5-209.

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::RenderTable;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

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

/// A table of two rows, two cells each: a bottom border, an inner
/// vertical one and one shaded cell.
fn table(last: &str) -> String {
    let cell = |shd: &str, text: &str| {
        format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>{}</w:tcPr>"#,
                r#"<w:p><w:r><w:t>{}</w:t></w:r>{}</w:p></w:tc>"#
            ),
            shd, text, last
        )
    };
    let shd = r#"<w:shd w:val="clear" w:color="auto" w:fill="D9D9D9"/>"#;
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblLayout w:type="fixed"/><w:tblBorders>"#,
            r#"<w:bottom w:val="single" w:sz="18" w:space="0" w:color="808080"/>"#,
            r#"<w:insideV w:val="single" w:sz="8" w:space="0" w:color="FF0000"/>"#,
            r#"</w:tblBorders></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#
        ),
        cell(shd, "AB"),
        cell("", "CD"),
        cell("", "EF"),
        cell("", "AB")
    )
}

/// The painted tables of every page. The top margin and the header anchor
/// share one height, so a table opens at the same place in both.
fn painted(header: Option<&str>, body: &str) -> Vec<Vec<RenderTable>> {
    let dir = TempDir::new("hf-table-borders");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles());
    let mut reference = "";
    if let Some(content) = header {
        spec = spec.with_header(&format!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}">{content}<w:p/></w:hdr>"#,
            support::W_NS
        ));
        reference = r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#;
    }
    spec = spec.with_extra_body(body).with_sectpr(&format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="360" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#
        ),
        reference
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
    .document
    .pages
    .into_iter()
    .map(|page| page.tables)
    .collect()
}

const PAGES: &str = r#"<w:p><w:r><w:br w:type="page"/></w:r></w:p><w:p/>"#;

#[test]
fn a_header_table_paints_like_a_body_table() {
    let body = painted(None, &format!("{}<w:p/>", table("")));
    assert_eq!(body[0].len(), 1);
    assert_eq!(body[0][0].fills.len(), 1);
    assert!(!body[0][0].horizontals.is_empty() && !body[0][0].verticals.is_empty());
    let pages = painted(Some(&table("")), PAGES);
    assert_eq!(pages.len(), 2);
    for page in &pages {
        assert_eq!(page, &body[0], "every page carries the table once");
    }
}

#[test]
fn a_header_table_with_a_page_number_paints_on_every_page() {
    let field = concat!(
        r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r>"#,
        r#"<w:r><w:instrText xml:space="preserve"> PAGE </w:instrText></w:r>"#,
        r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#
    );
    let pages = painted(Some(&table(field)), PAGES);
    assert_eq!(pages.len(), 2);
    for page in &pages {
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].fills.len(), 1);
    }
}

/// The first baseline of the body below a header made of one bordered
/// row and an empty paragraph.
fn body_top(size: u32) -> i32 {
    let dir = TempDir::new("hf-table-bottom");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let header = format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}"><w:tbl><w:tblPr>"#,
            r#"<w:tblLayout w:type="fixed"/><w:tblBorders>"#,
            r#"<w:bottom w:val="single" w:sz="{}" w:space="0" w:color="808080"/>"#,
            r#"</w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:t>AB</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/></w:hdr>"#
        ),
        support::W_NS,
        size
    );
    let spec = DocxSpec::a4(&["CD"])
        .with_styles(&styles())
        .with_header(&header)
        .with_sectpr(concat!(
            r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>"#,
            r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="360" w:right="720""#,
            r#" w:bottom="720" w:left="720" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#
        ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let deepest = lines.iter().filter(|line| !line.runs.is_empty());
    deepest
        .map(|line| line.baseline_tw.get())
        .max()
        .expect("the body has a line")
}

#[test]
fn the_bottom_border_of_a_header_table_pushes_the_body_down() {
    // L-HFTBOTTOM (R-33, probe 130; the real L4-120): the whole pen of
    // the last border counts - 10 tw at sz 4, 45 at 18, 120 at 48.
    let grown = |size| body_top(size) - body_top(0);
    assert_eq!([grown(4), grown(18), grown(48)], [10, 45, 120]);
}

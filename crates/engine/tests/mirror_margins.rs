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

//! L-MIRROR (R-12): with `w:mirrorMargins` the pages of the even side swap
//! their left and right margins (`sonda695.py`).

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::RenderPage;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const LEFT: i32 = 2000;
const RIGHT: i32 = 700;

fn root(tag: &str, inner: &str) -> String {
    format!(
        r#"<?xml version="1.0"?><w:{tag} xmlns:w="{}">{inner}</w:{tag}>"#,
        support::W_NS
    )
}

fn frame(anchor: &str, y: i32) -> String {
    format!(
        r#"<w:p><w:pPr><w:framePr w:w="2000" w:h="400" w:hRule="exact" w:wrap="around" w:vAnchor="page" w:hAnchor="{anchor}" w:x="3000" w:y="{y}"/></w:pPr><w:r><w:t>cornice</w:t></w:r></w:p>"#
    )
}

fn pages(settings: &str, second_section: &str) -> Vec<RenderPage> {
    let dir = TempDir::new("mirror");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let margins = format!(
        r#"<w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1400" w:right="{RIGHT}" w:bottom="1400" w:left="{LEFT}" w:header="600" w:footer="600" w:gutter="0"/>"#
    );
    let text =
        |inner: &str| format!(r#"<w:p><w:pPr>{inner}</w:pPr><w:r><w:t>testo</w:t></w:r></w:p>"#);
    let table = r#"<w:tbl><w:tblPr><w:tblW w:w="3000" w:type="dxa"/><w:tblBorders><w:top w:val="single" w:sz="8"/><w:left w:val="single" w:sz="8"/></w:tblBorders></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/><w:shd w:val="clear" w:fill="FF0000"/></w:tcPr><w:p><w:r><w:t>cella</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
    let rule = r#"<w:pBdr><w:bottom w:val="single" w:sz="8" w:space="1"/></w:pBdr>"#;
    let body: String = (0..2)
        .map(|page| {
            let opens = if page > 0 { "<w:pageBreakBefore/>" } else { "" };
            [
                text(opens),
                text(rule),
                table.to_string(),
                frame("page", 9000),
                frame("margin", 11000),
                text(""),
            ]
            .concat()
        })
        .collect();
    let body = if second_section.is_empty() {
        body
    } else {
        format!(
            r#"{body}<w:p><w:pPr><w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>{margins}</w:sectPr></w:pPr></w:p>{}"#,
            text("")
        )
    };
    let header = text("");
    let spec = DocxSpec::a4(&["prima"])
        .with_extra_body(&body)
        .with_styles(&root(
            "styles",
            r#"<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>"#,
        ))
        .with_settings(&root("settings", settings))
        .with_header(&root("hdr", &header))
        .with_sectpr(&format!(
            r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>{second_section}{margins}</w:sectPr>"#
        ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine
        .compose(&docx)
        .expect("the fixture composes")
        .document
        .pages
}

/// The left edges of everything on a page that follows the margins, and
/// those of the boxes, top to bottom.
fn edges(page: &RenderPage) -> (Vec<i32>, Vec<i32>) {
    let mut moving: Vec<(i32, i32)> = Vec::new();
    for line in &page.lines {
        moving.extend(
            line.runs
                .iter()
                .map(|run| (line.baseline_tw.get(), run.x_tw.get())),
        );
    }
    for rule in &page.rules {
        moving.push((rule.top_tw.get(), rule.x0_tw.get()));
        moving.push((rule.top_tw.get(), rule.x1_tw.get()));
    }
    for table in &page.tables {
        for fill in &table.fills {
            moving.extend([(0, fill.x0_tw.get()), (0, fill.x1_tw.get())]);
        }
        for stroke in &table.horizontals {
            moving.extend([(1, stroke.x0_tw.get()), (1, stroke.x1_tw.get())]);
        }
        moving.extend(table.verticals.iter().map(|stroke| (2, stroke.x_tw.get())));
    }
    let mut boxes: Vec<(i32, i32)> = page
        .textboxes
        .iter()
        .map(|shape| (shape.y_tw.get(), shape.x_tw.get()))
        .collect();
    boxes.sort_unstable();
    let only_x = |list: Vec<(i32, i32)>| list.into_iter().map(|(_, x)| x).collect();
    (only_x(moving), only_x(boxes))
}

#[test]
fn the_even_page_swaps_its_margins() {
    let turned = pages("<w:mirrorMargins/>", "");
    let plain = pages("", "");
    assert_eq!(turned.len(), 2);
    assert_eq!(edges(&turned[0]), edges(&plain[0]));
    let (text, boxes) = edges(&turned[1]);
    let (plain_text, plain_boxes) = edges(&plain[1]);
    assert!(plain_text.len() > 8, "text, rule and table");
    let moved: Vec<i32> = plain_text.iter().map(|x| x + RIGHT - LEFT).collect();
    assert_eq!(text, moved);
    // The frame anchored to the page stays, the one on the margin moves.
    assert_eq!(plain_boxes.len(), 2);
    assert_eq!(boxes, [plain_boxes[0], plain_boxes[1] + RIGHT - LEFT]);
}

#[test]
fn a_blank_sheet_keeps_the_page_on_its_side() {
    // Two pages, then a section on an even page: the third sheet is blank.
    let turned = pages("<w:mirrorMargins/>", r#"<w:type w:val="evenPage"/>"#);
    let plain = pages("", r#"<w:type w:val="evenPage"/>"#);
    assert_eq!(turned.len(), 3);
    let (text, plain_text) = (edges(&turned[2]).0, edges(&plain[2]).0);
    assert_eq!(text[0], plain_text[0] + RIGHT - LEFT);
}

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

//! L-HFTXBX (R-33, `sonda232.py`): a text box of a header or footer
//! part shows the page's own field values, and only on the pages that
//! carry the part.

mod support;

use engine::{Engine, EngineOptions};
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

/// A header part with a box of `width` pt holding `content`.
fn header(width: u32, content: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}" xmlns:v="urn:schemas-microsoft-com:vml">"#,
            r#"<w:p><w:r><w:pict><v:shape style="position:absolute;margin-left:100pt;"#,
            r#"margin-top:20pt;width:{}pt;height:60pt"><v:textbox><w:txbxContent>{}"#,
            r#"</w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p></w:hdr>"#,
        ),
        support::W_NS,
        width,
        content
    )
}

/// The parts are the first-page, the even and the default header. The
/// result reads, for every page, the width of its boxes and the ink
/// advance of their text (a probe digit `n` is `n` tenths of an em).
fn boxes(name: &str, parts: [Option<String>; 3], title: bool, even: bool) -> Vec<Vec<(i32, i32)>> {
    let dir = TempDir::new(name);
    let mut face = FaceSpec::probe();
    for digit in 1..=9u8 {
        face = face.with_glyph(char::from(b'0' + digit), u16::from(digit) * 100);
    }
    dir.write("Probe.ttf", &ttf(&face));
    let mut spec = DocxSpec::a4(&["corpo"; 150]).with_styles(&styles());
    let mut references = String::new();
    for (kind, part) in ["first", "even", "default"].iter().zip(parts) {
        let Some(part) = part else { continue };
        let number = spec.header_refs.len() + 1;
        references.push_str(&format!(
            r#"<w:headerReference w:type="{kind}" r:id="rIdH{number}"/>"#
        ));
        spec.hf_parts
            .push((format!("word/header{number}.xml"), part));
        spec.header_refs.push(format!("header{number}.xml"));
    }
    let title = if title { "<w:titlePg/>" } else { "" };
    let mut spec = spec.with_sectpr(&format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1440" w:right="720" w:bottom="1440" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/>{}</w:sectPr>"#,
        ),
        references, title
    ));
    if even {
        spec = spec.with_settings(&format!(
            r#"<w:settings xmlns:w="{}"><w:evenAndOddHeaders/></w:settings>"#,
            support::W_NS
        ));
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let pages = &composed.document.pages;
    assert!(pages.len() >= 3, "{} pages", pages.len());
    pages[..3]
        .iter()
        .map(|page| {
            page.textboxes
                .iter()
                .map(|textbox| {
                    let glyphs = textbox.lines.iter().flat_map(|line| &line.runs);
                    let ink: f64 = glyphs
                        .flat_map(|run| &run.glyphs)
                        .map(|glyph| glyph.advance_pt)
                        .sum();
                    (textbox.width_tw.get() / 20, (ink / 1.1).round() as i32)
                })
                .collect()
        })
        .collect()
}

const PAGE: &str =
    r#"<w:p><w:fldSimple w:instr=" PAGE "><w:r><w:t>7</w:t></w:r></w:fldSimple></w:p>"#;

#[test]
fn a_header_box_shows_the_page_number() {
    let boxes = boxes(
        "hf-box-page",
        [None, None, Some(header(120, PAGE))],
        false,
        false,
    );
    assert_eq!(boxes, [[(120, 1)], [(120, 2)], [(120, 3)]]);
}

#[test]
fn a_table_in_a_header_box_shows_the_page_number() {
    let table = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="1800" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="1800"/></w:tblGrid><w:tr><w:tc>"#,
            r#"<w:tcPr><w:tcW w:w="1800" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl><w:p/>"#,
        ),
        PAGE
    );
    let boxes = boxes(
        "hf-box-table",
        [None, None, Some(header(120, &table))],
        false,
        false,
    );
    assert_eq!(boxes, [[(120, 1)], [(120, 2)], [(120, 3)]]);
}

#[test]
fn a_box_stays_on_the_pages_of_its_part() {
    let text = "<w:p/>";
    let part = |width| Some(header(width, text));
    let all = [part(110), part(120), part(130)];
    assert_eq!(
        boxes("hf-box-variants", all, true, true),
        [[(110, 0)], [(120, 0)], [(130, 0)]]
    );
    let first = [part(110), None, None];
    assert_eq!(
        boxes("hf-box-first", first, true, false),
        [vec![(110, 0)], vec![], vec![]]
    );
}

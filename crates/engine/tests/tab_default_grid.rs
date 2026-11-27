// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the DEFAULT tab grid (T30e, the letter 013749590 -
//! the signature paragraph: ten tabs without declared stops, an
//! inline image, one more tab). The measured LibreOffice law
//! (`TMP\t30\signature_images.py` + the letter's PDF): a tab whose
//! paragraph declares NO `w:tabs` advances the pen to the next
//! multiple of 720 tw from the text-column left (the default grid -
//! the letter's ninth tab lands the pen at 668 + 9 x 720 = 7148 tw
//! = 357.4 pt, exactly where the golden master draws the
//! signature), and the INLINE IMAGE after the tabs rides the SAME
//! line - its left at the pen, its bottom on the line baseline,
//! the line ascent growing to the image height (the T19 law).
//!
//! The prior state (the declared lacuna "a tab at line start"): the
//! tabs mirrored to spaces (a ~3 pt advance each) and the image
//! opened its own line at the box left - the signature rendered at
//! x 33.4 instead of 357.4, one line low.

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
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn tab_run() -> &'static str {
    r#"<w:r><w:tab/></w:r>"#
}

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
            r#"<pic:spPr><pic:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></pic:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r>"#,
        ),
        embed
    )
}

fn fixture(dir: &TempDir, media: Vec<(String, Vec<u8>)>, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media,
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn the_default_grid_advances_a_text_post() {
    // One tab from the pen 0: the post begins at the first grid
    // stop, 720 tw from the text-column left (the box-relative 720
    // plus the +2 text-origin bias of the placement).
    let dir = TempDir::new("grid-text");
    let body = format!(
        concat!(
            r#"<w:p>{}"#,
            r#"<w:r><w:t>B</w:t></w:r></w:p>"#,
        ),
        tab_run(),
    );
    let composed = fixture(&dir, Vec::new(), &body);
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 2, "the body line and the tab line");
    let tab_line = &page.lines[1];
    assert_eq!(tab_line.runs.len(), 1, "the post run");
    assert_eq!(
        tab_line.runs[0].x_tw.get(),
        722,
        "the post begins at the first default stop (720 + the 2-twip bias): {}",
        tab_line.runs[0].x_tw.get()
    );
}

#[test]
fn the_image_after_tabs_rides_the_tab_line() {
    // The letter's shape: two tabs, then the inline image - the
    // image begins at the SECOND grid stop (the first tab stops at
    // 720, the second at 1440) with its bottom on the line baseline
    // (the T19 image law: the ascent grows to the 1500-tw image,
    // the baseline 2673 as the images suite).
    let dir = TempDir::new("grid-image");
    let media = flat_png(6, 3, 2, 0x7B);
    let body = format!(
        concat!(
            r#"<w:p>{}{}{}</w:p>"#,
        ),
        tab_run(),
        tab_run(),
        inline_drawing("rIdMedia1"),
    );
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    // ONE line carries the tabs and the image (the mirror state
    // broke it into a spaces line plus an image line).
    assert_eq!(page.lines.len(), 2, "the body line and the tab line");
    let tab_line = &page.lines[1];
    assert_eq!(tab_line.images.len(), 1, "the image rides the line");
    let image = &tab_line.images[0];
    assert_eq!(image.x_tw.get(), 720 + 1440, "the second grid stop");
    assert_eq!(image.width_tw.get(), 3000);
    assert_eq!(image.height_tw.get(), 1500);
    assert!(!image.floating, "an inline image");
    // The T19 law: the image bottom on the baseline.
    assert_eq!(tab_line.baseline_tw.get(), 2673);
}

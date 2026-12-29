// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-BOXNOWRAP (R-29): the text of a box with `wrap="none"` never wraps at
//! the width of the box, only at the one of the page text (`sonda549.py`).

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("anchored-box");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles).with_sectpr(concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
    ));
    spec.settings_xml = Some(format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting w:name="compatibilityMode" "#,
            r#"w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#
        ),
        support::W_NS
    ));
    spec.extra_body = body.to_string();
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

/// An anchored box `width` twips wide without insets, its text aligned.
fn boxed(wrap: &str, width: i32, jc: &str, text: &str) -> Vec<(String, i32)> {
    let body = format!(
        concat!(
            r#"<w:p><w:r><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">"#,
            r#"<mc:Choice xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" Requires="wps">"#,
            r#"<w:drawing><wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
            r#"distT="0" distB="0" distL="0" distR="0" behindDoc="0">"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>0</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="{}" cy="1828800"/><wp:wrapNone/><wp:docPr id="1" name="T"/>"#,
            r#"<a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
            r#"<a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><wps:wsp>"#,
            r#"<wps:cNvSpPr txBox="1"/><wps:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr>"#,
            r#"<wps:txbx><w:txbxContent><w:p><w:pPr><w:jc w:val="{}"/></w:pPr><w:r><w:t>{}</w:t></w:r></w:p>"#,
            r#"</w:txbxContent></wps:txbx><wps:bodyPr wrap="{}" lIns="0" rIns="0" tIns="0" bIns="0"/></wps:wsp>"#,
            r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice></mc:AlternateContent></w:r></w:p>"#
        ),
        width * 635,
        jc,
        text,
        wrap
    );
    let composed = compose(&body);
    let fonts = &composed.document.fonts;
    let page = &composed.document.pages[0];
    let boxes = page.textboxes.iter().flat_map(|shape| &shape.lines);
    boxes
        .map(|line| {
            let glyphs = line
                .runs
                .iter()
                .flat_map(|run| run.glyphs.iter().map(move |glyph| (run.font, glyph.id)));
            let text = glyphs
                .filter_map(|(font, id)| fonts[font].to_unicode.get(&id).cloned())
                .collect::<String>();
            (text.trim().to_string(), line.runs[0].x_tw.get())
        })
        .collect()
}

#[test]
fn the_text_does_not_wrap_at_the_box() {
    assert!(boxed("square", 800, "left", "word word word").len() > 1);
    let lines = boxed("none", 800, "left", "word word word");
    assert_eq!(lines.len(), 1, "{lines:?}");
}

#[test]
fn a_wide_box_keeps_its_width_and_a_narrow_one_takes_the_one_of_its_text() {
    // "word" is 4 x 110 tw.
    let seat = |width| boxed("none", width, "right", "word")[0].1;
    assert_eq!(seat(2000) - seat(1000), 1000);
    assert_eq!(seat(100), seat(440));
}

#[test]
fn the_text_wraps_at_the_width_of_the_page_text() {
    // 9906 tw of room.
    let text = vec!["word"; 30].join(" ");
    let lines = boxed("none", 800, "left", &text);
    assert_eq!(lines.len(), 2, "{lines:?}");
}

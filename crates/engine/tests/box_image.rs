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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-BOXIMAGE (R-29): the inline images of a text box. LibreOffice probe
//! `sonda658.py`: an image is a line of its own as high as it, a text beside
//! it stands on its bottom, and a box that fits its text counts it.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};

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
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// 3000 x 1500 twips.
const IMAGE: &str = concat!(
    r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0">"#,
    r#"<wp:extent cx="1905000" cy="952500"/><wp:docPr id="1" name="P"/>"#,
    r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
    r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
    r#"<pic:blipFill><a:blip r:embed="rIdMedia1"/><a:stretch><a:fillRect/></a:stretch>"#,
    r#"</pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/>"#,
    r#"</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#,
    r#"</a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#,
);

/// The box of a page, 6000 twips wide without insets, that fits `content`.
fn boxed(content: &str) -> pdf_out::RenderTextbox {
    let body = format!(
        concat!(
            r#"<w:p><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>0</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="3810000" cy="6350"/><wp:wrapNone/><wp:docPr id="2" name="B"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/"#,
            r#"wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:txbx><w:txbxContent>"#,
            r#"{}<w:p><w:r><w:t>coda</w:t></w:r></w:p></w:txbxContent></wps:txbx>"#,
            r#"<wps:bodyPr lIns="0" tIns="0" rIns="0" bIns="0"><a:spAutoFit/></wps:bodyPr>"#,
            r#"</wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice>"#,
            r#"</mc:AlternateContent></w:r></w:p>"#
        ),
        content
    );
    let dir = TempDir::new("box-image");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: body,
            styles_xml: Some(styles()),
            media: vec![(
                "word/media/image1.png".to_string(),
                flat_png(10, 5, 2, 0x42),
            )],
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(composed.decision, FallbackDecision::Convert);
    pdf_out::render(&composed.document).expect("the box renders");
    composed.document.pages[0].textboxes[0].clone()
}

/// The left edge and the bottom of the image, the baseline of the last line
/// and the height of the box.
fn seats(content: &str) -> (i32, i32, i32, i32) {
    let shape = boxed(content);
    let line = shape.lines.iter().find(|line| !line.images.is_empty());
    let line = line.expect("the image is drawn");
    (
        line.images[0].x_tw.get(),
        line.baseline_tw.get(),
        shape.lines.last().map_or(0, |line| line.baseline_tw.get()),
        shape.height_tw.get(),
    )
}

#[test]
fn an_image_is_a_line_of_its_box() {
    let plain = boxed("");
    let (ascent, line) = (plain.lines[0].baseline_tw.get(), plain.height_tw.get());
    let left = format!("<w:p>{IMAGE}</w:p>");
    assert_eq!(seats(&left), (0, 1500, 1500 + ascent, 1500 + line));
    let right = format!(r#"<w:p><w:pPr><w:jc w:val="right"/></w:pPr>{IMAGE}</w:p>"#);
    assert_eq!(seats(&right), (3000, 1500, 1500 + ascent, 1500 + line));
}

#[test]
fn a_text_stands_beside_the_image_of_a_box() {
    let shape = boxed(&format!("<w:p><w:r><w:t>aa </w:t></w:r>{IMAGE}</w:p>"));
    assert_eq!(
        shape.lines.len(),
        2,
        "one line with the text, then the tail"
    );
    let line = &shape.lines[0];
    assert_eq!((line.images.len(), line.baseline_tw.get()), (1, 1500));
    assert!(line.images[0].x_tw.get() > 0 && !line.runs.is_empty());
}

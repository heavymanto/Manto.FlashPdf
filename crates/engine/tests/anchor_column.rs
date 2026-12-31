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

//! L-ANCHORCOLUMN (R-29): an object aligned to its column stands in the
//! column of its anchor, in the section of that paragraph. LibreOffice probe
//! `sonda661.py`: a page opened by one column that goes on with two.

mod support;

use engine::{Engine, EngineOptions};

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

const SHAPE: &str = concat!(
    r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/"#,
    r#"wordprocessingShape"><wps:wsp><wps:cNvSpPr txBox="1"/><wps:txbx><w:txbxContent>"#,
    r#"<w:p><w:r><w:t>b</w:t></w:r></w:p></w:txbxContent></wps:txbx>"#,
    r#"<wps:bodyPr lIns="0" tIns="0" rIns="0" bIns="0"/>"#,
    r#"</wps:wsp></a:graphicData></a:graphic>"#,
);
const PICTURE: &str = concat!(
    r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
    r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
    r#"<pic:blipFill><a:blip r:embed="rIdMedia1"/><a:stretch><a:fillRect/></a:stretch>"#,
    r#"</pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="635000" cy="317500"/>"#,
    r#"</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#,
    r#"</a:graphicData></a:graphic>"#,
);

fn section(columns: u32) -> String {
    format!(
        concat!(
            r#"<w:sectPr><w:type w:val="continuous"/><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1417" w:right="1417" w:bottom="1134" w:left="1417""#,
            r#" w:header="708" w:footer="708" w:gutter="0"/>"#,
            r#"<w:cols w:num="{}" w:space="272"/></w:sectPr>"#
        ),
        columns
    )
}

/// The left edge of an object 1000 twips wide in a section of two columns of
/// 4400 twips, 272 apart, below a line of one column.
fn left(graphic: &str, second: bool, relative: &str, seat: &str) -> i32 {
    let text = r#"<w:p><w:r><w:t>aa</w:t></w:r></w:p>"#;
    let next = r#"<w:p><w:r><w:br w:type="column"/></w:r></w:p>"#;
    let choice = if graphic == SHAPE {
        (
            r#"<mc:AlternateContent><mc:Choice Requires="wps">"#,
            "</mc:Choice></mc:AlternateContent>",
        )
    } else {
        ("", "")
    };
    let body = format!(
        concat!(
            r#"{text}<w:p><w:pPr>{one}</w:pPr></w:p>{text}{next}{text}"#,
            r#"<w:p><w:r>{open}<w:drawing>"#,
            r#"<wp:anchor behindDoc="0" distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="{relative}">{seat}</wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="635000" cy="317500"/><wp:wrapNone/><wp:docPr id="2" name="B"/>"#,
            r#"{graphic}</wp:anchor></w:drawing>{close}</w:r><w:r><w:t>aa</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr>{two}</w:pPr></w:p>"#
        ),
        text = text,
        one = section(1),
        two = section(2),
        next = if second { next } else { "" },
        open = choice.0,
        close = choice.1,
        relative = relative,
        seat = seat,
        graphic = graphic,
    );
    let dir = TempDir::new("anchor-column");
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
    let page = &composed.document.pages[0];
    if graphic == SHAPE {
        page.textboxes[0].x_tw.get()
    } else {
        page.anchored_images[0].x_tw.get()
    }
}

const LEFT: &str = "<wp:align>left</wp:align>";
const CENTER: &str = "<wp:align>center</wp:align>";
const RIGHT: &str = "<wp:align>right</wp:align>";
const OFFSET: &str = "<wp:posOffset>254000</wp:posOffset>";

#[test]
fn an_object_stands_in_the_column_of_its_anchor() {
    for graphic in [SHAPE, PICTURE] {
        for (second, column) in [(false, 1417), (true, 1417 + 4400 + 272)] {
            let at = |seat| left(graphic, second, "column", seat);
            assert_eq!(
                [at(LEFT), at(CENTER), at(RIGHT), at(OFFSET)],
                [column, column + 1700, column + 3400, column + 400],
                "second column: {second}"
            );
        }
    }
}

#[test]
fn the_margins_and_the_page_ignore_the_columns() {
    for graphic in [SHAPE, PICTURE] {
        for second in [false, true] {
            let at = |relative, seat| left(graphic, second, relative, seat);
            assert_eq!(
                [
                    at("margin", LEFT),
                    at("margin", CENTER),
                    at("margin", RIGHT)
                ],
                [1417, 1417 + 4036, 1417 + 8072]
            );
            assert_eq!(
                [at("page", LEFT), at("page", CENTER), at("page", RIGHT)],
                [0, 5453, 10906]
            );
        }
    }
}

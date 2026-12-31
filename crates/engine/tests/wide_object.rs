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

//! L-WIDEOBJECT (R-29): an object that keeps the text above and below it
//! does so in every column it stands in, and in no other. LibreOffice probe
//! `sonda669.py`.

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

/// The first baseline of the first and of the second column, from the top of
/// the text, with an object 1000 twips high at `left_tw` on the first line.
/// The columns start at 1417 and 6089 twips and are 4400 wide.
fn tops(graphic: &str, left_tw: i32, width_tw: i32) -> [i32; 2] {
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
            r#"<w:p><w:r>{open}<w:drawing>"#,
            r#"<wp:anchor behindDoc="0" distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="page"><wp:posOffset>{x}</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="{cx}" cy="635000"/><wp:wrapTopAndBottom/><wp:docPr id="2" name="B"/>"#,
            r#"{graphic}</wp:anchor></w:drawing>{close}</w:r><w:r><w:t>aa</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:br w:type="column"/><w:t>aa</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr>{two}</w:pPr></w:p>"#
        ),
        open = choice.0,
        close = choice.1,
        x = left_tw * 635,
        cx = width_tw * 635,
        graphic = graphic,
        two = section(2),
    );
    let dir = TempDir::new("wide-object");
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
    let first = |right: bool| {
        let lines = composed.document.pages[0].lines.iter();
        lines
            .filter_map(|line| Some((line.baseline_tw.get(), line.runs.first()?.x_tw.get())))
            .filter(|spot| (spot.1 >= 6089) == right)
            .map(|spot| spot.0)
            .min()
            .expect("a line in the column")
    };
    [first(false), first(true)]
}

#[test]
fn an_object_pushes_the_text_of_every_column_it_stands_in() {
    for graphic in [SHAPE, PICTURE] {
        let narrow = tops(graphic, 1500, 3000);
        assert_eq!(narrow[0] - narrow[1], 1000, "{narrow:?}");
        let wide = tops(graphic, 1500, 8000);
        assert_eq!(wide, [narrow[0]; 2]);
        let beside = tops(graphic, 6200, 3000);
        assert_eq!(beside, [narrow[1], narrow[0]]);
    }
}

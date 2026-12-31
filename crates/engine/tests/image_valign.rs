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

//! L-IMGVALIGN (R-45): the vertical alignment of an anchored image counts its
//! own height, on the page, on the margins and on its paragraph. LibreOffice
//! probe `sonda663.py`.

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

const PICTURE: &str = concat!(
    r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
    r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="1" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
    r#"<pic:blipFill><a:blip r:embed="rIdMedia1"/><a:stretch><a:fillRect/></a:stretch>"#,
    r#"</pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="635000" cy="1270000"/>"#,
    r#"</a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#,
    r#"</a:graphicData></a:graphic>"#,
);

/// The top of an image 2000 twips high, the baseline of its paragraph and the
/// one of the line below, on an A4 page with 1440 and 1134 twips of margin.
fn seats(relative: &str, seat: &str, wrap: &str) -> (i32, i32, i32) {
    let text = r#"<w:p><w:r><w:t>aa</w:t></w:r></w:p>"#;
    let body = format!(
        concat!(
            r#"{text}{text}<w:p><w:r><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>0</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="{relative}"><wp:align>{seat}</wp:align></wp:positionV>"#,
            r#"<wp:extent cx="635000" cy="1270000"/>{wrap}<wp:docPr id="2" name="B"/>"#,
            r#"{graphic}</wp:anchor></w:drawing></w:r><w:r><w:t>aa</w:t></w:r></w:p>{text}"#,
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="1440" w:right="1417""#,
            r#" w:bottom="1134" w:left="1417" w:header="0" w:footer="0" w:gutter="0"/></w:sectPr>"#,
        ),
        text = text,
        relative = relative,
        seat = seat,
        wrap = wrap,
        graphic = PICTURE,
    );
    let dir = TempDir::new("image-valign");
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
    let line = |index: usize| page.lines[index].baseline_tw.get();
    let step = line(1) - line(0);
    assert!(step > 0);
    (page.anchored_images[0].y_tw.get(), line(2), line(3))
}

const NONE: &str = "<wp:wrapNone/>";
const BOTH: &str = "<wp:wrapTopAndBottom/>";

#[test]
fn an_image_aligned_to_the_page_or_the_margins_counts_its_height() {
    let top = |relative, seat| seats(relative, seat, NONE).0;
    assert_eq!(
        ["top", "center", "bottom"].map(|seat| top("page", seat)),
        [0, 7419, 14838]
    );
    let (from, to) = (1440, 16838 - 1134);
    assert_eq!(
        ["top", "center", "bottom"].map(|seat| top("margin", seat)),
        [from, from + (to - from - 2000) / 2, to - 2000]
    );
}

#[test]
fn an_image_aligned_to_its_paragraph_counts_both_heights() {
    let (top, host, below) = seats("paragraph", "top", NONE);
    let height = below - host;
    assert_eq!(
        seats("paragraph", "center", NONE).0,
        top + (height - 2000) / 2
    );
    assert_eq!(seats("paragraph", "bottom", NONE).0, top + height - 2000);
}

#[test]
fn an_image_at_the_top_of_its_paragraph_pushes_the_text() {
    let (_, host, _) = seats("paragraph", "top", NONE);
    assert_eq!(seats("paragraph", "top", BOTH).1, host + 2000);
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-THEMEINK (R-29, `sonda702.py`): a shape takes from the theme the color
//! an `a:schemeClr` names, and from its `wps:style` the fill and the line
//! its `wps:spPr` does not declare.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

const THEME: &str = concat!(
    r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:themeElements>"#,
    r#"<a:clrScheme name="c"><a:dk1><a:sysClr val="windowText" lastClr="101820"/></a:dk1>"#,
    r#"<a:lt1><a:srgbClr val="FFFDF0"/></a:lt1><a:accent1><a:srgbClr val="4F81BD"/></a:accent1>"#,
    r#"</a:clrScheme><a:fmtScheme name="f"><a:fillStyleLst>"#,
    r#"<a:solidFill><a:schemeClr val="phClr"/></a:solidFill>"#,
    r#"<a:solidFill><a:schemeClr val="phClr"><a:shade val="50000"/></a:schemeClr></a:solidFill>"#,
    r#"</a:fillStyleLst><a:lnStyleLst>"#,
    r#"<a:ln w="9525"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#,
    r#"<a:ln w="25400"><a:solidFill><a:schemeClr val="phClr"/></a:solidFill></a:ln>"#,
    r#"</a:lnStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
);

/// The reference of Word for a new shape: a darker line of the second width.
const STYLE: &str = concat!(
    r#"<wps:style><a:lnRef idx="2"><a:schemeClr val="accent1"><a:shade val="50000"/>"#,
    r#"</a:schemeClr></a:lnRef><a:fillRef idx="1"><a:schemeClr val="accent1"/></a:fillRef>"#,
    r#"<a:effectRef idx="0"/><a:fontRef idx="minor"/></wps:style>"#
);

type Ink = Option<[u8; 3]>;

/// The fill, the line and its width of a box over the text.
fn ink(properties: &str, style: &str) -> (Ink, Ink, i32) {
    let shape = format!(
        concat!(
            r#"<w:p><w:r><mc:AlternateContent xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing">"#,
            r#"<mc:Choice Requires="wps"><w:drawing><wp:anchor behindDoc="0">"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>635000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="635000"/><wp:wrapNone/><wp:docPr id="1" name="s"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
            r#"<wps:wsp><wps:cNvSpPr/><wps:spPr><a:prstGeom prst="rect"><a:avLst/></a:prstGeom>{}</wps:spPr>{}"#,
            r#"<wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice>"#,
            r#"</mc:AlternateContent></w:r></w:p>"#
        ),
        properties, style
    );
    let dir = TempDir::new("theme-ink");
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&["x"])
        .with_extra_body(&shape)
        .with_theme(THEME);
    let docx = dir.write("fixture.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let boxes = &composed.document.pages[0].textboxes;
    let Some(shape) = boxes.first() else {
        return (None, None, 0);
    };
    let level = |value: f64| (value * 255.0).round() as u8;
    let rgb = |color: Option<pdf_out::Color>| {
        color.map(|color| [level(color.r), level(color.g), level(color.b)])
    };
    (
        rgb(shape.fill),
        rgb(shape.stroke),
        shape.stroke_width_tw.get(),
    )
}

const BLUE: Ink = Some([0x4F, 0x81, 0xBD]);
const DARK: Ink = Some([0x3A, 0x5F, 0x8B]);

#[test]
fn a_shape_takes_the_ink_its_style_refers_to() {
    assert_eq!(ink("", STYLE), (BLUE, DARK, 40));
    assert_eq!(ink(r#"<a:ln w="12700"/>"#, STYLE), (BLUE, DARK, 20));
    assert_eq!(ink("<a:noFill/>", STYLE), (None, DARK, 40));
    let (fill, line, _) = ink("<a:ln><a:noFill/></a:ln>", STYLE);
    assert_eq!((fill, line), (BLUE, None));
    let second = STYLE.replace(r#"fillRef idx="1""#, r#"fillRef idx="2""#);
    assert_eq!(ink("", &second), (DARK, DARK, 40));
    let past = STYLE.replace(r#"lnRef idx="2""#, r#"lnRef idx="9""#);
    assert_eq!(ink("", &past), (BLUE, DARK, 40), "the last one");
    let none = STYLE.replace(r#"idx="2""#, r#"idx="0""#);
    let none = none.replace(r#"idx="1""#, r#"idx="0""#);
    assert_eq!(ink("", &none), (None, None, 0));
}

#[test]
fn a_color_of_the_scheme_comes_from_the_theme() {
    let fill = |name: &str| {
        let solid = format!(r#"<a:solidFill><a:schemeClr val="{name}"/></a:solidFill>"#);
        ink(&solid, "").0
    };
    assert_eq!(fill("accent1"), BLUE);
    let clear = r#"<a:srgbClr val="FFFFFF"><a:alpha val="0"/></a:srgbClr>"#;
    let clear = format!("<a:solidFill>{clear}</a:solidFill>");
    assert_eq!(ink(&clear, STYLE), (None, DARK, 40), "a clear fill is none");
    assert_eq!(fill("bg1"), Some([0xFF, 0xFD, 0xF0]));
    assert_eq!(fill("tx1"), Some([0x10, 0x18, 0x20]));
}

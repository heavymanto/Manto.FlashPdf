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

//! L-SHADOW (R-29, `sonda377.py`): the shadow of a straight line is one soft
//! image under it, from the shape itself or from the theme effect that
//! `a:effectRef` names.

mod support;

use engine::{Composed, Engine, EngineOptions};
use pdf_out::{RenderImage, RenderImagePixels};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

const SHADOW: &str = concat!(
    r#"<a:effectLst><a:outerShdw blurRad="40000" dist="20000" dir="5400000" rotWithShape="0">"#,
    r#"<a:srgbClr val="000000"><a:alpha val="38000"/></a:srgbClr></a:outerShdw></a:effectLst>"#
);

/// A vertical line of 50 pt, 2 pt thick, 100 pt from the page corner.
fn line(effect: &str, style: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><mc:AlternateContent><mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" relativeHeight="1" "#,
            r#"behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1"><wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="page"><wp:posOffset>1270000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="page"><wp:posOffset>1270000</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="0" cy="635000"/><wp:wrapNone/><wp:docPr id="1" name="l"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
            r#"<wps:wsp><wps:cNvCnPr/><wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="0" cy="635000"/></a:xfrm>"#,
            r#"<a:prstGeom prst="straightConnector1"><a:avLst/></a:prstGeom>"#,
            r#"<a:ln w="25400"><a:solidFill><a:srgbClr val="4F81BD"/></a:solidFill></a:ln>{}</wps:spPr>{}"#,
            r#"<wps:bodyPr/></wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing>"#,
            r#"</mc:Choice></mc:AlternateContent></w:r></w:p>"#
        ),
        effect, style
    )
}

fn compose(body: &str) -> Composed {
    let theme = format!(
        concat!(
            r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="t">"#,
            r#"<a:themeElements><a:fmtScheme name="f"><a:effectStyleLst>"#,
            r#"<a:effectStyle>{}</a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle>"#,
            r#"</a:effectStyleLst></a:fmtScheme></a:themeElements></a:theme>"#
        ),
        SHADOW
    );
    let dir = TempDir::new("line-shadow");
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&["text"])
        .with_extra_body(body)
        .with_theme(&theme);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

fn shadows(composed: &Composed) -> &[RenderImage] {
    &composed.document.pages[0].anchored_images
}

#[test]
fn a_line_with_a_shadow_draws_it_soft() {
    let composed = compose(&line(SHADOW, ""));
    let [shadow] = shadows(&composed) else {
        panic!("one shadow, got {}", shadows(&composed).len());
    };
    // Half the line and the blur on every side, moved down by the distance.
    let near = |value: i32, pt: f64| (f64::from(value) - pt * 20.0).abs() <= 3.0;
    assert!(near(shadow.x_tw.get(), 95.85), "{:?}", shadow.x_tw);
    assert!(near(shadow.y_tw.get(), 97.4), "{:?}", shadow.y_tw);
    assert!(near(shadow.width_tw.get(), 8.3), "{:?}", shadow.width_tw);
    assert!(near(shadow.height_tw.get(), 58.3), "{:?}", shadow.height_tw);
    let image = &composed.document.images[shadow.image];
    let RenderImagePixels::SplitPlanes {
        rgb,
        alpha: Some(alpha),
    } = &image.pixels
    else {
        panic!("a shadow is a color under a mask");
    };
    assert!(rgb.iter().all(|&channel| channel == 0));
    let width = image.width_px as usize;
    let middle = &alpha[alpha.len() / width / 2 * width..][..width];
    // The measured mask peaks at 131, drawn at 38%.
    let peak = *middle.iter().max().expect("a row");
    assert!((44..=56).contains(&peak), "peak {peak}");
    assert!(middle[0] <= 2 && middle[width - 1] <= 2, "{middle:?}");
}

#[test]
fn the_theme_effect_gives_the_shadow() {
    let style = |index: u32| {
        format!(
            concat!(
                r#"<wps:style><a:effectRef idx="{}"><a:schemeClr val="accent1"/></a:effectRef>"#,
                r#"</wps:style>"#
            ),
            index
        )
    };
    assert_eq!(shadows(&compose(&line("", &style(1)))).len(), 1);
    assert_eq!(
        shadows(&compose(&line("<a:effectLst/>", &style(1)))).len(),
        1
    );
    assert_eq!(shadows(&compose(&line("", &style(0)))).len(), 0);
    assert_eq!(shadows(&compose(&line("", &style(2)))).len(), 0);
    assert_eq!(shadows(&compose(&line("", ""))).len(), 0);
}

#[test]
fn a_wild_shadow_stays_bounded() {
    let wild = SHADOW
        .replace("40000", "27273042316900")
        .replace("20000", "27273042316900");
    let composed = compose(&line(&wild, ""));
    for image in &composed.document.images {
        assert!(u64::from(image.width_px) * u64::from(image.height_px) <= 260_000);
    }
}

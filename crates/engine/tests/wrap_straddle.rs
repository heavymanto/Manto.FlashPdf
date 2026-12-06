// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! N2-6 (campaign DOCX-NEW2 residuals, `TMP\docx-new2\verbale-n2-6.md`,
//! black-box evidence on the sample-files.com image-document and the
//! on-document cy sweep - no LibreOffice source read):
//!
//! - **L-ANCH-V** (errata of the T22d reading): the vertical origin
//!   of `relativeFrom="paragraph"` is the anchor paragraph's first
//!   line BOX TOP (the baseline minus the R-02 effective ascent),
//!   not the baseline. Measured: the real p3 draws the image at the
//!   paragraph's line-box top (y 112.9 with the first line at
//!   112.7-113.1); our engine drew it at the baseline, 10.5 pt
//!   lower - and 10.5 pt lower than the wrap region its own text
//!   breaks against (an internal inconsistency).
//! - **L-W-TSTRAD**: at the region's bottom frontier a TIGHT wrap
//!   interpolates the band edge for the one line whose box top
//!   falls inside the distB zone:
//!   `f = (line_box_top - img_bottom) / distB` (clamped 0..1),
//!   `edge = img_edge + dist * (1 - f)`. The SQUARE wrap stays
//!   binary (the full edge or none - the bisect A on the real
//!   document: tight->square turns LibreOffice's 238.4 edge into
//!   the full 243.1 and its layout into ours).
//!
//! Fixture arithmetic (the probe face, 11 pt, after=0, line=276):
//! A4 11906, margins 720 -> filo 10466, text left 720, right 11186.
//! The figure: extent 1270000 EMU = 2000x2000 tw, aligned LEFT ->
//! img x [722..2722] (the +2 x emission bias; the vertical axis
//! carries no bias - the first line box top is the text top 720,
//! the baseline 896); distR = 180 tw -> the narrow thread left
//! 2902, width 8284. distT = distB = 120 tw (76200 EMU): the
//! region [-120, 2120] from the anchor paragraph's top, the image
//! bottom at 2000. The pitch 253 tw -> the line box tops 0, 253,
//! ..., 1771 (lines 0-7, fully inside), line 8 at 2024 - INSIDE
//! the distB zone (2000, 2120): f = 24/120 = 0.2, the tight edge
//! 2722 + 180*0.8 = 2866; line 9 at 2277 is beyond the region.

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
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    )
}

fn words(n: usize) -> String {
    vec!["aaaaaa"; n].join(" ")
}

const POLY: &str = concat!(
    r#"<wp:wrapTight wrapText="bothSides"><wp:wrapPolygon edited="0">"#,
    r#"<wp:start x="0" y="0"/><wp:lineTo x="0" y="21600"/>"#,
    r#"<wp:lineTo x="21600" y="21600"/><wp:lineTo x="21600" y="0"/>"#,
    r#"<wp:lineTo x="0" y="0"/></wp:wrapPolygon></wp:wrapTight>"#,
);

const SQ: &str = r#"<wp:wrapSquare wrapText="bothSides"/>"#;

/// One anchor paragraph: a LEFT-aligned figure (text wraps on the
/// right, the real p3 shape), distT/B = 120 tw, distR = 180 tw,
/// posV = paragraph offset 0.
fn wrap_paragraph(wrap_element: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" distT="76200" distB="76200" distL="0" distR="114300" simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="margin"><wp:align>left</wp:align></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="1270000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="2" name="Img 2"/>"#,
            r#"{wrap_element}"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="2" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{embed}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#,
            r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        wrap_element = wrap_element,
        embed = "rIdMedia1",
        text = text,
    )
}

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            media: vec![("word/media/image1.png".to_string(), flat_png(6, 3, 2, 0x7B))],
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The x of the first run of every body line of page 0 (left
/// alignment: the pen lands at the line's box left).
fn line_lefts(composed: &engine::Composed) -> Vec<i32> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.runs[0].x_tw.get())
        .collect()
}

#[test]
fn the_anchored_image_y_is_the_first_line_box_top() {
    // L-ANCH-V: posV = paragraph 0 puts the image TOP at the anchor
    // paragraph's first line box top - the text top 720 (the first
    // line's baseline 896 minus the R-02 ascent 176), not at the
    // baseline. Measured on the real p3 (y 112.9 vs the line at
    // 112.7) and on the v2 sonda (y 72.0 vs the line at 72.2).
    let composed = compose(
        &TempDir::new("anch-box-top"),
        &wrap_paragraph(SQ, &words(40)),
    );
    let img = &composed.document.pages[0]
        .anchored_images
        .first()
        .expect("the anchor collects for the absolute positioning");
    assert_eq!(
        img.y_tw.get(),
        720,
        "the image top sits at the anchor paragraph's first line box top (the text top), not at the baseline"
    );
}

#[test]
fn the_tight_straddle_interpolates_the_band_edge() {
    // L-W-TSTRAD: line 8's box top (2024) falls inside the distB
    // zone (image bottom 2000, region bottom 2120): the TIGHT wrap
    // breaks it at the interpolated edge 2722 + 180*(1-0.2) = 2866
    // - wider than the full narrow thread (2902), the measured
    // LibreOffice law (the real p3: the 238.4 edge, f = 0.49).
    let composed = compose(
        &TempDir::new("tstrad-tight"),
        &wrap_paragraph(POLY, &words(200)),
    );
    let lefts = line_lefts(&composed);
    assert!(lefts.len() >= 10, "the fixture produces at least 10 lines");
    for (k, left) in lefts.iter().take(8).enumerate() {
        assert_eq!(
            *left, 2902,
            "line {k} sits fully inside the region: the full narrow thread"
        );
    }
    assert_eq!(
        lefts[8], 2866,
        "the straddling line breaks at the interpolated tight edge (f = 0.2)"
    );
    assert_eq!(
        lefts[9], 722,
        "line 9 is beyond the region: the full thread"
    );
}

#[test]
fn the_square_straddle_keeps_the_full_edge() {
    // The control (the bisect A on the real document): the SQUARE
    // wrap is binary - the straddling line 8 keeps the FULL narrow
    // edge 2900, no interpolation.
    let composed = compose(
        &TempDir::new("tstrad-square"),
        &wrap_paragraph(SQ, &words(200)),
    );
    let lefts = line_lefts(&composed);
    assert!(lefts.len() >= 10, "the fixture produces at least 10 lines");
    for (k, left) in lefts.iter().take(9).enumerate() {
        assert_eq!(
            *left, 2902,
            "line {k} intersects the region: the full narrow thread (binary square)"
        );
    }
    assert_eq!(
        lefts[9], 722,
        "line 9 is beyond the region: the full thread"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-ROUNDRECT-INSET (famiglia Y, L-YCONST, verbale `TMP\yconst\`): a
//! `roundRect` text box insets its text by the corner radius. The
//! measured law on the L5-196 minimal (adj sweep 0/10923/16667/50000,
//! LibreOffice 26.8.3.1, positions read by CTM):
//!
//!   the first baseline of the box rides
//!   `top_inset + r * (1 - sqrt(1/2))`,
//!   r = min(width, height) * adj / 100000.
//!
//! The four measured deltas (LO minus the rect reading): 0.00, 2.95,
//! 4.50, 13.60 pt; the law predicts 0.00, 2.975, 4.54, 13.62 pt
//! (the twip quantisation of the box).
//!
//! RED stage: compile-time - `TextboxPosition` has no round-corner
//! field yet (the I-02 additive amendment, default `None` = rect).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// The probe face at 11 pt: ascent 176 tw.
const ASCENT_11PT_TW: i32 = 176;
/// The fixture's declared box top inset (`tIns` 45720 EMU = 72 tw).
const TINS_TW: i32 = 72;
/// The fixture box: 2856865 x 1181100 EMU = 4502 x 1861 tw... expressed
/// in twips below via the EMU conversion (635 EMU per twip).
const WIDTH_EMU: i64 = 2_856_865;
const HEIGHT_EMU: i64 = 1_181_100;

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS,
    )
}

/// One wps `roundRect` anchored box (Choice) with a VML twin
/// (Fallback) carrying the text; `adj` is the `a:gd` value.
fn round_box(prst: &str, adj: Option<u32>) -> String {
    let av = match adj {
        Some(v) => format!(r#"<a:avLst><a:gd name="adj" fmla="val {v}"/></a:avLst>"#),
        None => "<a:avLst/>".to_string(),
    };
    format!(
        concat!(
            r#"<w:p><w:r><mc:AlternateContent xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office" mc:Ignorable="wps">"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" relativeHeight="251659264" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>1672590</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>415290</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="{w}" cy="{h}"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/><wp:wrapSquare wrapText="bothSides"/>"#,
            r#"<wp:docPr id="1" name="Probe box"/><wp:cNvGraphicFramePr/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
            r#"<wps:wsp><wps:cNvSpPr/><wps:spPr>"#,
            r#"<a:xfrm><a:off x="0" y="0"/><a:ext cx="{w}" cy="{h}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="{prst}">{av}</a:prstGeom><a:noFill/>"#,
            r#"<a:ln w="9525"><a:solidFill><a:srgbClr val="000000"/></a:solidFill></a:ln>"#,
            r#"</wps:spPr>"#,
            r#"<wps:txbx><w:txbxContent>{content}</w:txbxContent></wps:txbx>"#,
            r#"<wps:bodyPr rot="0" vert="horz" wrap="square" lIns="91440" tIns="45720" rIns="91440" bIns="45720" anchor="t" anchorCtr="0" upright="1"><a:noAutofit/></wps:bodyPr>"#,
            r#"</wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict>"#,
            r#"<v:roundrect id="tbx" style="position:absolute;margin-left:131.7pt;margin-top:32.7pt;"#,
            r#"width:224.95pt;height:93pt;z-index:1;"#,
            r#"mso-position-horizontal-relative:text;mso-position-vertical-relative:text" filled="f" strokecolor="black">"#,
            r#"<v:textbox><w:txbxContent>{content}</w:txbxContent></v:textbox>"#,
            r#"</v:roundrect></w:pict></mc:Fallback>"#,
            r#"</mc:AlternateContent></w:r></w:p>"#,
        ),
        w = WIDTH_EMU,
        h = HEIGHT_EMU,
        prst = prst,
        av = av,
        content = para("Our leaders"),
    )
}

fn para(text: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:rPr><w:b/></w:rPr><w:t>{text}</w:t></w:r></w:p>"#,
        text = text,
    )
}

fn compose_body(tag: &str, body: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("fixture.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn first_baseline(composed: &engine::Composed) -> i32 {
    assert!(
        !composed.document.pages[0].textboxes.is_empty(),
        "the wps box must reach the page (fixture guard): the textbox is absent"
    );
    composed.document.pages[0].textboxes[0].lines[0]
        .baseline_tw
        .get()
}

/// The corner inset of the measured law, in twips (EMU to twip by 635,
/// the radius `min(w,h) * adj / 100000`, the `1 - sqrt(1/2)` factor).
fn corner_inset_tw(adj: u32) -> i32 {
    let short = HEIGHT_EMU.min(WIDTH_EMU) as f64 / 635.0;
    let radius = short * f64::from(adj) / 100_000.0;
    (radius * (1.0 - 0.5_f64.sqrt())).round() as i32
}

#[test]
fn a_roundrect_insets_the_first_baseline_by_the_corner_law() {
    let body = round_box("roundRect", Some(16667));
    let composed = compose_body("roundrect-inset-16667", &body);
    let rect = {
        let body = round_box("rect", None);
        first_baseline(&compose_body("roundrect-rect-ref", &body))
    };
    assert_eq!(
        first_baseline(&composed),
        rect + corner_inset_tw(16667),
        "the roundRect first baseline sits the corner inset below the rect reading"
    );
    assert_eq!(
        rect,
        TINS_TW + ASCENT_11PT_TW,
        "the rect reading is the top inset plus the ascent"
    );
}

#[test]
fn b_adj_zero_is_the_rect_reading() {
    let body = round_box("roundRect", Some(0));
    let composed = compose_body("roundrect-adj0", &body);
    assert_eq!(first_baseline(&composed), TINS_TW + ASCENT_11PT_TW);
}

fn corner_radius(prst: &str, adj: Option<u32>) -> i32 {
    let composed = compose_body("roundrect-radius", &round_box(prst, adj));
    composed.document.pages[0].textboxes[0]
        .corner_radius_tw
        .get()
}

#[test]
fn c_the_box_carries_its_corner_radius() {
    // L-ROUNDBOX: adj over the short side, at most half of it, and
    // 16667 when the shape declares none.
    let short = HEIGHT_EMU.min(WIDTH_EMU) as f64 / 635.0;
    let radius = |share: f64| (short * share).round() as i32;
    assert_eq!(corner_radius("roundRect", Some(10000)), radius(0.1));
    assert_eq!(corner_radius("roundRect", Some(90000)), radius(0.5));
    assert_eq!(corner_radius("roundRect", None), radius(0.16667));
    assert_eq!(
        corner_radius("flowChartAlternateProcess", None),
        radius(0.16667)
    );
    assert_eq!(corner_radius("rect", None), 0);
    assert_eq!(corner_radius("plaque", Some(16667)), 0);
}

#[test]
fn d_the_corner_insets_the_sides_too() {
    // `sonda164.py`: 7.2 + r * (1 - sqrt(1/2)) pt from the box left.
    let first_x = |prst: &str, adj: Option<u32>| {
        let body = round_box(prst, adj).replace(r#"w:val="center""#, r#"w:val="left""#);
        let composed = compose_body("roundrect-sides", &body);
        let line = &composed.document.pages[0].textboxes[0].lines[0];
        line.runs[0].x_tw.get()
    };
    assert_eq!(
        first_x("roundRect", Some(16667)),
        first_x("rect", None) + corner_inset_tw(16667)
    );
}

#[test]
fn e_the_corner_insets_the_bottom_too() {
    // `sonda560.py`: a centred text does not move with the corners, and a
    // text at the bottom rises by the inset of one corner.
    let first = |prst: &str, adj: Option<u32>, anchor: &str| {
        let anchor = format!(r#"anchor="{anchor}""#);
        let body = round_box(prst, adj).replace(r#"anchor="t""#, &anchor);
        first_baseline(&compose_body("roundrect-bottom", &body))
    };
    let centred = first("roundRect", Some(30_000), "ctr") - first("rect", None, "ctr");
    assert!(centred.abs() <= 1, "{centred}");
    assert_eq!(
        first("rect", None, "b") - first("roundRect", Some(30_000), "b"),
        corner_inset_tw(30_000)
    );
}

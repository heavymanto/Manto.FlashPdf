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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the footer wps textbox carried by an `mc:AlternateContent`
//! wrapper (DOCX-NEW campaign, law L-FOOTER-TXBX). The footer of L4-085
//! positions its wrapNone textbox `relativeFrom="page"` at posOffset
//! 10234930 EMU (16118 tw from the page top): the box top sits at that
//! absolute coordinate, not at the paragraph rhythm plus the offset.
//!
//! RED stage: runtime - the box top lands at the rhythm top plus the
//! offset (31996 tw, far below the 16838 tw page).

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// A footer whose only content is an `mc:AlternateContent` wps choice
/// with a VML fallback, both carrying the text: a wrapNone textbox,
/// page-relative vertically at `v_offset_emu`.
fn footer_wps(text: &str, v_offset_emu: i64) -> String {
    footer_wps_body(
        text,
        v_offset_emu,
        r#"<wps:bodyPr wrap="square" lIns="91440" tIns="0" rIns="91440" bIns="0" rtlCol="0" anchor="b"/>"#,
        1,
    )
}

/// The same footer with a caller-chosen bodyPr and paragraph count
/// (L-WPS-BOTTOM fixtures: one or two lines in the same box).
fn footer_wps_body(text: &str, v_offset_emu: i64, body_pr: &str, paragraphs: usize) -> String {
    let one = format!(
        r#"<w:p><w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        rpr = RPR,
        text = text
    );
    let content = one.repeat(paragraphs);
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:ftr xmlns:w="{w}" "#,
            r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" "#,
            r#"xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" "#,
            r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" "#,
            r#"xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape" "#,
            r#"xmlns:v="urn:schemas-microsoft-com:vml">"#,
            r#"<w:p><w:r>{rpr}<mc:AlternateContent>"#,
            r#"<mc:Choice Requires="wps"><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="114300" distR="114300" simplePos="0" "#,
            r#"relativeHeight="251659264" behindDoc="0" locked="0" layoutInCell="0" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="page"><wp:posOffset>0</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="page"><wp:posOffset>{v}</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="7560310" cy="266700"/><wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:wrapNone/><wp:docPr id="1" name="Textbox 1"/><wp:cNvGraphicFramePr/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
            r#"<wps:wsp><wps:cNvSpPr txBox="1"/>"#,
            r#"<wps:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="7560310" cy="266700"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></wps:spPr>"#,
            r#"<wps:txbx><w:txbxContent>{content}</w:txbxContent></wps:txbx>"#,
            r#"{body_pr}"#,
            r#"</wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict><v:shape style="position:absolute;margin-left:0;margin-top:805.9pt;width:595.3pt;height:21pt;mso-position-horizontal-relative:page;mso-position-vertical-relative:page">"#,
            r#"<v:textbox inset=",0,,0"><w:txbxContent>{content}</w:txbxContent></v:textbox>"#,
            r#"</v:shape></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p></w:ftr>"#,
        ),
        w = support::W_NS,
        rpr = RPR,
        v = v_offset_emu,
        content = content,
        body_pr = body_pr
    )
}

#[test]
fn footer_wps_textbox_top_sits_at_its_page_absolute_offset() {
    // L4-085: posOffset 10234930 EMU = 16118 tw from the page top. The
    // box top must land there (the page is 16838 tw tall), not at the
    // rhythm top plus the offset.
    let dir = TempDir::new("hf-txbx-wps-y");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&["Corpo"]).with_footer(&footer_wps("Officialword", 10_234_930));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    assert_eq!(
        page.textboxes.len(),
        1,
        "the footer wps textbox places once"
    );
    assert_eq!(
        page.textboxes[0].y_tw.get(),
        16118,
        "the page-relative V offset is the box top, not the rhythm top plus it"
    );
}

#[test]
fn footer_wps_textbox_left_is_page_absolute_when_page_relative() {
    // L4-085: positionH relativeFrom="page" with posOffset 0 - the box
    // left is the page edge (x = 0), not the left margin (720 tw).
    let dir = TempDir::new("hf-txbx-wps-x");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let spec = DocxSpec::a4(&["Corpo"]).with_footer(&footer_wps("Officialword", 10_234_930));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    assert_eq!(
        page.textboxes.len(),
        1,
        "the footer wps textbox places once"
    );
    assert_eq!(
        page.textboxes[0].x_tw.get(),
        0,
        "a page-relative H offset is the absolute page x, not the margin plus it"
    );
}

/// The first composed line's box-relative baseline of a page textbox.
fn first_baseline_tw(page: &pdf_out::RenderPage) -> i32 {
    let line = &page.textboxes[0].lines[0];
    line.baseline_tw.get()
}

#[test]
fn footer_wps_bottom_anchor_places_the_single_line_on_the_box_bottom() {
    // L-WPS-BOTTOM: anchor="b" with bIns 0 - the one line's baseline
    // sits at the box bottom less its descent, not at the top inset.
    let dir = TempDir::new("hf-txbx-wps-bottom-1");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = r#"<wps:bodyPr wrap="square" lIns="91440" tIns="0" rIns="91440" bIns="0" rtlCol="0" anchor="b"/>"#;
    let spec =
        DocxSpec::a4(&["Corpo"]).with_footer(&footer_wps_body("Officialword", 10_234_930, body, 1));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    assert_eq!(
        page.textboxes.len(),
        1,
        "the footer wps textbox places once"
    );
    let box_h = page.textboxes[0].height_tw.get();
    let baseline = first_baseline_tw(page);
    assert!(
        baseline > box_h / 2,
        "a bottom-anchored line rides the box bottom, baseline {baseline} of box {box_h}"
    );
}

#[test]
fn footer_wps_bottom_anchor_rises_per_line_from_the_bottom() {
    // L-WPS-BOTTOM: two lines in the same bottom-anchored box - the
    // last line keeps the bottom position and the first rises by one
    // line advance, so the first baseline is strictly above the
    // one-line baseline.
    let dir = TempDir::new("hf-txbx-wps-bottom-2");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = r#"<wps:bodyPr wrap="square" lIns="91440" tIns="0" rIns="91440" bIns="0" rtlCol="0" anchor="b"/>"#;
    let one =
        DocxSpec::a4(&["Corpo"]).with_footer(&footer_wps_body("Officialword", 10_234_930, body, 1));
    let two =
        DocxSpec::a4(&["Corpo"]).with_footer(&footer_wps_body("Officialword", 10_234_930, body, 2));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let one_docx = dir.write("one.docx", &docx_bytes(&one));
    let two_docx = dir.write("two.docx", &docx_bytes(&two));
    let one_page = engine
        .compose(&one_docx)
        .expect("one composes")
        .document
        .pages[0]
        .clone();
    let two_page = engine
        .compose(&two_docx)
        .expect("two composes")
        .document
        .pages[0]
        .clone();
    let one_baseline = first_baseline_tw(&one_page);
    let two_first = first_baseline_tw(&two_page);
    assert!(
        two_first < one_baseline,
        "two lines in a bottom-anchored box rise: first baseline {two_first} above one-line {one_baseline} in top-down y"
    );
}

#[test]
fn footer_wps_bottom_anchor_honours_the_bottom_inset() {
    // L-WPS-BOTTOM: bIns 63500 EMU (= 100 tw) lifts the text's bottom
    // edge off the box bottom - the one-line baseline moves up by the
    // inset relative to bIns 0. The line still fits: LibreOffice draws
    // none that does not (probe `sonda151.py`).
    let dir = TempDir::new("hf-txbx-wps-bottom-ins");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let zero = r#"<wps:bodyPr wrap="square" lIns="91440" tIns="0" rIns="91440" bIns="0" rtlCol="0" anchor="b"/>"#;
    let inset = r#"<wps:bodyPr wrap="square" lIns="91440" tIns="0" rIns="91440" bIns="63500" rtlCol="0" anchor="b"/>"#;
    let zero_spec =
        DocxSpec::a4(&["Corpo"]).with_footer(&footer_wps_body("Officialword", 10_234_930, zero, 1));
    let inset_spec = DocxSpec::a4(&["Corpo"]).with_footer(&footer_wps_body(
        "Officialword",
        10_234_930,
        inset,
        1,
    ));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let zero_docx = dir.write("zero.docx", &docx_bytes(&zero_spec));
    let inset_docx = dir.write("inset.docx", &docx_bytes(&inset_spec));
    let zero_page = engine
        .compose(&zero_docx)
        .expect("zero composes")
        .document
        .pages[0]
        .clone();
    let inset_page = engine
        .compose(&inset_docx)
        .expect("inset composes")
        .document
        .pages[0]
        .clone();
    let zero_b = first_baseline_tw(&zero_page);
    let inset_b = first_baseline_tw(&inset_page);
    assert_eq!(
        zero_b - inset_b,
        100,
        "bIns 63500 EMU lifts the bottom-anchored baseline by 100 tw"
    );
}

/// The first baseline of `lines` lines under `anchor`, from the top one.
fn drop_tw(anchor: &str, lines: usize) -> i32 {
    let baseline = |rest: &str| {
        let dir = TempDir::new("hf-txbx-anchor");
        dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
        let body = format!(
            r#"<wps:bodyPr lIns="91440" tIns="0" rIns="91440" bIns="0" {rest}</wps:bodyPr>"#
        );
        let footer = footer_wps_body("Officialword", 10_234_930, &body, lines);
        let spec = DocxSpec::a4(&["Corpo"]).with_footer(&footer);
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        first_baseline_tw(&engine.compose(&docx).expect("composes").document.pages[0])
    };
    baseline(anchor) - baseline(r#"anchor="t">"#)
}

#[test]
fn the_text_stands_in_the_middle_of_its_box() {
    // L-BOXANCHOR (R-29): 420 tw of box, lines of 220. The text never
    // starts above the top inset, and a box that fits its text has no room
    // to share. Probe `sonda148.py`.
    assert_eq!(drop_tw(r#"anchor="ctr">"#, 1), 100);
    assert_eq!(drop_tw(r#"anchor="b">"#, 1), 200);
    assert_eq!(drop_tw(r#"anchor="ctr">"#, 2), 0);
    assert_eq!(drop_tw(r#"anchor="b">"#, 2), 0);
    assert_eq!(drop_tw(r#"anchor="ctr"><a:spAutoFit/>"#, 1), 0);
    assert_eq!(drop_tw(r#"anchor="b"><a:spAutoFit/>"#, 1), 0);
}

/// The red channel of the text of a box filled with `fill`.
fn ink(fill: &str) -> f64 {
    let dir = TempDir::new("hf-txbx-ink");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let solid =
        format!(r#"</a:prstGeom><a:solidFill><a:srgbClr val="{fill}"/></a:solidFill></wps:spPr>"#);
    let footer = footer_wps("Officialword", 10_234_930).replace("</a:prstGeom></wps:spPr>", &solid);
    let spec = DocxSpec::a4(&["Corpo"]).with_footer(&footer);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let runs = &composed.document.pages[0].textboxes[0].lines[0].runs;
    runs[0].color.r
}

#[test]
fn a_text_without_colour_turns_white_on_a_dark_box() {
    // L-AUTOCONTRAST in a box: the threshold of the cells (`sonda150.py`).
    assert_eq!(ink("9E9E9E"), 1.0);
    assert_eq!(ink("9F9F9F"), 0.0);
}

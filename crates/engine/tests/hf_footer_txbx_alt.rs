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
            r#"<wps:txbx><w:txbxContent><w:p><w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r></w:p></w:txbxContent></wps:txbx>"#,
            r#"<wps:bodyPr wrap="square" lIns="91440" tIns="0" rIns="91440" bIns="0" rtlCol="0" anchor="b"/>"#,
            r#"</wps:wsp></a:graphicData></a:graphic></wp:anchor></w:drawing></mc:Choice>"#,
            r#"<mc:Fallback><w:pict><v:shape style="position:absolute;margin-left:0;margin-top:805.9pt;width:595.3pt;height:21pt;mso-position-horizontal-relative:page;mso-position-vertical-relative:page">"#,
            r#"<v:textbox inset=",0,,0"><w:txbxContent><w:p><w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r></w:p></w:txbxContent></v:textbox>"#,
            r#"</v:shape></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p></w:ftr>"#,
        ),
        w = support::W_NS,
        rpr = RPR,
        v = v_offset_emu,
        text = text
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

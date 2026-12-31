// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of L-TABIMG-DROP (G3, verbale diag-c7 §2.1 with the
//! passo-0 errata, `TMP\g3\tabimg\`): an image that precedes the
//! first tab of a tab-flow paragraph rides the line like the T30e
//! post images do - it must NOT drop.
//!
//! The measured LibreOffice law (probe0i on the golden masters):
//! - L4-077/079/086/087 (`[icon][tab]CIV CLAIM1...`, no declared
//!   stops): the icon's LEFT sits at the line's box left (the pen
//!   at line start, x 42.55 = the text margin), its BOTTOM on the
//!   line baseline (165.3 = the CIV baseline), and the tab fills
//!   from the icon's RIGHT EDGE - the post begins at the next
//!   default-grid stop past it;
//! - L4-082 (`[logo][tab]` with a declared right stop 9498): the
//!   logo rides the line the same way, the trailing tab only
//!   advances the pen to the stop;
//! - L5-188 (a wrapNone `wp:anchor` before five tabs): the anchor
//!   collects for the absolute placement (the T22d law) - an
//!   anchored image never rides a line.
//!
//! The prior state: the tab machinery placed only the POST chunks
//! (the T30e letter shape), so every image chunk in the PRE (and
//! every floating image chunk anywhere in the paragraph) was
//! dropped SILENTLY - interned but never placed, no honest reason.
//! The verbale's "knife-edge geometric condition" is an ERRATA of
//! the diagnosis: the drop is unconditional, and the mutations
//! that seemed to render (L4-077 mutB/C/D) were dims false
//! positives - L4-077 carries three 62x53 icons and two of them
//! render from table cells (probe0b: every tab-carrying mutation
//! stays at 10 images; only the no-tab mutA reaches 11).

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::ImageCrop;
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
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn tab_run() -> &'static str {
    r#"<w:r><w:tab/></w:r>"#
}

/// The T30e inline drawing (3000 x 1500 tw), optionally cropped.
fn inline_drawing(embed: &str, src_rect: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Immagine 1"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="immagine.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{embed}"/>{src_rect}"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><pic:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></pic:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r>"#,
        ),
        embed = embed,
        src_rect = src_rect,
    )
}

/// A wrapNone anchored drawing before the tabs (the L5-188 shape).
fn anchored_drawing(embed: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" distT="0" distB="0" distL="114300" distR="114300" "#,
            r#"simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>261620</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>108585</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="2" name="Img 2"/>"#,
            r#"<wp:wrapNone/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="2" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{embed}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#,
            r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#,
        ),
        embed = embed,
    )
}

fn fixture(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: vec![("word/media/image1.png".to_string(), flat_png(6, 3, 2, 0x7B))],
            ..DocxSpec::a4(&[]).with_half_inch_tabs()
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn has_anchored_image_reason(composed: &Composed) -> bool {
    match &composed.decision {
        FallbackDecision::Convert => false,
        FallbackDecision::Fallback(reasons) => reasons
            .iter()
            .any(|reason| matches!(reason.feature, Feature::AnchoredImage)),
    }
}

#[test]
fn the_image_before_the_tab_rides_the_tab_line() {
    // The L4-077 family shape: the icon, then a tab, then the post,
    // no declared stops (the default grid). The image begins at the
    // line's box left (the pen at line start - x 720, the margin),
    // its bottom sits on the line baseline and the line ascent
    // grows to the 1500-tw image (the T19 law, the same 2673
    // baseline as the T30e post twin). The post begins at the next
    // grid stop past the image's right edge: the pen after the
    // 3000-tw image reads 3000, the fifth grid stop (3600) is the
    // first one past it - the post lands at 720 + 3600.
    let dir = TempDir::new("tabimg-grid");
    let body = format!(
        concat!(r#"<w:p>{}"#, r#"{}"#, r#"<w:r><w:t>B</w:t></w:r></w:p>"#,),
        inline_drawing("rIdMedia1", ""),
        tab_run(),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 2, "the body line and the tab line");
    let tab_line = &page.lines[1];
    assert_eq!(tab_line.images.len(), 1, "the pre image rides the line");
    let image = &tab_line.images[0];
    assert_eq!(
        image.x_tw.get(),
        720,
        "the pen at line start (the box left)"
    );
    assert_eq!(image.width_tw.get(), 3000);
    assert_eq!(image.height_tw.get(), 1500);
    assert!(!image.floating, "an inline image");
    assert_eq!(tab_line.baseline_tw.get(), 2673, "the T19 image baseline");
    assert_eq!(tab_line.runs.len(), 1, "the post run");
    assert_eq!(
        tab_line.runs[0].x_tw.get(),
        722 + 3600,
        "the post begins at the fifth grid stop, past the image right edge"
    );
}

#[test]
fn a_declared_right_stop_keeps_the_pre_image() {
    // The L4-082 shape: the logo, then a trailing tab, a declared
    // right stop. The image rides the line at the box left; the
    // trailing tab only advances the pen to the stop (no post).
    let dir = TempDir::new("tabimg-stop");
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:tabs><w:tab w:val="right" w:pos="9498"/></w:tabs></w:pPr>"#,
            r#"{}"#,
            r#"{}"#,
            r#"</w:p>"#,
        ),
        inline_drawing("rIdMedia1", ""),
        tab_run(),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 2, "the body line and the tab line");
    let tab_line = &page.lines[1];
    assert_eq!(tab_line.images.len(), 1, "the logo rides the line");
    let image = &tab_line.images[0];
    assert_eq!(
        image.x_tw.get(),
        720,
        "the pen at line start (the box left)"
    );
    assert_eq!(image.width_tw.get(), 3000);
    assert_eq!(image.height_tw.get(), 1500);
    assert_eq!(tab_line.baseline_tw.get(), 2673, "the T19 image baseline");
}

#[test]
fn an_anchored_image_in_a_tab_paragraph_collects() {
    // The L5-188 shape: a wrapNone anchor before the tabs. The
    // anchor never rides a line - it collects for the absolute
    // placement (the T22d law), with no honest reason.
    let dir = TempDir::new("tabimg-anchor");
    let body = format!(
        concat!(r#"<w:p>{}"#, r#"{}"#, r#"{}"#, r#"</w:p>"#,),
        anchored_drawing("rIdMedia1"),
        tab_run(),
        tab_run(),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    assert_eq!(
        page.anchored_images.len(),
        1,
        "the wrapNone anchor of a tab paragraph collects"
    );
    assert!(!has_anchored_image_reason(&composed));
}

#[test]
fn the_image_only_pre_line_drops_the_pilcrow_descent() {
    // L-IMGLINE (measured on the L4-082 carrier): the mark of an
    // IMAGE-ONLY tab line contributes NO descent - growing it
    // (w:pPr/w:rPr w:sz 22 -> 44) must not move the line below
    // under the single rule (the boundary extra is zero there, so
    // only the descent could move it). The mark's SINGLE still
    // feeds the boundary extra under an AUTO multiple - the L4-082
    // law (ratio 1.2: LO keeps exactly ONE 0.2 x single excess
    // below the logo) - pinned by the twin test below.
    let mut baselines = Vec::new();
    for (tag, mark_sz) in [
        ("a", r#"<w:sz w:val="22"/>"#),
        ("b", r#"<w:sz w:val="44"/>"#),
    ] {
        let dir = TempDir::new(tag);
        let body = format!(
            concat!(
                r#"<w:p><w:pPr>"#,
                r#"<w:spacing w:line="240" w:lineRule="auto"/>"#,
                r#"<w:rPr>{mark}</w:rPr></w:pPr>"#,
                r#"{img}"#,
                r#"{tab}"#,
                r#"</w:p>"#,
                r#"<w:p><w:r><w:t>C</w:t></w:r></w:p>"#,
            ),
            mark = mark_sz,
            img = inline_drawing("rIdMedia1", ""),
            tab = tab_run(),
        );
        let composed = fixture(&dir, &body);
        let page = &composed.document.pages[0];
        assert_eq!(page.lines.len(), 3, "the body, the tab and the C lines");
        baselines.push((
            page.lines[1].baseline_tw.get(),
            page.lines[2].baseline_tw.get(),
        ));
    }
    assert_eq!(
        baselines[0], baselines[1],
        "the mark size must not move an image-only tab line nor the line below it"
    );
}

#[test]
fn the_boundary_extra_of_an_image_tab_line_stays_the_marks() {
    // The L4-082 law: under an AUTO multiple (ratio 1.2 through the
    // Normal chain) the boundary extra below the logo reads the
    // MARK's single - exactly ONE excess, the same a text tab line
    // of the same paragraph would pay (LO measured: the whole page
    // under the logo sits at image-height + 0.2 x single, the
    // imported image_line formula doubled it). The pin: the excess
    // the image line pays (288 vs 240) equals the excess the SAME
    // paragraph without the image pays.
    let mut deltas = Vec::new();
    for (tag, with_image) in [("img", true), ("plain", false)] {
        let mut by_rule = Vec::new();
        for line in ["240", "288"] {
            let dir = TempDir::new(match (tag, line) {
                ("img", "240") => "bex-img-240",
                ("img", "288") => "bex-img-288",
                ("plain", "240") => "bex-plain-240",
                _ => "bex-plain-288",
            });
            let image = if with_image {
                inline_drawing("rIdMedia1", "")
            } else {
                String::new()
            };
            let body = format!(
                concat!(
                    r#"<w:p><w:pPr>"#,
                    r#"<w:spacing w:line="{rule}" w:lineRule="auto"/>"#,
                    r#"<w:rPr><w:sz w:val="22"/></w:rPr></w:pPr>"#,
                    r#"{img}"#,
                    r#"{tab}"#,
                    r#"<w:r><w:t>B</w:t></w:r></w:p>"#,
                    r#"<w:p><w:r><w:t>C</w:t></w:r></w:p>"#,
                ),
                rule = line,
                img = image,
                tab = tab_run(),
            );
            let composed = fixture(&dir, &body);
            let page = &composed.document.pages[0];
            assert_eq!(page.lines.len(), 3, "the body, the tab and the C lines");
            by_rule.push(page.lines[2].baseline_tw.get());
        }
        deltas.push(by_rule[1] - by_rule[0]);
    }
    assert_eq!(
        deltas[0], deltas[1],
        "the AUTO boundary excess below an image tab line is the mark's own"
    );
}

#[test]
fn the_pre_image_carries_its_src_rect_crop() {
    // The L4-082 logo carries `<a:srcRect r="38062"/>` - the crop
    // rides the placed image like the ordinary T19 path (the
    // visible region stays the extent, the frame grows past its
    // right edge by the cropped fraction).
    let dir = TempDir::new("tabimg-crop");
    let body = format!(
        concat!(r#"<w:p>{}"#, r#"{}"#, r#"<w:r><w:t>B</w:t></w:r></w:p>"#,),
        inline_drawing("rIdMedia1", r#"<a:srcRect r="38062"/>"#),
        tab_run(),
    );
    let composed = fixture(&dir, &body);
    let page = &composed.document.pages[0];
    let tab_line = &page.lines[1];
    assert_eq!(tab_line.images.len(), 1, "the cropped image rides the line");
    assert_eq!(
        tab_line.images[0].crop,
        Some(ImageCrop {
            left_tw: mantoconvert_units::Twips::new(0),
            top_tw: mantoconvert_units::Twips::new(0),
            // full_w = round(3000 / (1 - 0.38062)) = 4844; the
            // right extension = 4844 - 3000 - 0.
            right_tw: mantoconvert_units::Twips::new(1844),
            bottom_tw: mantoconvert_units::Twips::new(0),
        }),
        "the crop rides the tab-line image"
    );
}

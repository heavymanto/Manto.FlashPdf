// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only, as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the L-SRCRECT law end to end (G3, law 4 of
//! `TMP\g3\diag-c2\verbale.md`; black-box evidence: the L2-038
//! golden master plus the dedicated probes
//! `TMP\g3\srcrect\probe_frames.py`, `probe2.py`, `probe3.py` and
//! `probe4_wrap.py`, no LibreOffice source read; ratifica
//! differita): an `a:srcRect` crop on the blip changes the RENDER
//! only.
//!
//! The measured law (the verbale's four variants, exact to a tenth
//! on the L2-038 carrier): the DECLARED extent is the visible
//! region - its box never moves (the layout, the flow and the wrap
//! region all read the extent: the caption below the figure stays
//! at the same y under the original `wrapThrough`, under
//! `wrapSquare` and with the crop zeroed alike, `probe4_wrap.py`);
//! the renderer draws the WHOLE source image in the enlarged frame
//! `extent / (1 - crop%)` per axis - offset so the visible region
//! lands exactly on the extent box - and CLIPS to the extent
//! (`re W* n`, the LibreOffice emission `q 57 269.35 407.25 171.8
//! re W* n q 446 0 0 248.9 57 226.35 cm /Im20 Do Q`; no ink in the
//! cropped bands even when the frame runs off the page,
//! `probe3.py`).
//!
//! Frame arithmetic on the campaign extent (1905000 x 952500 EMU =
//! 3000 x 1500 tw, the `images.rs` figure): `full = extent /
//! (1 - crop)` per axis, every extension is the cropped fraction
//! of the full size, and the LAST side absorbs the twip rounding -
//! r=50% -> full_w 6000 (right +3000, top/bottom 0); t=50% ->
//! full_h 3000 (top +1500); the L2-038 composite t=13686 r=8690
//! b=17275 -> full_w 3286 (right +286), full_h 2173 (top +297,
//! bottom +376).
//!
//! RED stage: compile-time - the `ImageCrop` type and the `crop`
//! field of the I-07 amendment do not exist yet.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use pdf_out::{ImageCrop, RenderImage};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The corpus styles of `images.rs`: docDefaults (Probe 11 pt,
/// after=200, line=276), an empty default paragraph style.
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

/// One inline drawing referencing `embed` with the raw `src_rect`
/// XML inserted after the blip (the L2-038 shape: the srcRect is a
/// sibling of `a:blip` inside `pic:blipFill`). The extent is the
/// campaign figure: 1905000 x 952500 EMU = 3000 x 1500 tw.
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
            r#"<pic:blipFill><a:blip r:embed="{}"/>{}"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r>"#,
        ),
        embed, src_rect
    )
}

/// One centered image paragraph followed by the 9 pt caption.
fn figure_body(embed: &str, src_rect: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{}</w:p>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">didascalia</w:t></w:r></w:p>"#,
        ),
        inline_drawing(embed, src_rect)
    )
}

/// One `wp:anchor` + `wp:wrapNone` drawing with page-relative axes
/// (the T22d pin shape of `img_wrap_axes.rs`) and the given
/// srcRect: extent 1270000 x 1270000 EMU = 2000 x 2000 tw, H/V page
/// offsets 2857500/1270000 EMU = 4500/2000 tw.
fn anchored_drawing(embed: &str, src_rect: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor behindDoc="0" distT="0" distB="0" distL="114300" distR="114300" "#,
            r#"simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="page"><wp:posOffset>2857500</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="page"><wp:posOffset>1270000</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1270000" cy="1270000"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="2" name="Img 2"/>"#,
            r#"<wp:wrapNone/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="2" name="p.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{}"/>{}"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1270000" cy="1270000"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic>"#,
            r#"</a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">testo</w:t></w:r></w:p>"#,
        ),
        embed, src_rect
    )
}

/// Composes a document whose body carries one paragraph ("Body
/// text", body[0]) and the raw `body` XML (body[1] on) against the
/// corpus styles, with one PNG media part on `rIdMedia1`.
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
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The baselines of every line of page 0 - the layout observable.
fn baselines(composed: &Composed) -> Vec<i32> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

/// The placed image of the figure line (page 0, line 1).
fn figure_image(composed: &Composed) -> &RenderImage {
    &composed.document.pages[0].lines[1].images[0]
}

#[test]
fn the_src_rect_variants_grow_the_frame_around_the_extent() {
    // The verbale's four variants on the campaign extent. The crop
    // NEVER touches the layout: the baselines stay the `images.rs`
    // triple [896, 2673, 3050] under every variant (the probed
    // caption law), the centered pen stays 4453, and the decision
    // stays Convert (a crop is no fallback reason). What changes is
    // the render crop: the per-axis extensions of the full frame
    // beyond the visible box.
    let variants: &[(&str, Option<ImageCrop>)] = &[
        // No srcRect at all: the plain T19 law.
        ("", None),
        // The zeroed crop: LibreOffice renders the plain extent
        // (the `zero` probe), the crop degenerates to nothing.
        (r#"<a:srcRect t="0" r="0" b="0"/>"#, None),
        // r=50%: full_w = 3000 / 0.5 = 6000, right +3000.
        (
            r#"<a:srcRect r="50000"/>"#,
            Some(ImageCrop {
                left_tw: Twips::new(0),
                top_tw: Twips::new(0),
                right_tw: Twips::new(3000),
                bottom_tw: Twips::new(0),
            }),
        ),
        // t=50%: full_h = 1500 / 0.5 = 3000, top +1500.
        (
            r#"<a:srcRect t="50000"/>"#,
            Some(ImageCrop {
                left_tw: Twips::new(0),
                top_tw: Twips::new(1500),
                right_tw: Twips::new(0),
                bottom_tw: Twips::new(0),
            }),
        ),
        // The L2-038 composite t=13686 r=8690 b=17275: full_w =
        // round(3000 / 0.9131) = 3286 (right +286), full_h =
        // round(1500 / 0.69039) = 2173 (top +297, bottom +376 -
        // the last side absorbs the rounding).
        (
            r#"<a:srcRect t="13686" r="8690" b="17275"/>"#,
            Some(ImageCrop {
                left_tw: Twips::new(0),
                top_tw: Twips::new(297),
                right_tw: Twips::new(286),
                bottom_tw: Twips::new(376),
            }),
        ),
    ];
    for (index, (src_rect, expected)) in variants.iter().enumerate() {
        let dir = TempDir::new(&format!("srcrect-inline-{index}"));
        let composed = fixture(&dir, &figure_body("rIdMedia1", src_rect));
        assert_eq!(
            composed.decision,
            FallbackDecision::Convert,
            "variant {index}: a crop is no fallback reason"
        );
        assert_eq!(
            baselines(&composed),
            vec![896, 2673, 3050],
            "variant {index}: the extent is the layout box - the caption never moves"
        );
        let image = figure_image(&composed);
        assert_eq!(image.x_tw, Twips::new(4453), "variant {index}: the pen");
        assert_eq!(
            image.width_tw,
            Twips::new(3000),
            "variant {index}: extent w"
        );
        assert_eq!(
            image.height_tw,
            Twips::new(1500),
            "variant {index}: extent h"
        );
        assert_eq!(
            &image.crop, expected,
            "variant {index}: the frame extensions"
        );
    }
}

#[test]
fn an_anchored_src_rect_carries_the_crop_without_moving_the_layout() {
    // The anchored twin (the L2-038/L3-066 carrier shape: a
    // wrapNone page-relative anchor): the placement law stays the
    // T22d one - absolute page coordinates, extent size - and the
    // crop rides the placed image for the renderer. t=25000
    // r=50000 on the 2000 x 2000 tw extent: full_h =
    // round(2000 / 0.75) = 2667 (top +667), full_w = 4000 (right
    // +2000).
    let dir = TempDir::new("srcrect-anchor");
    let composed = fixture(
        &dir,
        &anchored_drawing("rIdMedia1", r#"<a:srcRect t="25000" r="50000"/>"#),
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
    let images = &composed.document.pages[0].anchored_images;
    assert_eq!(images.len(), 1, "the anchored image is collected");
    assert_eq!(
        &images[0],
        &RenderImage {
            image: 0,
            x_tw: Twips::new(4500),
            y_tw: Twips::new(2000),
            width_tw: Twips::new(2000),
            height_tw: Twips::new(2000),
            floating: true,
            behind_doc: false,
            crop: Some(ImageCrop {
                left_tw: Twips::new(0),
                top_tw: Twips::new(667),
                right_tw: Twips::new(2000),
                bottom_tw: Twips::new(0),
            }),
        },
        "the T22d placement with the L-SRCRECT crop riding along"
    );
}

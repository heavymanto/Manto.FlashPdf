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

//! L1 tests of the palette PNG decode (DOCX-NEW campaign, causa 8
//! MINORI - law L-PPAL): a color-type-3 PNG (the palette form, 40
//! instances over 15 documents, `TMP\docx-new\passo0_c8_palette.py`)
//! decodes like the RGBA channel of T28e - the IDAT unfilters at
//! bpp = 1 (one byte per pixel whatever the depth), the indices
//! unpack MSB-first at sub-byte depths (1/2/4), and every index
//! maps through the PLTE to its RGB entry with the tRNS alpha
//! (255 beyond the table). The output is the same SplitPlanes the
//! RGBA decode produces. A palette PNG without a PLTE is not a
//! PNG: the honest reason stays.
//!
//! RED stage: today the palette form keeps the honest
//! `png: palette` reason and renders nothing.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::{RenderImagePixels, RenderImageXObject};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, palette_png, ttf};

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

fn image_paragraph(embed: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr><w:r><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Immagine 1"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="immagine.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{}"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r></w:p>"#,
        ),
        embed
    )
}

fn fixture(dir: &TempDir, media: Vec<(String, Vec<u8>)>) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: image_paragraph("rIdMedia1"),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media,
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn palette_png_with_trns_decodes_into_split_planes() {
    // Depth 8, three palette entries, a two-entry tRNS: the third
    // entry is opaque. The 2 x 2 image: indices [0, 1] / [2, 0] -
    // the RGB planes map through the PLTE, the alpha through the
    // tRNS (255 beyond it).
    let dir = TempDir::new("palette-trns");
    let media = palette_png(
        2,
        2,
        8,
        &[(0x10, 0x20, 0x30), (0x40, 0x50, 0x60), (0x70, 0x80, 0x90)],
        Some(&[0x40, 0x80]),
        &[0, 1, 2, 0],
    );
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the palette channel is in vocabulary: {composed:?}"
    );
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 2,
            height_px: 2,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: vec![
                    0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0x10, 0x20, 0x30
                ],
                alpha: Some(vec![0x40, 0x80, 255, 0x40]),
            },
        }],
        "the PLTE-mapped RGB rows and the tRNS alpha plane"
    );
}

#[test]
fn sub_byte_palette_unpacks_msb_first() {
    // Depth 4: two indices per byte, MSB first. The 4 x 1 image
    // packs [1, 2, 0, 3] as [0x12, 0x03]. No tRNS: the alpha is
    // uniformly opaque, no SMask (the T28e law L4).
    let dir = TempDir::new("palette-subbyte");
    let media = palette_png(
        4,
        1,
        4,
        &[(1, 1, 1), (2, 2, 2), (3, 3, 3), (4, 4, 4)],
        None,
        &[0x12, 0x03],
    );
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the sub-byte palette decodes: {composed:?}"
    );
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 4,
            height_px: 1,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: vec![2, 2, 2, 3, 3, 3, 1, 1, 1, 4, 4, 4],
                alpha: None,
            },
        }],
        "the MSB-first index unpacking through the PLTE"
    );
}

#[test]
fn an_index_beyond_the_palette_is_honest() {
    // An index the PLTE does not define is corrupt input: the
    // honest reason stays (a palette PNG without a PLTE the same).
    let dir = TempDir::new("palette-oob");
    let media = palette_png(2, 1, 8, &[(1, 1, 1)], None, &[0, 5]);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    match &composed.decision {
        FallbackDecision::Fallback(reasons) => assert!(
            reasons
                .iter()
                .any(|reason| format!("{:?}", reason.feature).contains("palette")),
            "the out-of-range index keeps the honest reason, found {reasons:?}"
        ),
        FallbackDecision::Convert => panic!("an index beyond the PLTE must stay honest"),
    }
}

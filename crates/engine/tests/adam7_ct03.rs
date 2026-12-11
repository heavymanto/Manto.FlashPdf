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

//! L1 tests of the interlaced palette/grayscale PNG decode (G3 lot 23,
//! law PNG-ADAM7-CT0/CT3 of the diag-c11 §3 verbale; census
//! `TMP\g3\wt-adam7ct03\census.txt`: 4 G3 portators - the 1939x228
//! footer banners of L5-202/203/208 and the body figure of L6-237,
//! all colortype 3 depth 8 interlaced - and ZERO instances over
//! cert-78 and laundered-50, so the certified gates are immune by
//! construction; ratifica differita alla revisione di lotto): the
//! Adam7 walk of T28x-b extends to the two missing color types. A
//! colortype-3 interlaced PNG decodes through the same pass geometry
//! at bpp = 1 - the reduced scanlines pack the indices MSB-first at
//! sub-byte depths (the L-PPAL law), every index maps through the
//! PLTE with the tRNS alpha. A colortype-0 interlaced PNG (and its
//! flat twin, the natural completion: zero instances in the whole
//! park) decodes the same way with the PNG bit-replication expansion
//! of the sub-byte samples (1-bit x 255, 2-bit x 85, 4-bit x 17 -
//! the reference decode of the oracle
//! `TMP\g3\wt-adam7ct03\oracle\oracle.py`, PIL 13.0). The
//! expected-size guard sums the SEVEN passes before the inflate for
//! the new channels too: a lying IHDR rejects, never allocates. A
//! colortype-2 interlaced PNG stays an honest fallback (the
//! passthrough channel cannot carry interlaced data - the T28x-b
//! declared lacuna, pinned by `image_interlace.rs`).

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::{RenderImagePixels, RenderImageXObject};
use support::{
    DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, gray_png, gray_png_interlaced,
    lying_palette_png_interlaced, lying_png_interlaced, palette_png_interlaced, ttf,
};

/// The corpus styles of the T19 image suite (docDefaults Probe 11 pt,
/// after=200, line=276, an empty default paragraph style).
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

/// One inline drawing referencing `embed` (the T19 campaign shape).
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

/// Composes a document whose body carries one paragraph ("Body text")
/// plus the figure paragraph, with `media` parts reachable through
/// `rIdMedia1`.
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

/// The odd 5 x 6 grid (every Adam7 pass runs with partial rows) of
/// raw samples: `sample(x, y) = (a * y + b * x + c) % modulus`.
fn sample_grid(a: usize, b: usize, c: usize, modulus: usize) -> Vec<u8> {
    (0..6)
        .flat_map(|y| (0..5).map(move |x| (a * y + b * x + c) % modulus))
        .map(|s| s as u8)
        .collect()
}

#[test]
fn an_interlaced_palette_png_decodes_to_exact_planes() {
    // The footer banners: an Adam7 colortype-3 PNG at depth 8 interns
    // with the planes split - every pass unfilters on its own reduced
    // scanlines (the five filters exercised across the passes), the
    // indices map through the PLTE and the tRNS alpha (255 beyond the
    // table, the L-PPAL law), the clean pixels scattered byte for byte
    // at their full-resolution positions (the expected planes verified
    // against the PIL reference decode of the same fixture,
    // oracle A).
    let dir = TempDir::new("adam7-pal8");
    let palette = [
        (0x10u8, 0x20, 0x30),
        (0x40, 0x50, 0x60),
        (0x70, 0x80, 0x90),
        (0xA0, 0xB0, 0xC0),
    ];
    let trns = [0x40u8, 0x80];
    let indices = sample_grid(1, 1, 0, 4);
    let media = palette_png_interlaced(
        5,
        6,
        8,
        &palette,
        Some(&trns),
        &indices,
        &[0, 1, 2, 0, 3, 4, 0],
    );
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the interlaced palette channel is in vocabulary"
    );
    let mut rgb = Vec::new();
    let mut alpha = Vec::new();
    for &index in &indices {
        let (r, g, b) = palette[usize::from(index)];
        rgb.extend_from_slice(&[r, g, b]);
        alpha.push(trns.get(usize::from(index)).copied().unwrap_or(0xFF));
    }
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 5,
            height_px: 6,
            pixels: RenderImagePixels::SplitPlanes {
                rgb,
                alpha: Some(alpha),
            },
        }],
        "the de-interlacing scatters the PLTE entries into the full planes"
    );
}

#[test]
fn an_interlaced_palette_png_at_depth4_unpacks_msb_first() {
    // The sub-byte form: the reduced scanlines of every pass carry
    // MSB-first packed 4-bit indices, byte-aligned per pass row (a
    // wrong pass stride or bit offset cannot cancel out - 16 distinct
    // entries, oracle B). No tRNS: the SMask drops.
    let dir = TempDir::new("adam7-pal4");
    let palette: Vec<(u8, u8, u8)> = (0..16u8).map(|i| (i * 16 + 1, i * 16 + 2, i * 16 + 3)).collect();
    let indices = sample_grid(3, 1, 0, 16);
    let media = palette_png_interlaced(5, 6, 4, &palette, None, &indices, &[0; 7]);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the sub-byte interlaced palette channel is in vocabulary"
    );
    let mut rgb = Vec::new();
    for &index in &indices {
        let (r, g, b) = palette[usize::from(index)];
        rgb.extend_from_slice(&[r, g, b]);
    }
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 5,
            height_px: 6,
            pixels: RenderImagePixels::SplitPlanes {
                rgb,
                alpha: None,
            },
        }],
        "the packed indices unpack MSB-first and map through the PLTE"
    );
}

#[test]
fn an_interlaced_gray_png_decodes_to_exact_planes() {
    // The colortype-0 twin at depth 8: the gray sample triples into
    // RGB at its full-resolution position, no alpha (oracle C).
    let dir = TempDir::new("adam7-gray8");
    let samples = sample_grid(17, 31, 5, 256);
    let media = gray_png_interlaced(5, 6, 8, &samples, &[0, 1, 2, 0, 3, 4, 0]);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the interlaced grayscale channel is in vocabulary"
    );
    let rgb: Vec<u8> = samples.iter().flat_map(|&g| [g, g, g]).collect();
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 5,
            height_px: 6,
            pixels: RenderImagePixels::SplitPlanes { rgb, alpha: None },
        }],
        "the gray samples triple into the full-resolution RGB planes"
    );
}

#[test]
fn an_interlaced_gray_png_at_depth2_replicates_the_bits() {
    // The sub-byte expansion of a gray sample is the PNG
    // bit-replication: a 2-bit sample scales by 85 (0..3 -> 0, 85,
    // 170, 255; oracle D), the packing MSB-first per reduced
    // scanline.
    let dir = TempDir::new("adam7-gray2");
    let samples = sample_grid(2, 1, 0, 4);
    let media = gray_png_interlaced(5, 6, 2, &samples, &[0, 1, 0, 2, 0, 3, 0]);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the sub-byte interlaced grayscale channel is in vocabulary"
    );
    let rgb: Vec<u8> = samples
        .iter()
        .flat_map(|&s| [s * 85, s * 85, s * 85])
        .collect();
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 5,
            height_px: 6,
            pixels: RenderImagePixels::SplitPlanes { rgb, alpha: None },
        }],
        "a 2-bit gray sample replicates its bits to the 8-bit triple"
    );
}

#[test]
fn a_flat_gray_png_decodes_to_exact_planes() {
    // The natural completion of the vocabulary (zero instances in the
    // whole park, census): a NON-interlaced colortype-0 PNG at depth
    // 4 - rejecting the flat form while decoding the interlaced one
    // would be incoherent. The 4-bit sample scales by 17 (oracle E).
    let dir = TempDir::new("adam7-gray4flat");
    let samples: Vec<u8> = (0..3)
        .flat_map(|y| (0..5).map(move |x| (x + y) % 16))
        .map(|s| s as u8)
        .collect();
    let media = gray_png(5, 3, 4, &samples);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the flat grayscale channel is in vocabulary"
    );
    let rgb: Vec<u8> = samples
        .iter()
        .flat_map(|&s| [s * 17, s * 17, s * 17])
        .collect();
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 5,
            height_px: 3,
            pixels: RenderImagePixels::SplitPlanes { rgb, alpha: None },
        }],
        "a 4-bit gray sample scales by 17 into the RGB triple"
    );
}

#[test]
fn a_lying_interlaced_ihdr_of_the_new_channels_rejects_on_the_guard() {
    // The T28x-b anti-bomb law extended: the summed-over-seven-passes
    // expected size of BOTH new channels (the palette form carries a
    // PLTE so its decode reaches the guard) is checked before the
    // inflate - a lying IHDR rejects, never allocates, never panics.
    for media in [
        lying_palette_png_interlaced(65535, 65535),
        lying_png_interlaced(65535, 65535, 0),
    ] {
        let dir = TempDir::new("adam7-lying");
        let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
        let FallbackDecision::Fallback(reasons) = composed.decision else {
            panic!("a lying interlaced IHDR must report a fallback reason");
        };
        assert!(
            reasons.iter().any(|reason| matches!(
                &reason.feature,
                Feature::Other(text) if text == "png: image data too large"
            )),
            "the guard fires before the interlace walk, got {reasons:?}"
        );
        assert!(composed.document.images.is_empty());
    }
}

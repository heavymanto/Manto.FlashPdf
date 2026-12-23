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

//! L1 tests of the Adam7 interlaced PNG decode (task T28x-b, the 7
//! new commercial letters of `SAMPLES\DOCK-ADV`; every letter
//! carries two interlaced RGBA logos, census
//! `TMP\t28\t28x\census_png2.py`; ratifica differita alla revisione
//! di serie T28): a color-type-6 PNG with interlace = 1 no longer
//! rejects - the IDAT inflates once, each Adam7 pass unfilters on
//! its own reduced scanlines (all five filters), and the pixels
//! scatter into the full-resolution planes. The expected-size guard
//! (T28e law L2) runs over the SEVEN passes before the inflate; a
//! lying IHDR rejects, never allocates. A color-type-2 interlaced PNG
//! decoded the same way since law INTERLACE-CT23 (G3 lot 30): the
//! truecolor channel walks the Adam7 geometry at bpp = 3, so the
//! T28x-b declared lacuna is closed (the re-pinned test below).

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::{RenderImagePixels, RenderImageXObject};
use support::{
    DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, lying_png_interlaced, png_interlaced, ttf,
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

/// The clean scanlines of a 5 x 6 RGBA fixture (odd sizes: every
/// Adam7 pass runs with partial rows): distinct bytes per pixel so
/// a wrong pass geometry cannot cancel out.
fn rgba_rows() -> Vec<Vec<u8>> {
    (0..6)
        .map(|y| {
            (0..5)
                .flat_map(|x| {
                    vec![
                        (7 * y + x * 3 + 1) as u8,
                        (7 * y + x * 3 + 2) as u8,
                        (7 * y + x * 3 + 3) as u8,
                        (150 + 5 * y + x) as u8,
                    ]
                })
                .collect()
        })
        .collect()
}

#[test]
fn an_interlaced_rgba_png_decodes_to_exact_planes() {
    // The letter logos: an Adam7 color-6 PNG interns with the planes
    // split - every pass unfilters on its own reduced scanlines (the
    // five filters exercised across the passes), the clean pixels
    // recovered byte for byte at their full-resolution positions.
    let dir = TempDir::new("interlace-planes");
    let rows = rgba_rows();
    let media = png_interlaced(5, 6, 6, &rows, &[0, 1, 2, 0, 3, 4, 0]);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the interlaced RGBA channel is in vocabulary"
    );
    let mut rgb = Vec::new();
    let mut alpha = Vec::new();
    for row in &rows {
        for x in 0..5 {
            rgb.extend_from_slice(&row[x * 4..x * 4 + 3]);
            alpha.push(row[x * 4 + 3]);
        }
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
        "the de-interlacing scatters the clean pixels into the full planes"
    );
}

#[test]
fn an_interlaced_rgba_png_with_uniform_alpha_drops_the_smask() {
    // The T28e law L4, interlaced: an alpha of 255 everywhere
    // carries no SMask at all.
    let dir = TempDir::new("interlace-opaque");
    let rows: Vec<Vec<u8>> = (0..4).map(|_| vec![0xFF; 5 * 4]).collect();
    let media = png_interlaced(5, 4, 6, &rows, &[0; 7]);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 5,
            height_px: 4,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: vec![0xFF; 5 * 4 * 3],
                alpha: None,
            },
        }],
        "a uniformly opaque interlaced image carries no SMask"
    );
}

#[test]
fn an_interlaced_rgb_png_decodes_to_exact_planes() {
    // RE-PIN with errata (law INTERLACE-CT23, G3 lot 30): this test
    // pinned the T28x-b declared lacuna - "the passthrough channel
    // (color type 2) cannot carry interlaced data", the reason
    // `png: interlaced`. The G3 portators L5-217/218/221/222/223 all
    // carry a 1387 x 778 colortype-2 interlaced figure (census
    // `TMP\g3\wt-interlace-ct23\passo0-census.txt`), so the lacuna is
    // now closed: the truecolor channel walks the same Adam7
    // geometry at bpp = 3 and the clean triples scatter into the full
    // planes, no alpha. The suite of the new law is
    // `interlace_ct2.rs`; this pin keeps guarding the regression from
    // the T28x-b side.
    let dir = TempDir::new("interlace-rgb");
    let rows: Vec<Vec<u8>> = (0..4).map(|_| vec![0x42; 5 * 3]).collect();
    let media = png_interlaced(5, 4, 2, &rows, &[0; 7]);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the interlaced truecolor channel is in vocabulary"
    );
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 5,
            height_px: 4,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: vec![0x42; 5 * 4 * 3],
                alpha: None,
            },
        }],
        "the de-interlacing scatters the uniform triples, no alpha plane"
    );
}

#[test]
fn a_lying_interlaced_ihdr_rejects_on_the_guard() {
    // The T28e anti-bomb law over the seven passes: a lying IHDR
    // claiming 65535 x 65535 must reject on the expected-size guard
    // BEFORE any pass is read - never allocate, never panic.
    let dir = TempDir::new("interlace-lying");
    let media = lying_png_interlaced(65535, 65535, 6);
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

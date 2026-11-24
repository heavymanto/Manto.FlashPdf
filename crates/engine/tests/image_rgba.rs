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

//! L1 tests of the RGBA decode law (task T28e, DOCK-ADV series; laws
//! L1-L4 of `TMP\t28\t28e\passo0\verbale-passo0.md`, black-box
//! evidence on the 9 color-type-6 media of `SAMPLES\DOCK-ADV`, no
//! LibreOffice source read; ratifica differita alla revisione di
//! serie T28): a color-type-6 PNG (RGBA, 8-bit, non-interlaced) no
//! longer rejects - the IDAT is inflated, the PNG row filters
//! unfiltered (all five, per row) and the planes split into the raw
//! RGB rows and the alpha plane (the I-07 amendment carries them
//! raw; the FlateDecode compression lives in `pdf-out`). A uniformly
//! 255 alpha drops the SMask (L4). A lying IHDR rejects on the
//! expected-size guard before any allocation (L2, anti-bomb).
//!
//! RED stage: compile-time - `RenderImagePixels` does not exist yet
//! (E0432), and `RenderImageXObject` has no `pixels` field (E0560).

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::{RenderImagePixels, RenderImageXObject};
use support::{
    DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, lying_png, png_filtered, ttf,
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

/// One inline drawing referencing `embed` (the T19 campaign shape;
/// the drawing namespaces live on the document root, which
/// `with_media` wires). The extent is the campaign figure: 1905000 x
/// 952500 EMU.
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

/// The clean scanlines of a 2 x 5 RGBA fixture: distinct bytes per
/// pixel so a wrong unfiltering cannot cancel out.
fn rgba_rows() -> Vec<Vec<u8>> {
    (0..5)
        .map(|y| {
            (0..2)
                .flat_map(|x| {
                    vec![
                        (10 * y + x * 4 + 1) as u8,
                        (10 * y + x * 4 + 2) as u8,
                        (10 * y + x * 4 + 3) as u8,
                        (200 + 10 * y + x) as u8,
                    ]
                })
                .collect()
        })
        .collect()
}

#[test]
fn an_rgba_image_decodes_into_split_planes_through_all_filters() {
    // L1 + L2: the color-6 PNG interns with the planes split - the
    // five PNG row filters exercised per scanline, the clean pixels
    // recovered byte for byte, the alpha plane separated.
    let dir = TempDir::new("rgba-planes");
    let rows = rgba_rows();
    let media = png_filtered(2, 5, 6, &rows, &[0, 1, 2, 3, 4]);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the RGBA channel is in vocabulary"
    );
    let mut rgb = Vec::new();
    let mut alpha = Vec::new();
    // Fixture fix (GREEN, documented): the RGBA scanline is
    // interleaved - the alpha byte sits at 4k+3, not in a tail - so
    // the expected planes de-interleave the clean rows.
    for row in &rows {
        rgb.extend_from_slice(&row[0..3]);
        rgb.extend_from_slice(&row[4..7]);
        alpha.push(row[3]);
        alpha.push(row[7]);
    }
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 2,
            height_px: 5,
            pixels: RenderImagePixels::SplitPlanes {
                rgb,
                alpha: Some(alpha),
            },
        }],
        "the decode splits the clean RGB rows and the alpha plane"
    );
}

#[test]
fn a_uniformly_opaque_rgba_image_drops_the_smask() {
    // L4: an alpha of 255 everywhere carries no SMask at all (the
    // reference keeps one: declared difference, zero visual impact -
    // measured on image1.png of DOCK-ADV).
    let dir = TempDir::new("rgba-opaque");
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), flat_png(2, 2, 6, 0xFF))],
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 2,
            height_px: 2,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: vec![0xFF; 12],
                alpha: None,
            },
        }],
        "a uniform 255 alpha is no transparency: no SMask"
    );
}

#[test]
fn a_uniform_partial_alpha_keeps_the_smask() {
    // The L4 boundary: only the uniform 255 drops the mask - a
    // uniform partial alpha is real transparency and stays.
    let dir = TempDir::new("rgba-partial");
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), flat_png(2, 2, 6, 0x80))],
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 2,
            height_px: 2,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: vec![0x80; 12],
                alpha: Some(vec![0x80; 4]),
            },
        }]
    );
}

#[test]
fn a_lying_ihdr_rejects_on_the_size_guard() {
    // L2 anti-bomb: an IHDR claiming 65535 x 65535 RGBA (17 GB of
    // expected plane data) with a tiny IDAT must reject honestly
    // BEFORE any allocation - never a panic, never an OOM.
    let dir = TempDir::new("rgba-bomb");
    let composed = fixture(
        &dir,
        vec![(
            "word/media/image1.png".to_string(),
            lying_png(65535, 65535, 6),
        )],
    );
    let FallbackDecision::Fallback(reasons) = composed.decision else {
        panic!("a lying IHDR is an honest rejection, not a conversion");
    };
    assert!(
        reasons.iter().any(|reason| matches!(
            reason,
            engine::FallbackReason { feature: docx_model::Feature::Other(text), .. }
                if text == "png: image data too large"
        )),
        "the reason names the size guard, got {reasons:?}"
    );
}

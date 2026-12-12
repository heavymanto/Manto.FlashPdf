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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the interlaced truecolor PNG decode (G3 lot 30, law
//! INTERLACE-CT23 of the image-deficit family,
//! `TMP\g3\wt-imgdeficit\verbale.md` §1.F and §4 RED-2; census
//! `TMP\g3\wt-interlace-ct23\passo0-census.txt`: 5 G3 portators - the
//! 1387 x 778 figures of the scientific-summary template L5-217/218/
//! 221/222/223, all colortype 2 depth 8 interlace 1, the declared
//! T28x-b lacuna ("the passthrough channel cannot carry interlaced
//! data") - and ZERO instances over cert-78 and laundered-50, so the
//! certified gates are immune by construction; ratifica differita
//! alla revisione di lotto): the Adam7 walk of T28x-b extends to the
//! truecolor channel. A colortype-2 interlaced PNG decodes through
//! the same pass geometry at bpp = 3 - every pass unfilters on its
//! own reduced scanlines (the five filters exercised across the
//! passes) and the clean RGB triples scatter byte for byte at their
//! full-resolution positions, no alpha (colortype 2 carries none; a
//! tRNS already rejects at the chunk walk). The expected-size guard
//! sums the SEVEN passes before the inflate: a lying IHDR rejects,
//! never allocates. The passthrough twin of the FLAT form is
//! untouched (the T19 suite pins it). The byte-static fixture of the
//! second test was encoded by the independent Python oracle
//! (`TMP\g3\wt-interlace-ct23\oracle.py`: hand-rolled Adam7 encoder +
//! PIL reference decode of the same bytes).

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

#[test]
fn an_interlaced_rgb_png_decodes_to_exact_planes() {
    // The portators' figure: an Adam7 colortype-2 PNG interns with the
    // planes split - every pass unfilters on its own reduced scanlines
    // (the five filters exercised across the passes, one distinct
    // filter per pass) and the clean triples scatter byte for byte at
    // their full-resolution positions. No alpha plane (colortype 2
    // carries none).
    let dir = TempDir::new("ct2-planes");
    // The odd 5 x 6 grid: every Adam7 pass runs with partial rows and
    // distinct bytes per pixel, so a wrong pass geometry or bpp cannot
    // cancel out.
    let rows: Vec<Vec<u8>> = (0..6)
        .map(|y| {
            (0..5)
                .flat_map(|x| {
                    vec![
                        (11 * y + 13 * x + 1) as u8,
                        (23 * y + 7 * x + 2) as u8,
                        (5 * y + 17 * x + 3) as u8,
                    ]
                })
                .collect()
        })
        .collect();
    let media = png_interlaced(5, 6, 2, &rows, &[0, 1, 2, 0, 3, 4, 0]);
    let composed = fixture(&dir, vec![("word/media/image1.png".to_string(), media)]);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the interlaced truecolor channel is in vocabulary"
    );
    let rgb: Vec<u8> = rows.concat();
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 5,
            height_px: 6,
            pixels: RenderImagePixels::SplitPlanes { rgb, alpha: None },
        }],
        "the de-interlacing scatters the clean triples into the full planes"
    );
}

/// The byte-static fixture of the independent Python oracle: an
/// interlaced truecolor PNG encoded by the hand-rolled Adam7 encoder
/// of `TMP\g3\wt-interlace-ct23\oracle.py` (7 x 5, one distinct filter
/// per pass), not by the Rust support builder.
const ORACLE_FIXTURE_PNG: &[u8] = &[
    0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d,
    0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x07, 0x00, 0x00, 0x00, 0x05,
    0x08, 0x02, 0x00, 0x00, 0x01, 0x71, 0xff, 0x51, 0x19, 0x00, 0x00, 0x00,
    0x75, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x60, 0x8d, 0x5a, 0xc0,
    0x68, 0xb8, 0x6d, 0x0f, 0xd3, 0xcc, 0x79, 0x25, 0x47, 0x7f, 0x4d, 0x60,
    0x90, 0xee, 0x58, 0xe7, 0xfe, 0xe4, 0x14, 0xc3, 0xfa, 0x33, 0x4d, 0xb7,
    0x35, 0xe6, 0x31, 0xfb, 0xd7, 0x70, 0xd9, 0xe5, 0x08, 0x7b, 0x36, 0x4b,
    0x85, 0xcc, 0x52, 0x64, 0x11, 0x28, 0x5c, 0x2e, 0xa6, 0xc7, 0x07, 0x44,
    0x2c, 0x5e, 0x4a, 0x59, 0x62, 0x4a, 0x7c, 0x40, 0x84, 0x60, 0x31, 0x68,
    0x65, 0x5f, 0x35, 0x6d, 0xba, 0xe3, 0x30, 0xf3, 0xb1, 0xf7, 0x86, 0x57,
    0x61, 0xc7, 0x3f, 0x26, 0xde, 0xfb, 0x91, 0xf3, 0xf5, 0x3f, 0x43, 0x49,
    0xaf, 0x7d, 0xfd, 0x12, 0xb7, 0xae, 0xdd, 0xbe, 0x53, 0x2f, 0x85, 0x2c,
    0x78, 0x19, 0xbd, 0x9a, 0x21, 0x69, 0x9b, 0x78, 0x26, 0x00, 0x97, 0x91,
    0x2d, 0x0a, 0x18, 0xde, 0x31, 0xef, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45,
    0x4e, 0x44, 0xae, 0x42, 0x60, 0x82,
];

/// The expected full-resolution RGB planes of the oracle fixture: the
/// PIL reference decode of the very same bytes (the oracle script
/// round-trips them through PIL before freezing the literals).
const ORACLE_EXPECTED_RGB: &[u8] = &[
    0x05, 0x5a, 0xa0, 0x10, 0x71, 0xa7, 0x1b, 0x88, 0xae, 0x26, 0x9f, 0xb5,
    0x31, 0xb6, 0xbc, 0x3c, 0xcd, 0xc3, 0x47, 0xe4, 0xca, 0x2a, 0x6b, 0xd5,
    0x35, 0x82, 0xdc, 0x40, 0x99, 0xe3, 0x4b, 0xb0, 0xea, 0x56, 0xc7, 0xf1,
    0x61, 0xde, 0xf8, 0x6c, 0xf5, 0xff, 0x4f, 0x7c, 0x0a, 0x5a, 0x93, 0x11,
    0x65, 0xaa, 0x18, 0x70, 0xc1, 0x1f, 0x7b, 0xd8, 0x26, 0x86, 0xef, 0x2d,
    0x91, 0x06, 0x34, 0x74, 0x8d, 0x3f, 0x7f, 0xa4, 0x46, 0x8a, 0xbb, 0x4d,
    0x95, 0xd2, 0x54, 0xa0, 0xe9, 0x5b, 0xab, 0x00, 0x62, 0xb6, 0x17, 0x69,
    0x99, 0x9e, 0x74, 0xa4, 0xb5, 0x7b, 0xaf, 0xcc, 0x82, 0xba, 0xe3, 0x89,
    0xc5, 0xfa, 0x90, 0xd0, 0x11, 0x97, 0xdb, 0x28, 0x9e,
];

#[test]
fn the_oracle_encoded_interlaced_rgb_png_decodes_to_exact_planes() {
    // The independent falsification: a fixture produced by an encoder
    // outside this codebase (the Python oracle) must decode to the
    // planes PIL reads out of the same bytes - a builder-side bug of
    // the Rust support cannot cancel out against this one.
    let dir = TempDir::new("ct2-oracle");
    let composed = fixture(
        &dir,
        vec![(
            "word/media/image1.png".to_string(),
            ORACLE_FIXTURE_PNG.to_vec(),
        )],
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the oracle's interlaced truecolor channel is in vocabulary"
    );
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 7,
            height_px: 5,
            pixels: RenderImagePixels::SplitPlanes {
                rgb: ORACLE_EXPECTED_RGB.to_vec(),
                alpha: None,
            },
        }],
        "the decode matches the PIL reference planes of the same fixture"
    );
}

#[test]
fn a_lying_interlaced_rgb_ihdr_rejects_on_the_guard() {
    // The T28x-b anti-bomb law over the seven passes, truecolor arm:
    // a lying IHDR claiming 65535 x 65535 must reject on the
    // expected-size guard BEFORE any pass is read - never allocate,
    // never panic.
    let dir = TempDir::new("ct2-lying");
    let media = lying_png_interlaced(65535, 65535, 2);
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

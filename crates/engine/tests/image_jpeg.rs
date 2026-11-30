// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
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

//! L1 end-to-end tests of the JPEG image channel (campaign DOCX-NEW,
//! causa 2 IMG-FORMATI, law L-JPEG): a JPEG media part (SOI marker,
//! 1 or 3 components - the census of the corpus: 35 baseline RGB, 8
//! progressive RGB, 1 grayscale, zero CMYK) travels verbatim to the
//! renderer as a `/DCTDecode` stream - no decoding, no re-encoding,
//! no new dependency (PDF carries JPEG natively). The header walk
//! reads the SOF for the pixel dimensions.
//!
//! Before the law a JPEG was the honest rejection "png: not a PNG
//! stream" (44 parts over 16 documents of the corpus).

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::RenderImagePixels;

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// A minimal JPEG: SOI + APP0(JFIF) + SOF0 (8-bit, h=240, w=320, 3
/// components) + SOS header + entropy + EOI. The engine reads the
/// SOF facts; the renderer carries the bytes verbatim.
fn minimal_jpeg() -> Vec<u8> {
    let mut j = vec![0xFF, 0xD8]; // SOI
    // APP0 JFIF
    j.extend_from_slice(&[0xFF, 0xE0, 0x00, 0x10]);
    j.extend_from_slice(b"JFIF\x00");
    j.extend_from_slice(&[0x01, 0x02, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00]);
    // SOF0: precision 8, height 240, width 320, 3 components
    j.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
    j.extend_from_slice(&240u16.to_be_bytes());
    j.extend_from_slice(&320u16.to_be_bytes());
    j.push(3);
    j.extend_from_slice(&[0x01, 0x22, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01]);
    // DQT (stub), DHT (stub), SOS
    j.extend_from_slice(&[0xFF, 0xDB, 0x00, 0x43]);
    j.extend_from_slice(&[0u8; 65]);
    j.extend_from_slice(&[0xFF, 0xC4, 0x00, 0x1C]);
    j.extend_from_slice(&[0u8; 26]);
    j.extend_from_slice(&[
        0xFF, 0xDA, 0x00, 0x0C, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3F, 0x00,
    ]);
    // entropy data + EOI
    j.extend_from_slice(&[0x12, 0x34, 0x56, 0x78]);
    j.extend_from_slice(&[0xFF, 0xD9]);
    j
}

/// The campaign image paragraph, referencing the JPEG part.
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
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="immagine.jpg"/><pic:cNvPicPr/></pic:nvPicPr>"#,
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

fn spec(jpeg: Vec<u8>) -> DocxSpec {
    DocxSpec::a4(&[])
        .with_extra_body(&image_paragraph("rIdMedia1"))
        .with_styles(&styles())
        .with_media("word/media/pic.jpg", jpeg)
}

#[test]
fn jpeg_interns_verbatim_with_sof_dimensions() {
    let dir = TempDir::new("jpeg-intern");
    write_probe_font(&dir);
    let jpeg = minimal_jpeg();
    let docx = dir.write("input.docx", &docx_bytes(&spec(jpeg.clone())));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    // The honest reason of the non-PNG channel is gone.
    match &composed.decision {
        engine::FallbackDecision::Fallback(reasons) => {
            assert!(
                !reasons.iter().any(|r| matches!(
                    &r.feature,
                    docx_model::Feature::Other(s) if s.contains("png:")
                )),
                "unexpected honest reasons: {reasons:?}"
            );
        }
        engine::FallbackDecision::Convert => {}
    }
    // The image interns with the SOF facts and the verbatim payload.
    assert_eq!(composed.document.images.len(), 1);
    let image = &composed.document.images[0];
    assert_eq!(image.width_px, 320);
    assert_eq!(image.height_px, 240);
    match &image.pixels {
        RenderImagePixels::Dct { data, components } => {
            assert_eq!(components, &3);
            assert_eq!(data, &jpeg);
        }
        other => panic!("expected the Dct payload, got {other:?}"),
    }
}

#[test]
fn jpeg_emits_a_dctdecode_stream() {
    let dir = TempDir::new("jpeg-render");
    write_probe_font(&dir);
    let jpeg = minimal_jpeg();
    let docx = dir.write("input.docx", &docx_bytes(&spec(jpeg.clone())));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let pdf = engine.convert(&docx).expect("the fixture converts");
    let text = String::from_utf8_lossy(&pdf.pdf);
    assert!(text.contains("/DCTDecode"), "no DCTDecode in the output");
    assert!(
        pdf.pdf.windows(2).any(|w| w == &jpeg[..2]),
        "no SOI in the output"
    );
}

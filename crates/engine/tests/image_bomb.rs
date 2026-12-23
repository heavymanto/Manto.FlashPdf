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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The IDAT bomb regression (the 6 dic 2026 incident order, point 3:
//! the defensive parsing limits): the lying-IHDR guard of T28e law
//! L2 checked the EXPECTED size before the inflate, but the inflate
//! itself followed the stream to its end - a truthful IHDR over a
//! bomb IDAT (deflate expands ~1000:1) inflated the whole bomb into
//! memory before the length check spoke. The inflate is capped at
//! expected + 1 now: the bomb reads one byte past its claim and
//! dies on the same honest rejection, never on an allocation.
//!
//! The bomb here decompresses to one gigabyte of zeros under an
//! IHDR claiming 1x1 RGBA (5 expected bytes): before the cap this
//! test allocated the gigabyte to say the same sentence.

mod support;

use std::io::Write;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the T19 image suite (the same docDefaults
/// and empty Normal of `image_rgba.rs`).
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

/// One inline drawing referencing `embed` (the campaign shape of
/// `image_rgba.rs`, verbatim).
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

/// One PNG chunk with a zero CRC (the parser walks lengths, not
/// checksums).
fn chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(12 + data.len());
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&[0, 0, 0, 0]);
    out
}

/// The bomb: a 1x1 RGBA PNG (5 expected raw bytes) whose IDAT is a
/// zlib stream of ONE GIGABYTE of zeros (compressed on the fly -
/// the raw gigabyte is never held, only the ~1 MB stream).
fn bomb_png() -> Vec<u8> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&1u32.to_be_bytes());
    ihdr.extend_from_slice(&1u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // depth 8, RGBA, no interlace
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    let zero = [0u8; 65536];
    for _ in 0..16 * 1024 {
        encoder.write_all(&zero).expect("the bomb compresses");
    }
    let idat = encoder.finish().expect("the bomb closes");
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&chunk(b"IHDR", &ihdr));
    png.extend_from_slice(&chunk(b"IDAT", &idat));
    png.extend_from_slice(&chunk(b"IEND", &[]));
    png
}

/// The fixture of the image suite: one document, one drawing, the
/// bomb as its media.
fn fixture(dir: &TempDir, png: Vec<u8>) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: image_paragraph("rIdMedia1"),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: vec![("word/media/image1.png".to_string(), png)],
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
fn an_idat_bomb_rejects_before_the_allocation() {
    // The 6 dic 2026 incident order, point 3: the inflate of an
    // IDAT is capped at the expected size plus one byte, so a bomb
    // under a truthful IHDR dies on the honest length rejection -
    // the very sentence the uncapped inflate said AFTER inflating
    // the whole bomb into memory.
    let dir = TempDir::new("idat-bomb");
    let composed = fixture(&dir, bomb_png());
    let FallbackDecision::Fallback(reasons) = composed.decision else {
        panic!("an IDAT bomb is an honest rejection, not a conversion");
    };
    assert!(
        reasons.iter().any(|reason| matches!(
            reason,
            engine::FallbackReason { feature: docx_model::Feature::Other(text), .. }
                if text == "png: truncated image data"
        )),
        "the reason names the capped length check, got {reasons:?}"
    );
}

/// A PNG claiming just over 100 megapixels with an almost empty IDAT.
fn oversized_png(depth: u8, color_type: u8, interlace: u8) -> Vec<u8> {
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&10_001u32.to_be_bytes());
    ihdr.extend_from_slice(&10_001u32.to_be_bytes());
    ihdr.extend_from_slice(&[depth, color_type, 0, 0, interlace]);
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(&[0u8; 16]).expect("the stub compresses");
    let idat = encoder.finish().expect("the stub closes");
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&chunk(b"IHDR", &ihdr));
    if color_type == 3 {
        png.extend_from_slice(&chunk(b"PLTE", &[0, 0, 0, 255, 255, 255]));
    }
    png.extend_from_slice(&chunk(b"IDAT", &idat));
    png.extend_from_slice(&chunk(b"IEND", &[]));
    png
}

#[test]
fn every_decoded_channel_reads_the_pixel_guard() {
    // The pixel guard covers the channels added after it: flat gray,
    // interlaced gray, interlaced palette and interlaced truecolor.
    for (depth, color_type, interlace) in [(1, 0, 0), (1, 0, 1), (1, 3, 1), (8, 2, 1)] {
        let dir = TempDir::new("pixel-guard");
        let composed = fixture(&dir, oversized_png(depth, color_type, interlace));
        let FallbackDecision::Fallback(reasons) = composed.decision else {
            panic!("an oversized PNG is an honest rejection");
        };
        assert!(
            reasons.iter().any(|reason| matches!(
                &reason.feature,
                docx_model::Feature::Other(text) if text == "png: too many pixels"
            )),
            "color type {color_type}, interlace {interlace}: got {reasons:?}"
        );
    }
}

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

//! L1 tests of the law L-EMF: an Enhanced Metafile media part is a
//! vector figure. Its records (the published MS-EMF format) become one
//! page of fills, strokes and real text, embedded through the PDF
//! figure channel (T31h). Before the law the part fell through to the
//! PNG channel as "png: not a PNG stream" and the figure was lost
//! (L5-230: 43% of the characters of the document).

mod support;

use std::io::Read;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderImagePixels;

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles, as in the TIFF suite.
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

/// One centered inline drawing referencing `embed` at 1905000 x 952500
/// EMU (3000 x 1500 twips), the T19 campaign shape.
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
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="figure.emf"/><pic:cNvPicPr/></pic:nvPicPr>"#,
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

fn record(kind: u32, words: &[i32]) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    out.extend((8 + 4 * words.len() as u32).to_le_bytes());
    for word in words {
        out.extend(word.to_le_bytes());
    }
    out
}

/// A 1000 x 500 device pixel metafile at 0.1 mm per pixel.
fn emf(records: &[Vec<u8>]) -> Vec<u8> {
    let mut header = vec![0i32; 20];
    header[2] = 1000;
    header[3] = 500;
    header[6] = 10_000;
    header[7] = 5_000;
    header[8] = 0x464D_4520;
    header[9] = 0x1_0000;
    header[16] = 1000;
    header[17] = 500;
    header[18] = 100;
    header[19] = 50;
    let mut out = record(1, &header);
    for part in records {
        out.extend(part);
    }
    out.extend(record(14, &[0, 0, 20]));
    out
}

/// `EMR_EXTTEXTOUTW` at (x, y) with a 40 unit advance per character.
fn text(x: i32, y: i32, value: &str) -> Vec<u8> {
    let units: Vec<u16> = value.encode_utf16().collect();
    let padded = units.len().div_ceil(2);
    let count = units.len() as i32;
    let mut words = vec![0, 0, 0, 0, 2, 0, 0, x, y, count, 76, 0, 0, 0, 0, 0];
    words.push(76 + 4 * padded as i32);
    for pair in units.chunks(2) {
        let high = pair.get(1).copied().unwrap_or(0);
        words.push(i32::from(pair[0]) | (i32::from(high) << 16));
    }
    words.extend(units.iter().map(|_| 40));
    record(84, &words)
}

fn font(height: i32, escapement: i32) -> Vec<u8> {
    let mut words = vec![2, height, 0, escapement, escapement, 400, 0, 0];
    let mut face = [0i32; 16];
    for (index, unit) in "Probe".encode_utf16().enumerate() {
        face[index / 2] |= i32::from(unit) << (16 * (index % 2));
    }
    words.extend(face);
    record(82, &words)
}

/// A red `PATCOPY` cell, a blue line, a green path and two texts.
fn sample() -> Vec<u8> {
    emf(&[
        record(39, &[1, 0, 0x0000_00FF, 0]),
        record(37, &[1]),
        record(76, &[0, 0, 0, 0, 100, 50, 200, 100, 0x00F0_0021]),
        record(38, &[3, 0, 5, 0, 0x00FF_0000]),
        record(37, &[3]),
        record(27, &[0, 400]),
        record(54, &[1000, 400]),
        record(39, &[4, 0, 0x0000_FF00, 0]),
        record(37, &[4]),
        record(59, &[]),
        record(27, &[500, 100]),
        record(5, &[0, 0, 0, 0, 3, 550, 50, 600, 50, 650, 100]),
        record(61, &[]),
        record(60, &[]),
        record(62, &[0, 0, 0, 0]),
        font(-80, 0),
        record(37, &[2]),
        text(100, 200, "abc"),
        font(-80, 900),
        record(37, &[2]),
        text(900, 400, "ab"),
    ])
}

fn fixture(media: Vec<u8>) -> Composed {
    let dir = TempDir::new("image-emf");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: image_paragraph("rIdMedia1"),
            styles_xml: Some(styles()),
            media: vec![("word/media/image1.emf".to_string(), media)],
            ..DocxSpec::a4(&["Body text"])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The first content stream of the figure page, inflated: the one
/// deflated stream that carries drawing operators.
fn figure_content(pdf: &[u8]) -> String {
    let mut from = 0;
    while let Some(at) = pdf[from..].windows(7).position(|w| w == b"stream\n") {
        from += at + 7;
        let mut out = Vec::new();
        let _ = flate2::read::ZlibDecoder::new(&pdf[from..]).read_to_end(&mut out);
        if out.windows(3).any(|w| w == b"BT\n") {
            return String::from_utf8_lossy(&out).into_owned();
        }
    }
    panic!("the figure has no page content");
}

#[test]
fn an_emf_becomes_a_vector_figure_with_fills_strokes_and_text() {
    let composed = fixture(sample());
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.images.len(), 1);
    let RenderImagePixels::Pdf(pdf) = &composed.document.images[0].pixels else {
        panic!("the metafile travels as a PDF figure");
    };
    let content = figure_content(pdf);
    assert!(content.contains("1 0 0 rg"), "the red cell: {content}");
    assert!(content.contains("0 0 1 RG"), "the blue line: {content}");
    assert!(content.contains("0 1 0 rg"), "the green path: {content}");
    assert_eq!(content.matches("Tj").count(), 5, "abc and ab: {content}");
    assert_eq!(
        content.matches("0 1 -1 0 ").count(),
        2,
        "the 90 degree text rotates: {content}"
    );
}

#[test]
fn the_text_advances_follow_the_record() {
    let composed = fixture(sample());
    let RenderImagePixels::Pdf(pdf) = &composed.document.images[0].pixels else {
        panic!("the metafile travels as a PDF figure");
    };
    let content = figure_content(pdf);
    let pens: Vec<f64> = content
        .lines()
        .filter_map(|line| {
            line.strip_prefix("1 0 0 1 ")?
                .split(' ')
                .next()?
                .parse()
                .ok()
        })
        .collect();
    assert_eq!(pens.len(), 3, "{content}");
    // 40 units of 0.1 mm each: 4 mm, one figure scale for both steps.
    let (first, second) = (pens[1] - pens[0], pens[2] - pens[1]);
    assert!((first - second).abs() < 0.01, "{pens:?}");
    let left = pens[0] / 100.0;
    assert!((first / left - 40.0).abs() < 0.05, "{pens:?}");
}

#[test]
fn an_emf_that_draws_nothing_is_an_honest_rejection() {
    let composed = fixture(emf(&[]));
    let FallbackDecision::Fallback(reasons) = &composed.decision else {
        panic!("an empty metafile keeps its reason");
    };
    assert!(format!("{reasons:?}").contains("emf:"), "{reasons:?}");
}

#[test]
fn a_broken_emf_never_panics() {
    let whole = sample();
    for cut in (44..whole.len()).step_by(52) {
        fixture(whole[..cut].to_vec());
    }
    for at in (108..whole.len()).step_by(44) {
        let mut hostile = whole.clone();
        hostile[at..(at + 4).min(whole.len())].fill(0x7F);
        fixture(hostile);
    }
}

/// L-EMF (R-17): a 16 bit bitmap keeps five bits a channel (the licence
/// badge of L6-115).
#[test]
fn a_sixteen_bit_bitmap_is_drawn() {
    // Two pixels, red and blue: a 40 byte header, one 4 byte row.
    let mut words = vec![0, 0, 100, 100, 10, 10, 0, 0, 2, 1, 80, 40, 120, 4, 0];
    words.extend([0x00CC_0020, 80, 40]);
    words.extend([40, 2, 1, 1 | 16 << 16, 0, 4, 0, 0, 0, 0]);
    words.push(0x7C00 | 0x001F << 16);
    let composed = fixture(emf(&[record(81, &words)]));
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.images.len(), 1);
}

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

//! L1 tests of the law L-WMF: a placeable Windows Metafile is a vector
//! figure, played like its Enhanced twin. Before the law the part fell
//! through to the PNG channel as "png: not a PNG stream" and the figure was
//! lost (16 documents of the DOCX-NEW corpus).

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
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="figure.wmf"/><pic:cNvPicPr/></pic:nvPicPr>"#,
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

fn record(kind: u16, words: &[i16]) -> Vec<u8> {
    let mut out = (3 + words.len() as u32).to_le_bytes().to_vec();
    out.extend(kind.to_le_bytes());
    out.extend(words.iter().flat_map(|word| word.to_le_bytes()));
    out
}

/// A 1000 x 500 unit metafile at 500 units per inch: 144 x 72 pt.
fn wmf(records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![0xD7, 0xCD, 0xC6, 0x9A, 0, 0];
    for word in [0i16, 0, 1000, 500, 500, 0, 0, 0] {
        out.extend(word.to_le_bytes());
    }
    out.extend([1, 0, 9, 0, 0, 3]);
    out.resize(40, 0);
    for part in records {
        out.extend(part);
    }
    out.extend(record(0, &[]));
    out
}

fn letters(pair: &[u8; 2]) -> i16 {
    i16::from_le_bytes(*pair)
}

/// A red cell, a blue line, a green triangle on a freed slot, two texts.
fn sample() -> Vec<u8> {
    let mut font = vec![-80, 0, 0, 0, 400, 0, 0, 0, 0];
    font.extend([letters(b"Pr"), letters(b"ob"), letters(b"e\0")]);
    let mut spaced = vec![200, 100, 3, 0, letters(b"ab"), letters(b"c\0")];
    spaced.extend([40, 40, 40]);
    wmf(&[
        record(0x020B, &[0, 0]),
        record(0x020C, &[500, 1000]),
        record(0x02FC, &[0, 0x00FF, 0, 0]),
        record(0x012D, &[0]),
        record(0x061D, &[0x0021, 0x00F0, 100, 200, 50, 100]),
        record(0x02FA, &[0, 5, 0, 0, 0x00FF]),
        record(0x012D, &[1]),
        record(0x0214, &[400, 0]),
        record(0x0213, &[400, 1000]),
        record(0x01F0, &[0]),
        record(0x02FC, &[0, -256, 0, 0]),
        record(0x012D, &[0]),
        record(0x0324, &[3, 500, 100, 600, 100, 550, 50]),
        record(0x02FB, &font),
        record(0x012D, &[2]),
        record(0x0A32, &spaced),
        record(0x0521, &[2, letters(b"ab"), 300, 700]),
    ])
}

/// A family of the symbol ladder with a script l and a dieresis.
fn ladder() -> FaceSpec {
    FaceSpec {
        family: "Segoe UI".to_string(),
        ..FaceSpec::probe()
    }
    .with_glyph('\u{2113}', 700)
    .with_glyph('\u{a8}', 300)
}

/// One text of `bytes` in the font `name` with a `charset`.
fn lettering(name: &[u8], charset: i16, bytes: [u8; 2]) -> Vec<u8> {
    let mut font = vec![-80, 0, 0, 0, 400, 0, charset << 8, 0, 0];
    let mut face = name.to_vec();
    face.resize(name.len() / 2 * 2 + 2, 0);
    font.extend(face.chunks(2).map(|pair| letters(&[pair[0], pair[1]])));
    wmf(&[
        record(0x020C, &[500, 1000]),
        record(0x02FB, &font),
        record(0x012D, &[0]),
        record(0x0521, &[2, letters(&bytes), 100, 100]),
    ])
}

/// Whether the figure of `media` embeds the ladder family.
fn borrows(media: Vec<u8>) -> bool {
    let composed = fixture(media);
    let RenderImagePixels::Pdf(pdf) = &composed.document.images[0].pixels else {
        panic!("the metafile travels as a PDF figure");
    };
    pdf.windows(7).any(|w| w == b"SegoeUI")
}

fn fixture(media: Vec<u8>) -> Composed {
    let dir = TempDir::new("image-wmf");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("Zsymbols.ttf", &ttf(&ladder()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            extra_body: image_paragraph("rIdMedia1"),
            styles_xml: Some(styles()),
            media: vec![("word/media/image1.wmf".to_string(), media)],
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
fn a_wmf_becomes_a_vector_figure_with_fills_strokes_and_text() {
    let composed = fixture(sample());
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(composed.document.images.len(), 1);
    let RenderImagePixels::Pdf(pdf) = &composed.document.images[0].pixels else {
        panic!("the metafile travels as a PDF figure");
    };
    let content = figure_content(pdf);
    assert!(content.contains("1 0 0 rg"), "the red cell: {content}");
    assert!(content.contains("0 0 1 RG"), "the blue line: {content}");
    assert!(content.contains("0 1 0 rg"), "the green shape: {content}");
    let pens: Vec<f64> = content
        .lines()
        .filter_map(|line| line.strip_prefix("1 0 0 1 ")?.split(' ').next())
        .filter_map(|pen| pen.parse().ok())
        .collect();
    assert!(pens.len() >= 4, "abc letter by letter, then ab: {content}");
    // 40 units of the 500 in an inch, from the unit 100.
    let (first, second) = (pens[1] - pens[0], pens[2] - pens[1]);
    assert!((first - second).abs() < 0.01, "{pens:?}");
    assert!((first / pens[0] - 0.4).abs() < 0.005, "{pens:?}");
}

#[test]
fn mt_extra_draws_its_signs_from_the_symbol_ladder() {
    for charset in [0, 1, 2] {
        assert!(borrows(lettering(b"MT Extra", charset, *b"l&")));
    }
    assert!(!borrows(lettering(b"Probe", 0, *b"l&")), "plain letters");
    assert!(
        !borrows(lettering(b"MT Extra", 1, *b"qq")),
        "a code without a sign stays an empty box"
    );
}

#[test]
fn a_wmf_that_draws_nothing_is_an_honest_rejection() {
    let composed = fixture(wmf(&[]));
    let FallbackDecision::Fallback(reasons) = &composed.decision else {
        panic!("an empty metafile keeps its reason");
    };
    assert!(format!("{reasons:?}").contains("wmf:"), "{reasons:?}");
}

#[test]
fn a_broken_wmf_never_panics() {
    let whole = sample();
    for cut in (4..whole.len()).step_by(14) {
        fixture(whole[..cut].to_vec());
    }
    for at in (6..whole.len()).step_by(10) {
        for value in [0x7F, 0xFF] {
            let mut hostile = whole.clone();
            hostile[at..(at + 4).min(whole.len())].fill(value);
            fixture(hostile);
        }
    }
}

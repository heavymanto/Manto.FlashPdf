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

//! The embedded PDF images of the ADV1 papers (T31h, laws L1/L2 of
//! the passo-0 verbale `TMP\t31\imgpdf\verbale-passo0.md`, ratifica
//! differita): the charts of `2512.07533v1` and `2608.30231v1` are
//! single-page vector PDFs in `word/media/` - LibreOffice imports
//! them as vector figures (their axis labels are extractable text
//! in the golden), while the engine rejected them as
//! `png: not a PNG stream`.
//!
//! Law L1: a media part whose bytes start with `%PDF-` is an image
//! - interned with its raw bytes, no fallback reason. Law L2: a
//! part that smells like a PDF but does not load reports one
//! honest `pdf: ...` reason.

mod support;

use docx_model::Feature;
use engine::{Engine, EngineOptions};
use pdf_out::{RenderImagePixels, RenderImageXObject};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// One minimal single-page vector PDF, hand-rolled with a computed
/// classic xref (deterministic): a stroked rectangle and one
/// Helvetica text run, `/F1` in the page resources, MediaBox
/// `[0 0 200 100]`.
pub(crate) fn minimal_pdf() -> Vec<u8> {
    let stream = b"1 0 0 RG\n10 10 180 80 re S\nBT /F1 12 Tf 20 50 Td (Chart) Tj ET\n";
    let objects: Vec<String> = vec![
        "<< /Type /Catalog /Pages 2 0 R >>".to_string(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_string(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 200 100] \
         /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"
            .to_string(),
        format!("<< /Length {} >>\nstream\n{}\nendstream", stream.len(), {
            let text = String::from_utf8_lossy(stream).to_string();
            text.trim_end_matches('\n').to_string()
        }),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string(),
    ];
    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::new();
    for (index, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{}\nendobj\n", index + 1, body));
    }
    let xref_at = pdf.len();
    pdf.push_str("xref\n0 6\n0000000000 65535 f \n");
    for offset in &offsets {
        pdf.push_str(&format!("{offset:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref_at}\n%%EOF\n"
    ));
    pdf.into_bytes()
}

/// One centered image paragraph carrying an inline drawing that
/// references `embed` (the campaign shape, 1905000 x 952500 EMU).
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
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="chart.pdf"/><pic:cNvPicPr/></pic:nvPicPr>"#,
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

/// The corpus styles (one Probe face at 11 pt).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    )
}

/// Composes one body-text paragraph plus the image paragraph, with
/// the given media part wired as `rIdMedia1`.
fn fixture(dir: &TempDir, part: &str, bytes: Vec<u8>) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: image_paragraph("rIdMedia1"),
            styles_xml: Some(styles()),
            media: vec![(part.to_string(), bytes)],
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
fn an_embedded_pdf_interns_as_a_form_image() {
    // Law L1: the part starts with %PDF- so it is a PDF image -
    // interned with its raw bytes, zero fallback reasons.
    let dir = TempDir::new("pdf-image");
    let bytes = minimal_pdf();
    let composed = fixture(&dir, "word/media/chart.pdf", bytes.clone());
    assert_eq!(
        composed.decision,
        engine::FallbackDecision::Convert,
        "a loadable embedded PDF is no fallback reason"
    );
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 0,
            height_px: 0,
            pixels: RenderImagePixels::Pdf(bytes),
        }],
        "the raw PDF bytes travel to the renderer (L1)"
    );
    // The placement is the image law (T19): the figure alone on its
    // centered line.
    let image_line = &composed.document.pages[0].lines[1];
    assert_eq!(image_line.images.len(), 1);
    assert_eq!(image_line.images[0].image, 0);
}

#[test]
fn a_broken_embedded_pdf_reports_one_honest_reason() {
    // Law L2: a part that smells like a PDF but does not load
    // reports one honest `pdf: ...` reason (never a panic, never a
    // silent drop).
    let dir = TempDir::new("pdf-broken");
    let mut bytes = b"%PDF-1.4\nthis is not really a pdf\n".to_vec();
    bytes.extend_from_slice(&minimal_pdf()[..8]);
    let composed = fixture(&dir, "word/media/chart.pdf", bytes);
    assert!(
        matches!(composed.decision, engine::FallbackDecision::Fallback(_)),
        "a broken embedded PDF is an honest fallback"
    );
    let reasons: Vec<&str> = match &composed.decision {
        engine::FallbackDecision::Fallback(reasons) => reasons
            .iter()
            .map(|r| match &r.feature {
                Feature::Other(text) => text.as_str(),
                other => panic!("unexpected feature {other:?}"),
            })
            .collect(),
        other => panic!("expected a fallback, got {other:?}"),
    };
    assert_eq!(reasons.len(), 1, "one reason, once: {reasons:?}");
    assert!(
        reasons[0].starts_with("pdf:"),
        "the reason names the pdf channel: {reasons:?}"
    );
}

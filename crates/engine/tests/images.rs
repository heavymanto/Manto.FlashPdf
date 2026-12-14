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

//! L1 tests of the inline-image law end to end (task T19, campaign
//! «50 uguali», cause C4; laws in `TMP\t19\passo0\verbale-passo0.md`,
//! black-box evidence, no LibreOffice source read; ratifica
//! differita alla chiusura campagna). The probe-face numbers, frozen
//! by the T17 fixtures:
//!
//! - Probe 11 pt (docDefaults): A = 176, D = 44, single = 220,
//!   after = 200, line = 276 -> extra = 33;
//! - the campaign figure: extent 1905000 x 952500 EMU = 3000 x 1500
//!   twips (150 x 75 pt), a 6 x 3 pixel flat PNG;
//! - **the image line metrics law** (L-IMGLINE errata, G3: the
//!   auto-276 excess below the image is 0.15 x single = 33 tw,
//!   measured on the mkt-06 corpus golden - the old "the
//!   pilcrow's 44" was a misattribution): ascent = max(pilcrow ascent,
//!   image height) = 1500, descent = 33 under the 276-auto
//!   docDefaults (0 under single), single = 0 - so the image->caption boundary
//!   fits (20.50 pt measured, the 39-tw excess of the real Cambria
//!   corpus) and the image->image boundary lands at
//!   4406: a font single of 258 tw would add ~1.9 pt and break both;
//! - body baseline 896, image baseline 2673 = 896 + D 44 + A 1500 +
//!   extra 33 + after 200, caption baseline (9 pt, A = 144, D = 36,
//!   extra = 27) 3050 = 2673 + 33 + 144 + 0 + 200;
//! - the column is 10466 tw: a centered 3000 tw image starts at
//!   720 + (10466 - 3000) / 2 = 4453.
//!
//! RED stage: compile-time - the `images` vocabulary of the I-07
//! amendment (`RenderImage`, `RenderImageXObject`) does not exist
//! yet, and the PNG helpers land in the shared support with this
//! suite.

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use pdf_out::{RenderImage, RenderImagePixels, RenderImageXObject};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, png_idat, ttf};

/// The corpus styles: docDefaults (Probe 11 pt, after=200, line=276),
/// an empty default paragraph style and the table chain of the T17
/// fixtures (the cell-image probe needs an in-vocabulary table).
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
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Grigliatabella">"#,
            r#"<w:name w:val="Table Grid"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
            r#"</w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One inline drawing referencing `embed` (the campaign shape; the
/// drawing namespaces live on the document root, which `with_media`
/// wires). The extent is the campaign figure: 1905000 x 952500 EMU.
fn inline_drawing(embed: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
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
            r#"</wp:inline></w:drawing></w:r>"#,
        ),
        embed
    )
}

/// One centered image paragraph.
fn image_paragraph(embed: &str) -> String {
    format!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{}</w:p>"#,
        inline_drawing(embed)
    )
}

/// One caption paragraph at 9 pt (sz 18).
fn caption_paragraph() -> String {
    concat!(
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
        r#"<w:t xml:space="preserve">didascalia</w:t></w:r></w:p>"#
    )
    .to_string()
}

/// One in-vocabulary single-cell table (the T17 grid shape) whose
/// cell carries the given content.
fn table_with_cell(content: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4675"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        content
    )
}

/// Composes a document whose body carries one paragraph ("Body text",
/// body[0]) and the raw `body` XML (body[1] on) against the corpus
/// styles, with `media` parts reachable through `rIdMedia<n>`.
fn fixture(dir: &TempDir, media: Vec<(String, Vec<u8>)>, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: vec!["Body text".to_string()],
            extra_body: body.to_string(),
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

/// The baselines of every line of page `index`.
fn baselines(composed: &Composed, index: usize) -> Vec<i32> {
    composed.document.pages[index]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn an_inline_image_composes_its_own_centered_line() {
    // The campaign shape: body text, a centered 3000 x 1500 tw
    // figure, a 9 pt caption. The image is an unbreakable inline box
    // that always sits alone on its line, its bottom on the
    // baseline, and the PNG travels as a verbatim IDAT passthrough.
    let dir = TempDir::new("image-line");
    let media = flat_png(6, 3, 2, 0x7B);
    let body = image_paragraph("rIdMedia1") + &caption_paragraph();
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media.clone())],
        &body,
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a resolvable inline image is no fallback reason"
    );
    assert_eq!(composed.document.pages.len(), 1);
    assert_eq!(baselines(&composed, 0), vec![896, 2673, 3050]);

    let image_line = &composed.document.pages[0].lines[1];
    assert!(
        image_line.runs.is_empty(),
        "the image sits alone on its line (mixed text+image is a declared lacuna)"
    );
    assert_eq!(
        image_line.images,
        vec![RenderImage {
            image: 0,
            x_tw: Twips::new(4453),
            y_tw: Twips::new(0),
            width_tw: Twips::new(3000),
            height_tw: Twips::new(1500),
            floating: false,
            behind_doc: false,
            crop: None,
        }],
        "the centered figure: 720 + (10466 - 3000) / 2, extent from EMU"
    );
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 6,
            height_px: 3,
            pixels: RenderImagePixels::PassthroughIdat(png_idat(&media)),
        }],
        "the PNG bytes intern as one XObject"
    );
}

#[test]
fn the_same_part_interns_one_xobject_and_pins_the_boundary() {
    // Two figure paragraphs on the same part: one XObject (the
    // interning mirrors the font law), and the image -> image
    // boundary lands at 4406 = 2673 + D 33 + A 1500 + extra 0 +
    // after 200 - the auto excess of L-IMGLINE under the 276
    // docDefaults (the single = 0 half of the metrics law).
    let dir = TempDir::new("image-interning");
    let media = flat_png(4, 2, 2, 0x42);
    let body = image_paragraph("rIdMedia1") + &image_paragraph("rIdMedia1");
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
    assert_eq!(baselines(&composed, 0), vec![896, 2673, 4406]);
    assert_eq!(
        composed.document.images.len(),
        1,
        "the same part interns once, like the font law"
    );
    assert_eq!(
        composed.document.pages[0].lines[1].images[0].image, 0,
        "both figure lines reference the interned XObject"
    );
    assert_eq!(composed.document.pages[0].lines[2].images[0].image, 0);
}

#[test]
fn a_gray_alpha_png_is_an_honest_fallback() {
    // Color type 4 (grayscale + alpha): outside the vocabulary even
    // after T28e (only 2 and 6 decode), so the walk reports a typed
    // reason naming the PNG channel and no image travels to the
    // document. The T19 pin used color type 6, which T28e moved
    // into the vocabulary (flip documented in the RED).
    let dir = TempDir::new("image-alpha");
    let media = flat_png(4, 2, 4, 0x42);
    let body = image_paragraph("rIdMedia1") + &caption_paragraph();
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    let FallbackDecision::Fallback(reasons) = composed.decision else {
        panic!("a grayscale+alpha image must report a fallback reason");
    };
    assert!(
        reasons.iter().any(|reason| matches!(
            &reason.feature,
            Feature::Other(text) if text == "png: color type 4"
        )),
        "the reason names the PNG channel, got {reasons:?}"
    );
    assert!(
        composed.document.images.is_empty(),
        "no XObject for a rejected PNG"
    );
}

#[test]
fn an_anchored_image_inside_a_table_cell_is_an_honest_fallback() {
    // T31o errata of the T19 pin: an INLINE image inside a cell now
    // composes its own line (the body T19 law on the cell box) and
    // converts — the old blind reason is gone. What stays honest is
    // the non-inline wrap: the anchored-shape laws (T22d/T22f) are
    // body-only, a declared lacuna with zero real instances. The
    // table itself is in vocabulary (no Feature::Table reason).
    let dir = TempDir::new("image-in-cell");
    let media = flat_png(2, 2, 2, 0x99);
    let cell = concat!(
        r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
        r#"<w:r><w:drawing>"#,
        r#"<wp:anchor behindDoc="0" distT="0" distB="0" distL="0" distR="0" "#,
        r#"simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
        r#"<wp:simplePos x="0" y="0"/>"#,
        r#"<wp:positionH relativeFrom="column"><wp:posOffset>2011680</wp:posOffset></wp:positionH>"#,
        r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>822960</wp:posOffset></wp:positionV>"#,
        r#"<wp:extent cx="1905000" cy="952500"/>"#,
        r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
        r#"<wp:docPr id="2" name="Logo 2"/>"#,
        r#"<wp:wrapNone/>"#,
        r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
        r#"<pic:pic>"#,
        r#"<pic:nvPicPr><pic:cNvPr id="2" name="logo.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
        r#"<pic:blipFill><a:blip r:embed="rIdMedia1"/>"#,
        r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
        r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
        r#"</pic:pic></a:graphicData></a:graphic>"#,
        r#"</wp:anchor></w:drawing></w:r></w:p>"#,
    )
    .to_string();
    let body = table_with_cell(&cell);
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    let reasons = match &composed.decision {
        FallbackDecision::Fallback(reasons) => reasons.clone(),
        FallbackDecision::Convert => Vec::new(),
    };
    // Errata (L-ANCHOR-CELL, emendamento I-08 differito): the wrapNone
    // anchor in a cell is no longer a blind reason - it composes as a
    // page-absolute floating image. The pin now asserts the discharge.
    assert!(
        !reasons.iter().any(|reason| matches!(
            &reason.feature,
            Feature::Other(text) if text == "image in table cell"
        )),
        "the cell anchor is discharged, got {reasons:?}"
    );
    assert_eq!(composed.document.pages[0].anchored_images.len(), 1);
    assert!(
        !reasons
            .iter()
            .any(|reason| matches!(reason.feature, Feature::Table)),
        "the table itself converts: only the anchored image is out of perimeter"
    );
}

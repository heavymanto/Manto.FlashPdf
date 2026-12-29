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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the cell-image law (T31o, paper-quality series; verbale
//! `TMP\t31\t31n\verbale-t31o.md`): the arXiv figure tables carry
//! their panels as INLINE images inside table cells — 06399 has 8 of
//! them in 4 full-width tables and the T19 walk dropped every one
//! with the blind `image in table cell` reason (our PDF: zero
//! images; LO: 8 panels on pages 36-37). The law is the body's own
//! T19 image line, verbatim, placed on the cell content box:
//!
//! - the image composes its own unbreakable line — bottom on the
//!   baseline, ascent = max(pilcrow, image height), the pilcrow's
//!   descent, single 0 (the `image_line` metrics law);
//! - the placement honors `w:jc` on the cell box (place_images);
//! - the interning dedups per part in the WALK's table (one
//!   XObject however many cells carry the same part);
//! - the blind T19 reason discharges when the table composes: the
//!   reasons that stay are the TYPED ones (the intern rejection
//!   names the PNG channel; a non-inline wrap keeps the cell
//!   reason — the anchored-shape laws are body-only);
//! - a rejected channel composes the pilcrow line (the body law).
//!
//! Errata T31c (discovered at the T31o passo 0): the cell-line
//! render in `assemble_document` dropped `images` AND `math` — the
//! T31c cell zones composed but never drew (30231: LO renders 46
//! U+2192 arrows, we rendered 33; the T31c tests stopped at the
//! composed level). The third test pins the render half.
//!
//! RED stage: runtime — today the cell image places no line, the
//! blind reason stands, and the cell math renders nothing.

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use pdf_out::{RenderImage, RenderImagePixels, RenderImageXObject};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, png_idat, ttf};

/// The images.rs corpus styles: docDefaults (Probe 11 pt, after=200,
/// line=276), the Grigliatabella chain with the cell pPr rhythm
/// (after=0, line=240).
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

/// One inline drawing referencing `embed` (the campaign figure:
/// 1905000 x 952500 EMU = 3000 x 1500 tw).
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

/// One in-vocabulary single-cell table (grid 4675) whose cell
/// carries the given content.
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

/// Composes a document whose body carries one paragraph ("Body
/// text", body[0]) and the raw `body` XML (body[1] on) against the
/// corpus styles, with `media` parts reachable via `rIdMedia<n>`.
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
fn a_cell_image_composes_and_renders_its_line() {
    // The 06399 FigureTable shape: a cell carrying a centered image
    // paragraph and a 9 pt caption. The image is the body's own T19
    // line on the cell box: the table opens at the body content
    // bottom 940 + after 200 + the departing paragraph's boundary
    // extra 33 (the R-04 §4.1 errata term - fixture correction: the
    // first draft omitted it) = 1173, the image line anchors at
    // 1173 + A 1500 = 2673, the caption at 2673 + A 144 = 2817.
    // Errata (L-CELLIMG, R-30): the draft added the L-IMGLINE excess
    // of the 276 docDefaults (2850), but the table style's line=240
    // wins in a cell - this very shape, measured with
    // `TMP\confronto\sonde\sonda82.py`. The centered 3000-tw image
    // starts at 720 + 730 = 1450 in the 4459-tw content box (the
    // border edge sits at 720 + tblInd 0 - cellMar 108 = 612, the
    // T28j law, so the content box starts at 612 + 108 = 720).
    let dir = TempDir::new("cell-image-line");
    let media = flat_png(6, 3, 2, 0x7B);
    let cell = image_paragraph("rIdMedia1") + &caption_paragraph();
    let body = table_with_cell(&cell);
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media.clone())],
        &body,
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a resolvable inline cell image is no fallback reason: {:?}",
        composed.decision
    );
    assert_eq!(composed.document.pages.len(), 1);
    assert_eq!(baselines(&composed, 0), vec![896, 2673, 2817]);

    let image_line = &composed.document.pages[0].lines[1];
    assert!(
        image_line.runs.is_empty(),
        "the image sits alone on its line"
    );
    assert_eq!(
        image_line.images,
        vec![RenderImage {
            image: 0,
            x_tw: Twips::new(1450),
            y_tw: Twips::new(0),
            width_tw: Twips::new(3000),
            height_tw: Twips::new(1500),
            floating: false,
            behind_doc: false,
            crop: None,
        }],
        "the centered figure on the cell content box"
    );
    assert_eq!(
        composed.document.images,
        vec![RenderImageXObject {
            width_px: 6,
            height_px: 3,
            pixels: RenderImagePixels::PassthroughIdat(png_idat(&media)),
        }],
        "the PNG bytes intern as one walk XObject"
    );
}

#[test]
fn a_rejected_cell_image_keeps_the_typed_reason() {
    // Color type 4 (grayscale + alpha): outside the PNG vocabulary,
    // so the cell image falls to its pilcrow line (the body law) and
    // the reason names the channel — the BLIND "image in table
    // cell" of T19 is gone (a table that composed reports what its
    // cells could not resolve). The pilcrow anchors at 1173 + 176 =
    // 1349 (the 1173 table top of the first test), the caption at
    // 1349 + 188 = 1537.
    let dir = TempDir::new("cell-image-alpha");
    let media = flat_png(4, 2, 4, 0x42);
    let cell = image_paragraph("rIdMedia1") + &caption_paragraph();
    let body = table_with_cell(&cell);
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    let reasons = match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list.clone(),
    };
    assert!(
        !reasons.is_empty(),
        "a rejected cell image must report a fallback reason"
    );
    assert!(
        reasons.iter().any(|reason| matches!(
            &reason.feature,
            Feature::Other(text) if text == "png: color type 4"
        )),
        "the reason names the PNG channel, got {reasons:?}"
    );
    assert!(
        !reasons.iter().any(|reason| matches!(
            &reason.feature,
            Feature::Other(text) if text == "image in table cell"
        )),
        "the blind cell reason discharged (the table composed): {reasons:?}"
    );
    assert!(
        composed.document.images.is_empty(),
        "no XObject for a rejected PNG"
    );
    assert_eq!(baselines(&composed, 0), vec![896, 1349, 1537]);
}

#[test]
fn an_absent_dist_image_pads_and_clamps_like_the_reference() {
    // T31q-A2 (the 06399 figure shape, synthetic probe with a
    // five-point fit on the LO golden master): a `wp:inline`
    // WITHOUT the dist attributes carries the reference's DEFAULT
    // wrap distance - 114300 EMU (9 pt = 180 tw) per side - and the
    // image composes as a PADDED OBJECT: extent + distL + distR,
    // centered by `w:jc` on that box with the image at +distL
    // inside; when the padded object does not fit the content box
    // the image CLAMPS at box_left + distL. Here: the real extent
    // 2667000 EMU = 4200 tw in the 4459-tw cell content box -
    // padded 4560 > 4459, so the centered image clamps at
    // 720 + 180 = 900 (the plain T19 law would center it at
    // 720 + round((4459 - 4200) / 2) = 850).
    let dir = TempDir::new("cell-image-nodist");
    let media = flat_png(6, 3, 2, 0x7B);
    let drawing = inline_drawing("rIdMedia1")
        .replace(
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            "<wp:inline>",
        )
        // the real 06399 figure extent: 2667000 EMU = 4200 tw
        .replace(r#"cx="1905000""#, r#"cx="2667000""#)
        .replace(r#"cy="952500""#, r#"cy="1823113""#);
    let cell = format!(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{drawing}</w:p>"#);
    let body = table_with_cell(&cell);
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a resolvable inline cell image is no fallback reason"
    );
    let image_line = composed.document.pages[0]
        .lines
        .iter()
        .find(|line| !line.images.is_empty())
        .expect("the image line renders");
    assert_eq!(
        image_line.images[0].x_tw,
        Twips::new(900),
        "the absent-dist image clamps at box_left + the 180tw default"
    );
}

#[test]
fn a_left_aligned_explicit_dist_image_sits_at_the_box_edge() {
    // L-IMGDISTLEFT (L2-037 chirurgia, 2026-12-17): on the golden
    // master an inline image with an EXPLICIT distL=114300 (9 pt)
    // in a paragraph with no w:jc (Left) sits at the margin edge
    // itself (90.00 pt = 1800 tw, the raster column 125 px). The
    // padded-object law T31q-A2 was measured only under w:jc=center;
    // the Left branch of place_images adds +distL and lands 9 pt
    // right of the margin (98.64 pt measured). Here: a cell with no
    // jc, explicit distL/distR 114300 - the image must sit at the
    // content box left (720), not at 720 + 180.
    let dir = TempDir::new("cell-image-left-dist");
    let media = flat_png(6, 3, 2, 0x7B);
    let drawing = inline_drawing("rIdMedia1")
        .replace(
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:inline distT="0" distB="0" distL="114300" distR="114300">"#,
        )
        .replace(r#"cx="1905000""#, r#"cx="2667000""#)
        .replace(r#"cy="952500""#, r#"cy="1823113""#);
    let cell = format!(r#"<w:p>{drawing}</w:p>"#);
    let body = table_with_cell(&cell);
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    let image_line = composed.document.pages[0]
        .lines
        .iter()
        .find(|line| !line.images.is_empty())
        .expect("the image line renders");
    assert_eq!(
        image_line.images[0].x_tw,
        Twips::new(720),
        "a Left-aligned image with explicit distL sits at the box edge, no +distL"
    );
}

#[test]
fn a_justified_explicit_dist_image_sits_at_the_box_edge() {
    // L-IMGDISTLEFT, the L2-037 caso reale: the image paragraph
    // inherits w:jc=both from the Normal style (Justify, the
    // parser default) - a single image line does not justify, so
    // it sits at the box edge like Left, not at +distL.
    let dir = TempDir::new("cell-image-justify-dist");
    let media = flat_png(6, 3, 2, 0x7B);
    let drawing = inline_drawing("rIdMedia1")
        .replace(
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:inline distT="0" distB="0" distL="114300" distR="114300">"#,
        )
        .replace(r#"cx="1905000""#, r#"cx="2667000""#)
        .replace(r#"cy="952500""#, r#"cy="1823113""#);
    let cell = format!(r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>{drawing}</w:p>"#);
    let body = table_with_cell(&cell);
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    let image_line = composed.document.pages[0]
        .lines
        .iter()
        .find(|line| !line.images.is_empty())
        .expect("the image line renders");
    assert_eq!(
        image_line.images[0].x_tw,
        Twips::new(720),
        "a justified single image line sits at the box edge, no +distL"
    );
}

#[test]
fn cell_math_renders_its_atoms() {
    // Errata T31c: the zones inside cells COMPOSED since T31c but
    // the cell-line render dropped them (math: Vec::new()) — the
    // atoms never drew (30231: LO 46 U+2192 arrows, we 33). The
    // rendered line now carries the placed zone, its atoms on the
    // cell box and their fonts remapped onto the MERGED table (the
    // atom's font must be the italic face, not the body probe).
    let dir = TempDir::new("cell-math-render");
    let italic = ttf(&FaceSpec::math_italic());
    let regular = ttf(&FaceSpec::math_regular());
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &italic);
    dir.write("LiberationSerif.ttf", &regular);
    let paragraph = r#"<w:p><m:oMath><m:r><m:t>x</m:t></m:r></m:oMath></w:p>"#;
    let table = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        paragraph
    );
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(&table)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the zone composes: {:?}",
        composed.decision
    );
    let math_lines: Vec<_> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.math.is_empty())
        .collect();
    assert_eq!(
        math_lines.len(),
        1,
        "the cell zone renders on its line (the T31c errata)"
    );
    let zone = &math_lines[0].math[0];
    assert!(!zone.atoms.is_empty(), "the zone carries its atoms");
    for atom in &zone.atoms {
        // The remap: the atom's font index must resolve to the
        // italic face of the merged table, byte for byte.
        assert_eq!(
            composed.document.fonts[atom.font].bytes.as_ref(),
            italic.as_slice(),
            "the atom font is the remapped math-italic face"
        );
        assert!(
            atom.x_tw.get() >= 700 && atom.x_tw.get() < 720 + 4000,
            "the atom places in the cell box (the 720 content left \
             carries the italic glyph's ink-origin bias), got {}",
            atom.x_tw.get()
        );
    }
}

/// One `wp:anchor` (wrapSquare) image in the cell, positioned relative
/// to the host paragraph's first line (vertical) and the column
/// (horizontal) with fixed offsets. Law L-ANCHOR-CELL (verbale
/// `WT\slot8\verbale.md`): X = cell content-box left + posOffset,
/// Y = host paragraph top + posOffset.
fn anchored_square_drawing(embed: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0" "#,
            r#"relativeHeight="0" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>600000</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>300000</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:wrapSquare wrapText="bothSides"/>"#,
            r#"<wp:docPr id="2" name="Immagine 2"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic><pic:nvPicPr><pic:cNvPr id="2" name="immagine.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:anchor></w:drawing></w:r>"#,
        ),
        embed
    )
}

#[test]
fn an_anchored_square_image_in_a_cell_places_page_absolute() {
    // L-ANCHOR-CELL (emendamento I-08 differito): an anchored image in a
    // cell is no blind reason. It composes as a page-absolute floating
    // image - X = the cell content-box left (720 tw, the T28j law) +
    // posOffset 600000 EMU (945 tw), Y = the host paragraph's first
    // line box top + posOffset 300000 EMU (472 tw) - and the blind
    // `image in table cell` reason is discharged.
    let dir = TempDir::new("cell-anchored-image");
    let media = flat_png(6, 3, 2, 0x7B);
    let anchored = format!(r#"<w:p>{}</w:p>"#, anchored_square_drawing("rIdMedia1"));
    let body = table_with_cell(&(anchored + &caption_paragraph()));
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media.clone())],
        &body,
    );
    let reasons = match &composed.decision {
        FallbackDecision::Fallback(reasons) => reasons.clone(),
        FallbackDecision::Convert => Vec::new(),
    };
    assert!(
        !reasons.iter().any(|reason| matches!(
            &reason.feature,
            Feature::Other(text) if text == "image in table cell"
        )),
        "the blind cell reason is discharged: {reasons:?}"
    );
    let page = &composed.document.pages[0];
    let floating: Vec<&RenderImage> = page.anchored_images.iter().collect();
    assert_eq!(
        floating.len(),
        1,
        "one page-absolute cell image: {floating:?}"
    );
    // Errata (L-ANCHOR-CELL): posOffset 600000 EMU = 944.88 tw, which
    // the parser truncates (`/ 635`, the codebase convention), so the
    // page-absolute X is 720 + 944, not the rounded 945.
    assert_eq!(floating[0].x_tw, Twips::new(720 + 944));
    // The host top is the documented derivation of the cell-image test
    // above: body bottom 940 + after 200 + boundary extra 33 = 1173.
    // Y = 1173 + posOffset 472 = 1645.
    assert_eq!(floating[0].y_tw, Twips::new(1173 + 472));
}

fn margin_anchored_square_drawing(embed: &str, posoffset_emu: i64) -> String {
    anchored_square_drawing(embed).replace(
        r#"<wp:positionH relativeFrom="column"><wp:posOffset>600000</wp:posOffset></wp:positionH>"#,
        &format!(
            r#"<wp:positionH relativeFrom="margin"><wp:posOffset>{}</wp:posOffset></wp:positionH>"#,
            posoffset_emu
        ),
    )
}

#[test]
fn a_margin_anchored_cell_image_is_placed_from_the_cell_left() {
    // L-CELLIMG-MARGIN (L-WRAPBAND, verbale `TMP\wrapband\verbale-finale.md`):
    // with layoutInCell="1" the golden places a margin-relative picture
    // at the CELL content left plus posOffset, clamped to the cell's right
    // edge. Measured black-box on L4-112: offset 0 -> x 391.8 pt = cell 1
    // left edge; offset 1191260 EMU -> 484.4 pt (clamped to the cell).
    let dir = TempDir::new("cell-image-margin-left");
    let media = flat_png(6, 3, 2, 0x7B);
    let anchored = format!(
        r#"<w:p>{}</w:p>"#,
        margin_anchored_square_drawing("rIdMedia1", 600000)
    );
    let body = table_with_cell(&(anchored + &caption_paragraph()));
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    let floating: Vec<&RenderImage> = composed.document.pages[0].anchored_images.iter().collect();
    assert_eq!(floating.len(), 1, "one floating picture: {floating:?}");
    // Derived: content left 720 (border 612 + cellMar 108), posOffset
    // 600000 EMU = 944 tw (truncation `/635`) -> 720 + 944 = 1664.
    assert_eq!(floating[0].x_tw, Twips::new(720 + 944));
}

#[test]
fn a_margin_anchored_cell_image_clamps_to_the_cell_right_edge() {
    // The same law past the cell's right edge. Derived: content left
    // 720, content width 4675 - 108 - 108 = 4459, image width 1905000
    // EMU = 3000 tw; the clamp is 720 + 4459 - 3000 = 2179.
    let dir = TempDir::new("cell-image-margin-clamp");
    let media = flat_png(6, 3, 2, 0x7B);
    let anchored = format!(
        r#"<w:p>{}</w:p>"#,
        margin_anchored_square_drawing("rIdMedia1", 5000000)
    );
    let body = table_with_cell(&(anchored + &caption_paragraph()));
    let composed = fixture(
        &dir,
        vec![("word/media/image1.png".to_string(), media)],
        &body,
    );
    let floating: Vec<&RenderImage> = composed.document.pages[0].anchored_images.iter().collect();
    assert_eq!(floating.len(), 1, "one floating picture: {floating:?}");
    // Derived: content left 720, content width 4675 - 108 - 108 = 4459, image width 1905000
    // EMU = 3000 tw. The clamp runs to the cell's outer right edge (content + right cell
    // margin 108 = 4567): 720 + 4567 - 3000 = 2287.
    assert_eq!(floating[0].x_tw, Twips::new(720 + 4567 - 3000));
}

/// An image paragraph of a cell: `i` a 1000 x 500 image, `s` a space, any
/// other sign a word. Images as (x, baseline), words as (x, baseline).
fn cell_row(ppr: &str, sequence: &str) -> [Vec<(i32, i32)>; 2] {
    let dir = TempDir::new("cell-row");
    let image = inline_drawing("rIdMedia1")
        .replace("1905000", "635000")
        .replace("952500", "317500");
    let text = |text: &str| {
        format!(
            concat!(
                r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/></w:rPr>"#,
                r#"<w:t xml:space="preserve">{}</w:t></w:r>"#
            ),
            text
        )
    };
    let runs: String = sequence
        .chars()
        .map(|sign| match sign {
            'i' => image.clone(),
            's' => text(" "),
            _ => text("AB"),
        })
        .collect();
    let body = table_with_cell(&format!("<w:p><w:pPr>{ppr}</w:pPr>{runs}</w:p>"));
    let media = vec![("word/media/image1.png".to_string(), flat_png(6, 3, 2, 0x7B))];
    let composed = fixture(&dir, media, &body);
    let lines = composed.document.pages.iter().flat_map(|page| &page.lines);
    let (mut images, mut words) = (Vec::new(), Vec::new());
    for line in lines.skip(1) {
        let baseline = line.baseline_tw.get();
        images.extend(line.images.iter().map(|i| (i.x_tw.get(), baseline)));
        words.extend(line.runs.iter().map(|run| (run.x_tw.get(), baseline)));
    }
    [images, words]
}

#[test]
fn the_text_after_a_cell_image_stays_on_its_line() {
    // `sonda498.py`, L-IMGLINE and L-IMGROW (R-30) in a cell.
    let [images, words] = cell_row("", "it");
    let (left, baseline) = images[0];
    assert_eq!(words, [(left + 1000, baseline)]);

    let [images, words] = cell_row("", "tit");
    assert_eq!(images[0].1, words[0].1);
    assert_eq!(words[1], (images[0].0 + 1000, words[0].1));

    let [images, words] = cell_row("", "iit");
    assert_eq!(images, [(left, baseline), (left + 1000, baseline)]);
    assert_eq!(words, [(left + 2000, baseline)]);

    let [images, words] = cell_row("", "itit");
    assert_eq!(images[0], (left, baseline));
    assert_eq!(images[1].1, baseline);
    assert_eq!(words[1], (images[1].0 + 1000, baseline));

    // Five images fill two rows of the 4459 wide box.
    let [images, _] = cell_row("", "iiiii");
    assert_eq!(images[3], (left + 3000, baseline));
    assert_eq!(images[4].0, left);
    assert!(images[4].1 > baseline);
}

#[test]
fn a_row_of_a_cell_is_aligned_as_a_whole() {
    let [images, words] = cell_row("", "it");
    let (left, text_left) = (images[0].0, words[0].0);
    let [images, words] = cell_row(r#"<w:jc w:val="center"/>"#, "it");
    let shift = images[0].0 - left;
    assert!(shift > 1000, "{shift}");
    assert_eq!(words[0].0 - text_left, shift);
}

#[test]
fn an_image_follows_the_stretch_of_a_justified_row() {
    // Law L-IMGJUST (`sonda501.py`): the spaces share what the texts and
    // the images leave, and the image moves with the text before it.
    let words = "tstststst";
    let sequence = format!("tsti{}", format!("s{words}").repeat(3));
    let [images, natural] = cell_row("", &sequence);
    let [moved, justified] = cell_row(r#"<w:jc w:val="both"/>"#, &sequence);
    let baseline = images[0].1;
    let row = |words: &[(i32, i32)]| -> Vec<i32> {
        let line = words.iter().filter(|word| word.1 == baseline);
        line.map(|word| word.0).collect()
    };
    let (natural, justified) = (row(&natural), row(&justified));
    assert_eq!(natural.len(), justified.len());
    let shift = moved[0].0 - images[0].0;
    assert!(shift > 0, "{shift}");
    let shifts: Vec<i32> = natural.iter().zip(&justified).map(|(a, b)| b - a).collect();
    assert_eq!(shifts, [0, shift]);
}

#[test]
fn an_image_larger_than_its_cell_is_cut_at_the_box_of_the_cell() {
    // L-CELLCLIP (R-30, `sonda531.py`, L4-114): the image, 6000 by 1500,
    // keeps its place and its size; the cell, 4675 wide with a margin of
    // 108, shows 4567 of them. An exact height cuts the bottom too.
    let wide = image_paragraph("rIdMedia1")
        .replace(r#"cx="1905000""#, r#"cx="3810000""#)
        .replace("center", "left");
    let table = table_with_cell(&wide);
    let exact = table.replace(
        "<w:tr>",
        r#"<w:tr><w:trPr><w:trHeight w:val="800" w:hRule="exact"/></w:trPr>"#,
    );
    for (table, height) in [(table, 1500), (exact, 800)] {
        let dir = TempDir::new("cell-image-clip");
        let media = flat_png(6, 3, 2, 0x7B);
        let composed = fixture(
            &dir,
            vec![("word/media/image1.png".to_string(), media)],
            &table,
        );
        let images: Vec<&RenderImage> = composed.document.pages[0]
            .lines
            .iter()
            .flat_map(|line| &line.images)
            .collect();
        assert_eq!(images.len(), 1);
        let crop = images[0].crop.expect("the image is cut");
        assert_eq!(images[0].width_tw.get(), 4567);
        assert_eq!((crop.left_tw.get(), crop.right_tw.get()), (0, 1433));
        assert!((images[0].height_tw.get() - height).abs() <= 10);
        assert_eq!(images[0].height_tw.get() + crop.bottom_tw.get(), 1500);
    }
}

// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at http://mozilla.org/MPL/2.0/.

//! L1 tests of the `w:drawing` parse law (task T19, campaign «50
//! uguali», cause C4; law in `TMP\t19\passo0\verbale-passo0.md`
//! section 5.1, black-box evidence, no LibreOffice source read):
//!
//! - an inline drawing (`wp:inline`) becomes
//!   `RunContent::Image(ImageRef)` - the part name resolved through
//!   the document relationships (`a:blip r:embed`, the hyperlink
//!   mechanics), the dimensions from `wp:extent` (cx/cy EMU
//!   verbatim), `wrap: Inline`;
//! - an anchored drawing (`wp:anchor`) reports
//!   `Feature::AnchoredImage` (already in the vocabulary since T07,
//!   never produced) and contributes no run content;
//! - a drawing that produces nothing (a dangling `r:embed`, a
//!   missing extent, neither inline nor anchor) keeps the honest
//!   `Feature::Other("w:drawing")` reason;
//! - the subtree elements the law does not consume (effectExtent,
//!   docPr, graphic...) are counted, never silent.
//!
//! RED stage: runtime - the run parser currently drops `w:drawing`
//! into the `_` arm (`Feature::Other("w:drawing")`, content
//! discarded), so the image assertions fail for the intended reason.

mod common;

use common::{PACKAGE_RELS, zip_bytes};
use docx_model::parse;
use docx_model::{Block, Dimensions, Document, Feature, ImageRef, RunContent, WrapKind};
use mantoconvert_units::Emu;
use ooxml_pkg::Package;

/// One image relationship of the document part: `rId8` ->
/// `word/media/image1.png` (the target is relative to `word/`, like
/// Word writes it).
const IMAGE_RELS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId8" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/></Relationships>"#;

/// The media part bytes: opaque to the parser (the model carries the
/// reference only, I-02 decision 4) - a PNG signature is enough.
const MEDIA: &[u8] = b"\x89PNG\r\n\x1a\n-fixture-media-";

/// The drawing namespaces, declared on the fragments (the document
/// root of `wrap_body` already carries `w` and `r`).
const WP_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const A_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const PIC_NS: &str = "http://schemas.openxmlformats.org/drawingml/2006/picture";

/// One inline drawing, the campaign shape: `wp:extent` in EMU, a
/// blip carrying `r:embed`, and the wrapper elements Word writes
/// (effectExtent, docPr, graphic, pic).
fn inline_drawing(embed: &str, cx: i64, cy: i64) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:inline xmlns:wp="{WP_NS}" distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="{cx}" cy="{cy}"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="1" name="Immagine 1"/>"#,
            r#"<a:graphic xmlns:a="{A_NS}"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic xmlns:pic="{PIC_NS}">"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="immagine.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{embed}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r>"#,
        ),
        WP_NS = WP_NS,
        cx = cx,
        cy = cy,
        A_NS = A_NS,
        PIC_NS = PIC_NS,
        embed = embed,
    )
}

/// One anchored drawing (the campaign out-of-scope shape: com-10,
/// mkt-10): position offsets relative to column and paragraph.
fn anchor_drawing(embed: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor xmlns:wp="{WP_NS}" behindDoc="0" distT="0" distB="0" distL="0" distR="0" simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>2011680</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>822960</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="2" name="Logo 2"/>"#,
            r#"<a:graphic xmlns:a="{A_NS}"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic xmlns:pic="{PIC_NS}">"#,
            r#"<pic:nvPicPr><pic:cNvPr id="2" name="logo.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{embed}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:anchor></w:drawing></w:r>"#,
        ),
        WP_NS = WP_NS,
        A_NS = A_NS,
        PIC_NS = PIC_NS,
        embed = embed,
    )
}

/// A package whose document part carries the image relationship and
/// the media part (the content types gain the png default).
fn parse_with_image(inner: &str, rels: &str) -> Document {
    let document = common::wrap_body(inner);
    let types = common::CONTENT_TYPES.replace(
        "</Types>",
        r#"<Default Extension="png" ContentType="image/png"/></Types>"#,
    );
    let entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/_rels/document.xml.rels", rels.as_bytes()),
        ("word/media/image1.png", MEDIA),
        ("word/document.xml", document.as_bytes()),
    ];
    let package = Package::from_bytes(&zip_bytes(&entries)).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The first paragraph of the first section.
fn first_paragraph(document: &Document) -> &docx_model::Paragraph {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the first block is not a paragraph");
    };
    paragraph
}

/// The campaign shape: the drawing run inside a centered paragraph
/// (a bare `w:r` is not body-level WordprocessingML - fixture
/// correction at RED, the first run panicked with an empty body).
fn figure_paragraph(run: &str) -> String {
    format!(r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>{run}</w:p>"#)
}

/// The unsupported features, for assertions.
fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

/// The count of one skipped element, for assertions.
fn skipped_count(document: &Document, element: &str) -> usize {
    document
        .skipped_elements()
        .iter()
        .find(|skipped| skipped.element == element)
        .map(|skipped| skipped.count)
        .unwrap_or(0)
}

#[test]
fn an_inline_drawing_becomes_an_image_reference() {
    // 1905000 x 952500 EMU = 150 x 75 pt (3000 x 1500 twips), the
    // campaign shape of a centered figure.
    let document = parse_with_image(
        &figure_paragraph(&inline_drawing("rId8", 1905000, 952500)),
        IMAGE_RELS,
    );
    let paragraph = first_paragraph(&document);
    assert_eq!(paragraph.runs.len(), 1, "one run carries the drawing");
    assert_eq!(
        paragraph.runs[0].content,
        vec![RunContent::Image(ImageRef {
            part: "word/media/image1.png".to_string(),
            dimensions: Dimensions {
                width: Emu::new(1905000),
                height: Emu::new(952500),
            },
            wrap: WrapKind::Inline,
        })],
        "the inline drawing parses to the image reference"
    );
    assert!(
        features(&document).is_empty(),
        "a resolvable inline drawing is no fallback reason: {:?}",
        features(&document)
    );
}

#[test]
fn an_anchored_drawing_reports_the_anchored_image_feature() {
    let document = parse_with_image(&figure_paragraph(&anchor_drawing("rId8")), IMAGE_RELS);
    let paragraph = first_paragraph(&document);
    assert!(
        paragraph.runs.iter().all(|run| run.content.is_empty()),
        "the anchored drawing contributes no run content"
    );
    assert!(
        features(&document).contains(&&Feature::AnchoredImage),
        "the anchored drawing reports Feature::AnchoredImage, got {:?}",
        features(&document)
    );
    assert!(
        !features(&document)
            .iter()
            .any(|feature| matches!(feature, Feature::Other(_))),
        "no generic drawing reason once the anchor kind is known"
    );
}

#[test]
fn a_dangling_embed_keeps_the_drawing_reason() {
    // rId99 has no relationship: the drawing produces nothing and
    // the honest generic reason stays.
    let document = parse_with_image(
        &figure_paragraph(&inline_drawing("rId99", 1905000, 952500)),
        IMAGE_RELS,
    );
    let paragraph = first_paragraph(&document);
    assert!(
        paragraph.runs.iter().all(|run| run.content.is_empty()),
        "a dangling embed produces no image"
    );
    assert!(
        features(&document).contains(&&Feature::Other("w:drawing".to_string())),
        "the dangling embed keeps Feature::Other(\"w:drawing\"), got {:?}",
        features(&document)
    );
}

/// The corpus shape (python-docx generator, census evidence
/// `TMP\t19\fallback-census.txt`): `wp:cNvGraphicFramePr` - a
/// Start/End pair carrying a nested `a:graphicFrameLocks` - sits
/// between `wp:extent` and `a:graphic`, with no `wp:effectExtent`.
/// Regression pin of the depth bug found on the corpus during
/// GREEN: a child pair that opens and closes returns to the entry
/// depth, so the walk termination must stay strict (`<`) - a `<=`
/// test stopped `collect_inline` at that closing tag, before the
/// blip, leaving the whole corpus with `Other("w:drawing")`.
fn corpus_drawing(embed: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:inline xmlns:wp="{WP_NS}" distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="1905000" cy="952500"/>"#,
            r#"<wp:cNvGraphicFramePr><a:graphicFrameLocks xmlns:a="{A_NS}" noChangeAspect="1"/></wp:cNvGraphicFramePr>"#,
            r#"<wp:docPr id="1" name="Immagine 1"/>"#,
            r#"<a:graphic xmlns:a="{A_NS}"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic xmlns:pic="{PIC_NS}">"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="immagine.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="{embed}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic>"#,
            r#"</wp:inline></w:drawing></w:r>"#,
        ),
        WP_NS = WP_NS,
        A_NS = A_NS,
        PIC_NS = PIC_NS,
        embed = embed,
    )
}

#[test]
fn a_nested_child_pair_before_the_blip_does_not_stop_the_walk() {
    let document = parse_with_image(&figure_paragraph(&corpus_drawing("rId8")), IMAGE_RELS);
    let paragraph = first_paragraph(&document);
    assert_eq!(
        paragraph.runs[0].content,
        vec![RunContent::Image(ImageRef {
            part: "word/media/image1.png".to_string(),
            dimensions: Dimensions {
                width: Emu::new(1905000),
                height: Emu::new(952500),
            },
            wrap: WrapKind::Inline,
        })],
        "the corpus shape parses to the image reference"
    );
    assert!(
        features(&document).is_empty(),
        "no fallback reason for the corpus shape: {:?}",
        features(&document)
    );
}

#[test]
fn unmodeled_drawing_subtree_elements_are_counted() {
    let document = parse_with_image(
        &figure_paragraph(&inline_drawing("rId8", 1905000, 952500)),
        IMAGE_RELS,
    );
    // The wrapper elements the law walks past on its way to the
    // extent and the blip: counted, never silent.
    assert!(
        skipped_count(&document, "wp:effectExtent") >= 1,
        "wp:effectExtent is counted, got {:?}",
        document.skipped_elements()
    );
    assert!(
        skipped_count(&document, "wp:docPr") >= 1,
        "wp:docPr is counted"
    );
    assert!(
        skipped_count(&document, "a:graphic") >= 1,
        "a:graphic is counted"
    );
    // The consumed elements are not in the report.
    assert_eq!(skipped_count(&document, "wp:extent"), 0);
    assert_eq!(skipped_count(&document, "a:blip"), 0);
}

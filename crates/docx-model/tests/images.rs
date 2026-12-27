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
use docx_model::{
    Block, Dimensions, Document, Feature, ImageRef, PosOrAlign, RelativeFrom, RunContent, WrapKind,
};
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

/// One anchored drawing with wrapNone (com-10 shape): position
/// offsets relative to column and paragraph.
fn anchor_drawing_wrap_none(embed: &str) -> String {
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
            r#"<wp:wrapNone/>"#,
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

/// One anchored drawing with wrapSquare (out of MVP): should still
/// report Feature::AnchoredImage and contribute no content.
fn anchor_drawing_wrap_square(embed: &str) -> String {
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
            r#"<wp:wrapSquare wrapText="bothSides"/>"#,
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
            dist_left: Emu::new(0),
            dist_right: Emu::new(0),
            src_rect: None,
            group_member: false,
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
fn wrap_square_anchor_parses_as_floating_with_the_wrap_kind() {
    // DOCX-NEW causa 5 (law L-HFANCHOR extension): the wrap type is
    // DATA, not a rejection - the anchor parses as a Floating image
    // carrying `AnchorWrap::Square`, and the CONSUMERS decide (the
    // body keeps the T22d wrapNone-only law with its honest
    // AnchoredImage reason, the parts render any wrap as floating).
    // Re-pin of the T22d fixture: the wrapSquare anchor used to
    // contribute no content and report Feature::AnchoredImage at
    // parse time.
    let document = parse_with_image(
        &figure_paragraph(&anchor_drawing_wrap_square("rId8")),
        IMAGE_RELS,
    );
    let paragraph = first_paragraph(&document);
    let mut floats = 0;
    for run in &paragraph.runs {
        for content in &run.content {
            if let docx_model::RunContent::Image(image) = content
                && let docx_model::WrapKind::Floating(position) = &image.wrap
            {
                floats += 1;
                assert_eq!(position.wrap, docx_model::AnchorWrap::Square);
                assert_eq!(position.extent_cx, 1_905_000);
                assert_eq!(position.extent_cy, 952_500);
            }
        }
    }
    assert_eq!(
        floats, 1,
        "the wrapSquare anchor parses as one Floating image"
    );
    assert!(
        features(&document).is_empty(),
        "the wrap kind is data now, no parse-time reason: {:?}",
        features(&document)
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
            dist_left: Emu::new(0),
            dist_right: Emu::new(0),
            src_rect: None,
            group_member: false,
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

#[test]
fn an_anchored_drawing_with_wrap_none_becomes_a_floating_image_reference() {
    // The com-10 / mkt-10 shape: wp:anchor + wp:wrapNone with
    // positionH relativeFrom=column posOffset, positionV
    // relativeFrom=paragraph posOffset. The parser must produce
    // RunContent::Image with WrapKind::Floating carrying the
    // AnchorPosition.
    let document = parse_with_image(
        &figure_paragraph(&anchor_drawing_wrap_none("rId8")),
        IMAGE_RELS,
    );
    let paragraph = first_paragraph(&document);
    assert_eq!(paragraph.runs.len(), 1, "one run carries the drawing");
    let content = &paragraph.runs[0].content;
    assert_eq!(content.len(), 1, "one image content");
    let RunContent::Image(img) = &content[0] else {
        panic!("expected RunContent::Image, got {:?}", content);
    };
    assert_eq!(img.part, "word/media/image1.png");
    assert_eq!(img.dimensions.width.get(), 1905000);
    assert_eq!(img.dimensions.height.get(), 952500);
    let WrapKind::Floating(pos) = &img.wrap else {
        panic!("expected WrapKind::Floating, got {:?}", img.wrap);
    };
    // Horizontal: column + 2011680 EMU = 3168 twips
    assert_eq!(pos.horizontal.relative_from, RelativeFrom::Column);
    let PosOrAlign::Offset(h_off) = pos.horizontal.pos_or_align else {
        panic!("expected Offset for horizontal");
    };
    assert_eq!(h_off, 2011680 / 635); // EMU -> twips
    // Vertical: paragraph + 822960 EMU = 1296 twips
    assert_eq!(pos.vertical.relative_from, RelativeFrom::Paragraph);
    let PosOrAlign::Offset(v_off) = pos.vertical.pos_or_align else {
        panic!("expected Offset for vertical");
    };
    assert_eq!(v_off, 822960 / 635);
    // Extent in EMU carried through
    assert_eq!(pos.extent_cx, 1905000);
    assert_eq!(pos.extent_cy, 952500);
    // behindDoc and allowOverlap
    assert!(!pos.behind_doc);
    assert!(pos.allow_overlap);
    // No fallback reason for a resolvable floating image
    assert!(
        features(&document).is_empty(),
        "a resolvable floating image is no fallback reason: {:?}",
        features(&document)
    );
    // The subtree elements are counted
    assert!(skipped_count(&document, "wp:effectExtent") >= 1);
    assert!(skipped_count(&document, "wp:docPr") >= 1);
    assert!(skipped_count(&document, "a:graphic") >= 1);
    assert_eq!(skipped_count(&document, "wp:extent"), 0);
    assert_eq!(skipped_count(&document, "a:blip"), 0);
    assert_eq!(skipped_count(&document, "wp:wrapNone"), 0);
}

#[test]
fn an_anchor_with_align_values_parses_correctly() {
    // positionH relativeFrom=page align=center, positionV
    // relativeFrom=page align=bottom - the probe q7 and q6 shapes.
    const ALIGN_DRAWING: &str = r#"
        <w:r><w:drawing>
        <wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
                  behindDoc="0" distT="0" distB="0" distL="0" distR="0"
                  simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">
        <wp:simplePos x="0" y="0"/>
        <wp:positionH relativeFrom="page"><wp:align>center</wp:align></wp:positionH>
        <wp:positionV relativeFrom="page"><wp:align>bottom</wp:align></wp:positionV>
        <wp:extent cx="1905000" cy="952500"/>
        <wp:effectExtent l="0" t="0" r="0" b="0"/>
        <wp:docPr id="2" name="Logo"/>
        <wp:wrapNone/>
        <a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:nvPicPr><pic:cNvPr id="2" name="logo.png"/><pic:cNvPicPr/></pic:nvPicPr>
        <pic:blipFill><a:blip r:embed="rId8"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
        <pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>
        <a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>
        </pic:pic></a:graphicData></a:graphic>
        </wp:anchor></w:drawing></w:r>"#;
    let document = parse_with_image(&figure_paragraph(ALIGN_DRAWING), IMAGE_RELS);
    let paragraph = first_paragraph(&document);
    let RunContent::Image(img) = &paragraph.runs[0].content[0] else {
        panic!("expected image");
    };
    let WrapKind::Floating(pos) = &img.wrap else {
        panic!("expected Floating");
    };
    let PosOrAlign::Align(h_align) = &pos.horizontal.pos_or_align else {
        panic!("expected Align for horizontal");
    };
    assert_eq!(h_align, "center");
    let PosOrAlign::Align(v_align) = &pos.vertical.pos_or_align else {
        panic!("expected Align for vertical");
    };
    assert_eq!(v_align, "bottom");
    assert_eq!(pos.horizontal.relative_from, RelativeFrom::Page);
    assert_eq!(pos.vertical.relative_from, RelativeFrom::Page);
}

#[test]
fn an_anchor_with_missing_extent_or_dangling_blip_keeps_drawing_reason() {
    // Missing extent: the anchor produces nothing, honest reason.
    const NO_EXTENT: &str = r#"
        <w:r><w:drawing>
        <wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
                  behindDoc="0" simplePos="0" allowOverlap="1">
        <wp:simplePos x="0" y="0"/>
        <wp:positionH relativeFrom="column"><wp:posOffset>0</wp:posOffset></wp:positionH>
        <wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>
        <wp:effectExtent l="0" t="0" r="0" b="0"/>
        <wp:docPr id="2" name="Logo"/>
        <wp:wrapNone/>
        <a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:blipFill><a:blip r:embed="rId8"/></pic:blipFill>
        </pic:pic></a:graphicData></a:graphic>
        </wp:anchor></w:drawing></w:r>"#;
    let document = parse_with_image(&figure_paragraph(NO_EXTENT), IMAGE_RELS);
    let paragraph = first_paragraph(&document);
    assert!(paragraph.runs.iter().all(|run| run.content.is_empty()));
    assert!(
        features(&document).contains(&&Feature::Other("w:drawing".to_string())),
        "missing extent keeps Feature::Other(\"w:drawing\"): {:?}",
        features(&document)
    );

    // Dangling blip: rId99 has no relationship.
    const DANGLING: &str = r#"
        <w:r><w:drawing>
        <wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
                  behindDoc="0" simplePos="0" allowOverlap="1">
        <wp:simplePos x="0" y="0"/>
        <wp:positionH relativeFrom="column"><wp:posOffset>0</wp:posOffset></wp:positionH>
        <wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>
        <wp:extent cx="1905000" cy="952500"/>
        <wp:effectExtent l="0" t="0" r="0" b="0"/>
        <wp:docPr id="2" name="Logo"/>
        <wp:wrapNone/>
        <a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:nvPicPr><pic:cNvPr id="2" name="logo.png"/><pic:cNvPicPr/></pic:nvPicPr>
        <pic:blipFill><a:blip r:embed="rId99"/></pic:blipFill>
        <pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>
        <a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>
        </pic:pic></a:graphicData></a:graphic>
        </wp:anchor></w:drawing></w:r>"#;
    let document = parse_with_image(&figure_paragraph(DANGLING), IMAGE_RELS);
    let paragraph = first_paragraph(&document);
    assert!(paragraph.runs.iter().all(|run| run.content.is_empty()));
    assert!(
        features(&document).contains(&&Feature::Other("w:drawing".to_string())),
        "dangling blip keeps Feature::Other(\"w:drawing\"): {:?}",
        features(&document)
    );
}

#[test]
fn an_anchor_with_behind_doc_true_carries_the_flag() {
    const BEHIND: &str = r#"
        <w:r><w:drawing>
        <wp:anchor xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"
                  behindDoc="1" distT="0" distB="0" distL="0" distR="0"
                  simplePos="0" locked="0" layoutInCell="1" allowOverlap="1">
        <wp:simplePos x="0" y="0"/>
        <wp:positionH relativeFrom="column"><wp:posOffset>0</wp:posOffset></wp:positionH>
        <wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>
        <wp:extent cx="1905000" cy="952500"/>
        <wp:effectExtent l="0" t="0" r="0" b="0"/>
        <wp:docPr id="2" name="Logo"/>
        <wp:wrapNone/>
        <a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:nvPicPr><pic:cNvPr id="2" name="logo.png"/><pic:cNvPicPr/></pic:nvPicPr>
        <pic:blipFill><a:blip r:embed="rId8"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
        <pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="1905000" cy="952500"/></a:xfrm>
        <a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>
        </pic:pic></a:graphicData></a:graphic>
        </wp:anchor></w:drawing></w:r>"#;
    let document = parse_with_image(&figure_paragraph(BEHIND), IMAGE_RELS);
    let paragraph = first_paragraph(&document);
    let RunContent::Image(img) = &paragraph.runs[0].content[0] else {
        panic!("expected image");
    };
    let WrapKind::Floating(pos) = &img.wrap else {
        panic!("expected Floating");
    };
    assert!(pos.behind_doc);
}

/// T31q-A2 (the arXiv figure tables, synthetic probe on the LO
/// golden master with a five-point fit): a `wp:inline` WITHOUT the
/// `dist` attributes carries LibreOffice's DEFAULT wrap distance -
/// 114300 EMU (9 pt) per side - while explicit values parse
/// verbatim (an explicit 0 keeps the plain T19 law). The horizontal
/// composition reads the padding (the image object is extent +
/// distL + distR); the vertical placement is unaffected (measured).
#[test]
fn inline_without_dist_reads_the_default_wrap_distance() {
    let nodist = r#"<w:p><w:r><w:drawing>
        <wp:inline xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing">
        <wp:extent cx="2667000" cy="1823113"/>
        <wp:effectExtent l="0" t="0" r="0" b="0"/>
        <wp:docPr id="54" name="Picture"/>
        <a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">
        <a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">
        <pic:nvPicPr><pic:cNvPr id="1" name="fig"/><pic:cNvPicPr/></pic:nvPicPr>
        <pic:blipFill><a:blip r:embed="rId8"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>
        <pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="2667000" cy="1823113"/></a:xfrm>
        <a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>
        </pic:pic></a:graphicData></a:graphic>
        </wp:inline></w:drawing></w:r></w:p>"#;
    let document = parse_with_image(nodist, IMAGE_RELS);
    let paragraph = first_paragraph(&document);
    let RunContent::Image(img) = &paragraph.runs[0].content[0] else {
        panic!("expected image");
    };
    assert_eq!(
        img.dist_left.get(),
        114300,
        "absent distL = the 9pt default"
    );
    assert_eq!(
        img.dist_right.get(),
        114300,
        "absent distR = the 9pt default"
    );

    let explicit = inline_drawing("rId8", 2667000, 1823113).replace(
        r#"distT="0" distB="0" distL="0" distR="0">"#,
        r#"distT="0" distB="0" distL="12700" distR="25400">"#,
    );
    let document = parse_with_image(&figure_paragraph(&explicit), IMAGE_RELS);
    let paragraph = first_paragraph(&document);
    let RunContent::Image(img) = &paragraph.runs[0].content[0] else {
        panic!("expected image");
    };
    assert_eq!(img.dist_left.get(), 12700, "explicit distL parses verbatim");
    assert_eq!(
        img.dist_right.get(),
        25400,
        "explicit distR parses verbatim"
    );
}

/// Law L-CHART: a chart (`c:chart r:id`) references its part the way
/// a picture references its blip, inline and anchored alike.
#[test]
fn a_chart_reference_resolves_like_a_blip() {
    let as_chart = |drawing: String| {
        let blip = r#"<a:blip r:embed="rId8"/>"#;
        assert!(drawing.contains(blip));
        drawing.replace(
            blip,
            r#"<c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="rId8"/>"#,
        )
    };
    for drawing in [
        as_chart(inline_drawing("rId8", 1_905_000, 952_500)),
        as_chart(anchor_drawing_wrap_none("rId8")),
    ] {
        let document = parse_with_image(&figure_paragraph(&drawing), IMAGE_RELS);
        let RunContent::Image(image) = &first_paragraph(&document).runs[0].content[0] else {
            panic!("the chart reads as an image reference");
        };
        assert_eq!(image.part, "word/media/image1.png");
        assert_eq!(image.dimensions.width, Emu::new(1_905_000));
    }
}

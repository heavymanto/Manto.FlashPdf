// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3.
//
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the Word ink annotation wrapper (G3 campaign, lotto
//! 26, law L-INK-DRAWING, verbale `TMP\g3\wt-inkdrawing\`): a
//! `mc:AlternateContent` whose Choice `Requires="wpi"` carries a
//! `wp:anchor` with the `wordprocessingInk` graphicData (an InkML
//! content part) is a floating ink annotation. LibreOffice renders
//! the CHOICE half - the ink strokes as a tiny filled vector path
//! at the anchor position (0.1 x 0.15 pt of ink on the only park
//! carrier, L4-124) - and the anchor is flow-inert at ANY extent
//! (wrapNone: the probes measured dy +0.00 on the following text
//! with both a 0.31 pt and a 10 cm extent; an ink-ONLY paragraph
//! keeps exactly the empty-paragraph line, the probe B +13.80 pt).
//! The VML `w:pict` of the Fallback - a `v:shape` with
//! `v:imagedata` pointing at an EMF twin - is dead markup for the
//! reference: LO never renders it (the drawn path matches the
//! Choice's extent, not the fallback's style box).
//!
//! The defect: the fallback's `v:imagedata` parsed as an INLINE
//! image (`finish_shape` drops the VML absolute position for image
//! shapes), the EMF channel failed interning and the failure branch
//! consumed a whole pilcrow line - one phantom line advance before
//! the host paragraph's text (+14.85 pt on L4-124, the driver of
//! its D class: 9 pages against the golden's 8).
//!
//! The law: the ink wrapper emits NO image twin from either half
//! (no run content, hence no line) and keeps the honest
//! `Feature::Other("wordprocessingInk")` reason for the strokes we
//! do not render - the same fallback decision the EMF twin produced
//! before, with a truthful name.
//!
//! RED stage: runtime - today the fallback pict parses under the
//! L-HFTXBX/L-HFPICT vocabulary and `finish_shape` emits the inline
//! `RunContent::Image` of the EMF twin, so the no-image assertions
//! fail for the intended reason (and the ink reason is absent).

mod common;

use common::{PACKAGE_RELS, zip_bytes};
use docx_model::parse;
use docx_model::{Block, Document, Feature, RunContent, WrapKind};
use ooxml_pkg::Package;

/// The ink part (an InkML trace, opaque to the parser: the model
/// carries the wrapper decision only - the strokes are not in the
/// vocabulary).
const INK_PART: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<inkml:ink xmlns:inkml="http://www.w3.org/2003/InkML">"#,
    r#"<inkml:trace>10304 5126 6144,'-10'0'2368</inkml:trace>"#,
    r#"</inkml:ink>"#,
);

/// The EMF twin of the fallback: opaque bytes (the channel rejection
/// is the engine's business; the parser only resolves the part).
const EMF_PART: &[u8] = b"\x01\x00\x00\x00-fixture-emf-";

/// The document relationships of the carrier, verbatim shapes:
/// `rId8` -> the ink content part (customXml type, as Word writes
/// it), `rId9` -> the EMF image of the fallback.
const INK_RELS: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
    r#"<Relationship Id="rId8" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml" Target="ink/ink1.xml"/>"#,
    r#"<Relationship Id="rId9" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.emf"/>"#,
    r#"</Relationships>"#,
);

/// The content types the two extra parts need (the ink part rides
/// the xml default).
const INK_TYPES: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">"#,
    r#"<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>"#,
    r#"<Default Extension="xml" ContentType="application/xml"/>"#,
    r#"<Default Extension="emf" ContentType="image/x-emf"/>"#,
    r#"<Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/>"#,
    r#"</Types>"#,
);

/// The namespaces the wrapper fragments declare (the document root
/// of `wrap_body` already carries `w` and `r`).
const NS: &str = concat!(
    r#"xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#,
    r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
    r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
    r#" xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml""#,
    r#" xmlns:v="urn:schemas-microsoft-com:vml""#,
);

/// The DrawingML Choice of the ink wrapper (the L4-124 shape): a
/// wrapNone anchor with a tiny extent whose graphicData is the
/// wordprocessingInk content part.
fn ink_choice() -> String {
    format!(
        concat!(
            r#"<mc:Choice Requires="wpi" {NS}><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="114300" distR="114300""#,
            r#" simplePos="0" relativeHeight="251659264" behindDoc="0" locked="0""#,
            r#" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>1532843</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>168975</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="3921" cy="3921"/>"#,
            r#"<wp:effectExtent l="19050" t="19050" r="53340" b="53340"/>"#,
            r#"<wp:wrapNone/>"#,
            r#"<wp:docPr id="1" name="Ink 1"/>"#,
            r#"<wp:cNvGraphicFramePr/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingInk">"#,
            r#"<w14:contentPart bwMode="auto" r:id="rId8">"#,
            r#"<w14:nvContentPartPr><w14:cNvContentPartPr/></w14:nvContentPartPr>"#,
            r#"<w14:xfrm><a:off x="0" y="0"/><a:ext cx="3921" cy="3921"/></w14:xfrm>"#,
            r#"</w14:contentPart></a:graphicData></a:graphic>"#,
            r#"</wp:anchor></w:drawing></mc:Choice>"#,
        ),
        NS = NS,
    )
}

/// The VML Fallback of the ink wrapper (the L4-124 shape): an
/// absolutely-positioned image shape whose `v:imagedata` is the EMF
/// twin - the dead-markup half the law skips.
fn ink_fallback() -> String {
    concat!(
        r#"<mc:Fallback><w:pict>"#,
        r#"<v:shapetype id="_x0000_t75" coordsize="21600,21600" o:spt="75""#,
        r#" o:preferrelative="t" path="m@4@5l@4@11@9@11@9@5xe" filled="f" stroked="f">"#,
        r#"<v:stroke joinstyle="miter"/></v:shapetype>"#,
        r##"<v:shape id="Ink 1" type="#_x0000_t75""##,
        r#" style="position:absolute;margin-left:120.5pt;margin-top:13.1pt;width:.7pt;height:.75pt;z-index:251659264;mso-wrap-style:square">"#,
        r#"<v:imagedata r:id="rId9" o:title=""/>"#,
        r#"</v:shape></w:pict></mc:Fallback>"#,
    )
    .to_string()
}

/// The full ink wrapper (Choice + Fallback).
fn ink_wrapper() -> String {
    format!(
        r#"<mc:AlternateContent {NS}>{}{}</mc:AlternateContent>"#,
        ink_choice(),
        ink_fallback(),
        NS = NS,
    )
}

/// Parse a body whose paragraphs carry the given inner XML, with the
/// ink part, the EMF twin and their relationships in the package.
fn parse_ink(inner: &str) -> Document {
    let document = common::wrap_body(inner);
    let entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", INK_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/_rels/document.xml.rels", INK_RELS.as_bytes()),
        ("word/ink/ink1.xml", INK_PART.as_bytes()),
        ("word/media/image1.emf", EMF_PART),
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

/// The image references of a paragraph, for assertions.
fn paragraph_images(paragraph: &docx_model::Paragraph) -> Vec<&docx_model::ImageRef> {
    paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Image(image) => Some(image),
            _ => None,
        })
        .collect()
}

/// The unsupported features, for assertions.
fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

#[test]
fn ink_wrapper_emits_no_inline_image_twin() {
    // The law: the ink anchor renders no image from EITHER half -
    // the Choice's ink strokes are not in the vocabulary (honest
    // reason) and the Fallback's EMF twin is dead markup the
    // reference never draws. Today the fallback `v:imagedata`
    // parses as an inline `RunContent::Image` (the L-HFTXBX/
    // L-HFPICT vocabulary), whose failed EMF interning consumes a
    // phantom pilcrow line in the body flow (+14.85 pt on L4-124,
    // the D driver).
    let inner = format!(
        r#"<w:p><w:r>{}</w:r><w:r><w:t>BRAVO</w:t></w:r></w:p>"#,
        ink_wrapper()
    );
    let document = parse_ink(&inner);
    let paragraph = first_paragraph(&document);
    let images = paragraph_images(paragraph);
    assert!(
        images.is_empty(),
        "the ink wrapper emits no image twin (neither the ink strokes \
         nor the dead EMF fallback): found {}",
        images.len()
    );
    assert!(
        features(&document).contains(&&Feature::Other("wordprocessingInk".to_owned())),
        "the ink strokes we do not render keep the honest reason: {:?}",
        features(&document)
    );
    // The host paragraph keeps its text: the flow stays at parity
    // with the reference (no phantom line before the text).
    let text: String = paragraph
        .runs
        .iter()
        .flat_map(|run| run.content.iter())
        .filter_map(|content| match content {
            RunContent::Text(text) => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(text, "BRAVO", "the text of the host paragraph survives");
}

#[test]
fn ink_only_paragraph_keeps_the_reason_and_no_image() {
    // The probe B shape: an ink-ONLY paragraph keeps exactly the
    // empty-paragraph line in the reference (the anchor needs a
    // host) - no image twin, the honest reason, and the paragraph
    // itself survives as an empty mark line.
    let inner = format!(r#"<w:p><w:r>{}</w:r></w:p>"#, ink_wrapper());
    let document = parse_ink(&inner);
    let paragraph = first_paragraph(&document);
    assert!(
        paragraph_images(paragraph).is_empty(),
        "the ink-only paragraph emits no image twin"
    );
    assert!(
        features(&document).contains(&&Feature::Other("wordprocessingInk".to_owned())),
        "the ink-only paragraph keeps the honest reason: {:?}",
        features(&document)
    );
}

#[test]
fn ink_choice_without_fallback_keeps_the_reason() {
    // The fallback-less form (a Word serialization that trusts the
    // reader with the Choice): the ink reason stays, no content.
    let inner = format!(
        r#"<w:p><w:r><mc:AlternateContent {NS}>{}</mc:AlternateContent></w:r><w:r><w:t>BRAVO</w:t></w:r></w:p>"#,
        ink_choice(),
        NS = NS,
    );
    let document = parse_ink(&inner);
    let paragraph = first_paragraph(&document);
    assert!(
        paragraph_images(paragraph).is_empty(),
        "the fallback-less ink wrapper emits no image"
    );
    assert!(
        features(&document).contains(&&Feature::Other("wordprocessingInk".to_owned())),
        "the fallback-less ink wrapper keeps the honest reason: {:?}",
        features(&document)
    );
}

#[test]
fn non_ink_wrapper_keeps_the_vml_image_twin() {
    // The pin (L-HFTXBX/L-HFPICT non-regression): the SAME wrapper
    // shape whose Choice is NOT ink (a plain wordprocessingShape
    // choice with no textbox, no wrap) keeps the measured law - the
    // fallback `w:pict` parses and its `v:imagedata` emits the
    // inline image twin with the EMF part and the VML style box
    // (.7 x .75 pt = 14 x 15 tw).
    let choice = format!(
        concat!(
            r#"<mc:Choice Requires="wps" {NS}><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="column"><wp:posOffset>0</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>0</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="8890" cy="9525"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:wrapNone/>"#,
            r#"<wp:docPr id="1" name="Picture 1"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
            r#"<wps:wsp xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape">"#,
            r#"<wps:cNvSpPr/></wps:wsp>"#,
            r#"</a:graphicData></a:graphic>"#,
            r#"</wp:anchor></w:drawing></mc:Choice>"#,
        ),
        NS = NS,
    );
    let inner = format!(
        r#"<w:p><w:r><mc:AlternateContent {NS}>{}{}</mc:AlternateContent></w:r></w:p>"#,
        choice,
        ink_fallback(),
        NS = NS,
    );
    let document = parse_ink(&inner);
    let paragraph = first_paragraph(&document);
    let images = paragraph_images(paragraph);
    let image = images
        .first()
        .unwrap_or_else(|| panic!("the non-ink fallback twin still parses as an image"));
    assert_eq!(image.part, "word/media/image1.emf");
    assert!(
        matches!(image.wrap, WrapKind::Inline),
        "the VML imagedata twin stays the inline image law"
    );
    assert_eq!(image.dimensions.width.get(), 14 * 635);
    assert_eq!(image.dimensions.height.get(), 15 * 635);
}

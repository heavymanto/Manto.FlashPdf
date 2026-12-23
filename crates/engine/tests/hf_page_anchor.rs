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

//! L1 tests of the PAGE-relative anchor inside a header/footer
//! part (G3, law L-HF-PAGEREL, verbale `TMP\g3\diag-img\verbale.md`,
//! where the carriers L4-088, L5-227 and L4-118 close the `M1_img`
//! channel with it): an axis with `relativeFrom="page"` places at
//! the ABSOLUTE page coordinate - `x0 = posOffset_H`,
//! `y_top = posOffset_V` from the page border, dimensions =
//! `wp:extent` - in a header part AND a footer part (L5-227 is a
//! footer), on every page of the section. The wrap is INERT in
//! the parts (L5-185/L4-118: a `wrapTight` anchor renders like a
//! `wrapNone` one). The margin/column H and paragraph V stay the
//! T28x-g header-only law (`hf_anchor.rs`); the numbers are the
//! probe values:
//!
//! - L5-227: footer pic `H page/6336030`, `V page/10403840`,
//!   extent 864235 x 252095 -> (498,9; 818,8) pt top-down,
//!   68,1 x 19,9 pt - rendered on every page of the section;
//! - L4-088: header `H margin` + 0 (x0 = the left margin 56,7 pt),
//!   `V page/385445` -> 30,30 pt from the page top, extent
//!   481,9 x 63,8 pt.

mod support;

use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use pdf_out::RenderImage;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The corpus styles of the T20a fixture (docDefaults Probe 11 pt,
/// after=0, an empty default paragraph style).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One `wp:anchor` drawing run with the given axis declarations
/// (relativeFrom keyword + posOffset in EMU), wrap element and
/// extent (EMU).
fn anchor_run(
    h_rel: &str,
    h_off_emu: i64,
    v_rel: &str,
    v_off_emu: i64,
    wrap: &str,
    cx: i64,
    cy: i64,
) -> String {
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="{}"><wp:posOffset>{}</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="{}"><wp:posOffset>{}</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="{}" cy="{}"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"{}"#,
            r#"<wp:docPr id="1" name="logo"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="1" name="l.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rIdL"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic></wp:anchor></w:drawing></w:r>"#,
        ),
        h_rel, h_off_emu, v_rel, v_off_emu, cx, cy, wrap, cx, cy,
    )
}

/// A header or footer part whose single paragraph carries the
/// given runs.
fn part_xml(root: &str, runs: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:{} xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<w:p><w:r><w:t>HH</w:t></w:r>{}</w:p></w:{}>"#,
        ),
        root,
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        runs,
        root,
    )
}

/// The part's image relationship (rIdL -> media/image1.png).
fn part_rels() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rIdL" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
        r#"</Relationships>"#,
    )
    .to_string()
}

/// The trailing sectPr with the DEFAULT reference of the given
/// kind (`rIdH1`/`rIdF1` -> header1.xml/footer1.xml).
fn sectpr(footer: bool) -> String {
    let reference = if footer {
        r#"<w:footerReference w:type="default" r:id="rIdF1"/>"#
    } else {
        r#"<w:headerReference w:type="default" r:id="rIdH1"/>"#
    };
    format!(
        concat!(
            r#"<w:sectPr>{}<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1440" w:right="720" w:bottom="1440" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ),
        reference,
    )
}

/// Two-plus pages of body, one default header-or-footer part
/// carrying the given runs, with its image relationship.
fn compose_fixture(dir: &TempDir, footer: bool, runs: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body: Vec<&str> = (0..150).map(|_| "corpo").collect();
    let part = if footer {
        "word/footer1.xml"
    } else {
        "word/header1.xml"
    };
    let mut spec = DocxSpec::a4(&body)
        .with_styles(&styles())
        .with_sectpr(&sectpr(footer));
    spec.hf_parts.push((
        part.to_string(),
        part_xml(if footer { "ftr" } else { "hdr" }, runs),
    ));
    if footer {
        spec.footer_refs.push("footer1.xml".to_string());
    } else {
        spec.header_refs.push("header1.xml".to_string());
    }
    spec.part_rels.push((part.to_string(), part_rels()));
    spec.media.push((
        "word/media/image1.png".to_string(),
        flat_png(10, 5, 2, 0x42),
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn footer_page_relative_anchor_places_at_absolute_page_coordinates() {
    // The L5-227 shape: a pic anchored in the DEFAULT footer with
    // H and V both page-relative - `H page/6336030` EMU = 9978 tw
    // (498,9 pt), `V page/10403840` EMU = 16384 tw (819,2 pt),
    // extent 864235 x 252095 EMU = 1361 x 397 tw (68,1 x 19,9 pt)
    // - rendered on EVERY page of the section. The anchor carries
    // `wrapTight` (the L5-185/L4-118 evidence): the wrap is inert
    // in a part, the placement is the page-relative law.
    let dir = TempDir::new("hf-page-footer");
    let composed = compose_fixture(
        &dir,
        true,
        &anchor_run(
            "page",
            6336030,
            "page",
            10403840,
            r#"<wp:wrapTight wrapText="bothSides"><wp:wrapPolygon edited="0"><wp:start x="0" y="0"/><wp:lineTo x="0" y="21600"/><wp:lineTo x="21600" y="21600"/><wp:lineTo x="21600" y="0"/></wp:wrapPolygon></wp:wrapTight>"#,
            864235,
            252095,
        ),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a page-relative footer anchor with a wrap is no reason: {composed:?}"
    );
    assert!(
        composed.document.pages.len() >= 2,
        "two body pages (got {})",
        composed.document.pages.len()
    );
    let expected = RenderImage {
        image: 0,
        x_tw: mantoconvert_units::Twips::new(9978),
        width_tw: mantoconvert_units::Twips::new(1361),
        height_tw: mantoconvert_units::Twips::new(397),
        y_tw: mantoconvert_units::Twips::new(16384),
        floating: true,
        behind_doc: false,
        crop: None,
    };
    for page in &composed.document.pages {
        assert_eq!(
            page.anchored_images,
            vec![expected.clone()],
            "every page carries the footer pic at the absolute page coordinates"
        );
    }
}

#[test]
fn header_page_relative_v_anchors_at_the_page_top() {
    // The L4-088 shape: a header anchor with H `margin` + 0 (x0 =
    // the left margin, 720 tw = 56,7 pt on this fixture) and V
    // `page/385445` EMU = 607 tw (30,30 pt) from the page TOP -
    // not the anchor paragraph's top - extent 6120130 x 810260 EMU
    // = 9638 x 1276 tw (481,9 x 63,8 pt), wrapNone, on every page.
    let dir = TempDir::new("hf-page-header");
    let composed = compose_fixture(
        &dir,
        false,
        &anchor_run(
            "margin",
            0,
            "page",
            385445,
            "<wp:wrapNone/>",
            6120130,
            810260,
        ),
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a page-relative header anchor is no reason: {composed:?}"
    );
    assert!(
        composed.document.pages.len() >= 2,
        "two body pages (got {})",
        composed.document.pages.len()
    );
    let expected = RenderImage {
        image: 0,
        x_tw: mantoconvert_units::Twips::new(720),
        width_tw: mantoconvert_units::Twips::new(9638),
        height_tw: mantoconvert_units::Twips::new(1276),
        y_tw: mantoconvert_units::Twips::new(607),
        floating: true,
        behind_doc: false,
        crop: None,
    };
    for page in &composed.document.pages {
        assert_eq!(
            page.anchored_images,
            vec![expected.clone()],
            "every page carries the header image at the absolute page-top law"
        );
    }
}

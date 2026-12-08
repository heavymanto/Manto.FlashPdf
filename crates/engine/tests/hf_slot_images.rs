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

//! L1 tests of the SLOT law for the images a header part places
//! (G3, law L-HF-SLOT, verbale `TMP\g3\diag-img\verbale.md` - the
//! 5 carriers L4-090, L4-160, L5-185, L5-191, L5-193 all close the
//! `M1_img` channel with it): the floating images follow the SAME
//! per-page slot selection as the part's text (T28d laws
//! HF-L1/HF-L2):
//!
//! - a `w:type="first"` reference is INERT without `w:titlePg` -
//!   its image renders nowhere (L5-191/193: our 22/23 ghost uses
//!   per document, LO 0);
//! - with `w:titlePg` the FIRST slot's image renders ONLY on the
//!   section's first page; the other pages carry the default
//!   slot's images (L4-090: 6 golden uses = 1 first + 5 default
//!   across 6 pages; we rendered 11 = both slots everywhere);
//! - a section whose first page carries the FIRST variant carries
//!   NO default image there (the suppression law - a blank first
//!   slot stays blank, never the default fallback).
//!
//! The wrapNone margin/paragraph placement law itself is T28x-g
//! (`hf_anchor.rs`); these tests pin WHICH pages carry the image.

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

/// One `wp:anchor` + `wrapNone` drawing run (the T28x-g law shape):
/// H margin + `off_h` tw, V paragraph + `off_v` tw, extent
/// 720 x 360 tw.
fn anchor_run(off_h: i32, off_v: i32) -> String {
    const CX: i64 = 457200; // 720 tw
    const CY: i64 = 228600; // 360 tw
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:anchor distT="0" distB="0" distL="0" distR="0" simplePos="0""#,
            r#" relativeHeight="1" behindDoc="0" locked="0" layoutInCell="1" allowOverlap="1">"#,
            r#"<wp:simplePos x="0" y="0"/>"#,
            r#"<wp:positionH relativeFrom="margin"><wp:posOffset>{}</wp:posOffset></wp:positionH>"#,
            r#"<wp:positionV relativeFrom="paragraph"><wp:posOffset>{}</wp:posOffset></wp:positionV>"#,
            r#"<wp:extent cx="{}" cy="{}"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:wrapNone/>"#,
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
        off_h * 635,
        off_v * 635,
        CX,
        CY,
        CX,
        CY,
    )
}

/// One `wp:inline` drawing run (the default slot's letterhead, the
/// T28d law HF-L4 shape): extent 720 x 360 tw.
fn inline_run() -> String {
    const CX: i64 = 457200; // 720 tw
    const CY: i64 = 228600; // 360 tw
    format!(
        concat!(
            r#"<w:r><w:drawing>"#,
            r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
            r#"<wp:extent cx="{}" cy="{}"/>"#,
            r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
            r#"<wp:docPr id="2" name="inline"/>"#,
            r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<pic:pic>"#,
            r#"<pic:nvPicPr><pic:cNvPr id="2" name="i.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
            r#"<pic:blipFill><a:blip r:embed="rIdL"/>"#,
            r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
            r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{}" cy="{}"/></a:xfrm>"#,
            r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
            r#"</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#,
        ),
        CX,
        CY,
        CX,
        CY,
    )
}

/// A header part whose single paragraph carries the given runs.
fn header_xml(runs: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:hdr xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<w:p>{}</w:p></w:hdr>"#,
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        runs,
    )
}

/// The header part's image relationship (rIdL -> media/image1.png).
fn header_rels() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rIdL" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
        r#"</Relationships>"#,
    )
    .to_string()
}

/// The trailing sectPr: the FIRST reference (rIdH1 -> header1.xml)
/// and - when `default` - the default one (rIdH2 -> header2.xml),
/// with `w:titlePg` when set.
fn sectpr(default: bool, title_pg: bool) -> String {
    let default_ref = if default {
        r#"<w:headerReference w:type="default" r:id="rIdH2"/>"#
    } else {
        ""
    };
    let title = if title_pg { "<w:titlePg/>" } else { "" };
    format!(
        concat!(
            r#"<w:sectPr><w:headerReference w:type="first" r:id="rIdH1"/>{}{}"#,
            r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1440" w:right="720" w:bottom="1440" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ),
        default_ref,
        title,
    )
}

/// Two-plus pages of body, the FIRST header part (rIdH1) and -
/// when asked - the default one (rIdH2), each with its image
/// relationship; `header1.xml` is the FIRST slot's part,
/// `header2.xml` the default slot's.
fn compose_fixture(
    dir: &TempDir,
    first_runs: &str,
    default_runs: Option<&str>,
    title_pg: bool,
) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body: Vec<&str> = (0..150).map(|_| "corpo").collect();
    let mut spec = DocxSpec::a4(&body)
        .with_styles(&styles())
        .with_sectpr(&sectpr(default_runs.is_some(), title_pg));
    spec.hf_parts.push((
        "word/header1.xml".to_string(),
        header_xml(first_runs),
    ));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels
        .push(("word/header1.xml".to_string(), header_rels()));
    if let Some(runs) = default_runs {
        spec.hf_parts
            .push(("word/header2.xml".to_string(), header_xml(runs)));
        spec.header_refs.push("header2.xml".to_string());
        spec.part_rels
            .push(("word/header2.xml".to_string(), header_rels()));
    }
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
fn first_slot_image_renders_only_on_the_sections_first_page() {
    // The L4-090 shape (titlePg, header3=first with the anchored
    // logo, header2=default with the inline one; the golden's 6
    // uses = 1 first + 5 default). The FIRST slot's float places
    // at the T28x-g law position - H = left margin 720 + 144 =
    // 864, V = the first paragraph's top (the header anchor 360)
    // - 144 = 216 - but ONLY on page 1: the other pages carry the
    // default slot's INLINE image (a line image, not a float),
    // and page 1 carries no default image (the suppression law).
    let dir = TempDir::new("hf-slot-first");
    let composed = compose_fixture(
        &dir,
        &anchor_run(144, -144),
        Some(&format!(r#"<w:r><w:t>HH</w:t></w:r>{}"#, inline_run())),
        true,
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a first-slot anchor is no reason"
    );
    assert!(
        composed.document.pages.len() >= 2,
        "two body pages (got {})",
        composed.document.pages.len()
    );
    let expected = RenderImage {
        image: 0,
        x_tw: mantoconvert_units::Twips::new(864),
        width_tw: mantoconvert_units::Twips::new(720),
        height_tw: mantoconvert_units::Twips::new(360),
        y_tw: mantoconvert_units::Twips::new(216),
        floating: true,
        behind_doc: false,
    };
    let first = &composed.document.pages[0];
    assert_eq!(
        first.anchored_images,
        vec![expected.clone()],
        "page 1 carries the FIRST slot's float at the law position"
    );
    assert!(
        first.lines.iter().all(|line| line.images.is_empty()),
        "page 1 carries no default-slot inline image (the suppression law)"
    );
    for page in &composed.document.pages[1..] {
        assert!(
            page.anchored_images.is_empty(),
            "the FIRST slot's float never leaks past the section's first page"
        );
        assert!(
            page.lines.iter().any(|line| !line.images.is_empty()),
            "the later pages carry the default slot's inline image"
        );
    }
}

#[test]
fn first_reference_without_title_pg_keeps_the_image_inert() {
    // The L5-191/193 shape: a `w:type="first"` reference whose
    // sectPr carries NO `w:titlePg` - LibreOffice renders the
    // image nowhere (0 uses; we rendered one ghost per page). The
    // section has no default reference, so no page carries any
    // header image at all.
    let dir = TempDir::new("hf-slot-inert");
    let composed = compose_fixture(&dir, &anchor_run(144, -144), None, false);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "an inert first reference reports nothing: {composed:?}"
    );
    assert!(
        composed.document.pages.len() >= 2,
        "two body pages (got {})",
        composed.document.pages.len()
    );
    for (number, page) in composed.document.pages.iter().enumerate() {
        assert!(
            page.anchored_images.is_empty(),
            "page {} carries no header image (the first reference is inert without titlePg)",
            number + 1
        );
    }
}

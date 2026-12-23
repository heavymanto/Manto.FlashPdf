// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 test of the header image step (G3, diagnosis L-DIAG-208): a
//! header paragraph whose only content is an inline image carries
//! its height in the line box, so an `atLeast 240` rule adds no
//! extra beyond the image - the same as `auto 240`, which already
//! matches the LibreOffice golden on L4-109 (title 169.4 pt vs LO
//! 170.2 pt). The step from the image line into the next header
//! paragraph read `twips - single_tw` with `single_tw = 0`, adding
//! the whole 240 tw and pushing the body below the golden.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The corpus styles of the T20a fixture (docDefaults Probe 11 pt,
/// after=0).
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

/// One `wp:inline` drawing run, extent 720 x 360 tw.
fn inline_run() -> &'static str {
    concat!(
        r#"<w:r><w:drawing>"#,
        r#"<wp:inline distT="0" distB="0" distL="0" distR="0">"#,
        r#"<wp:extent cx="457200" cy="228600"/>"#,
        r#"<wp:effectExtent l="0" t="0" r="0" b="0"/>"#,
        r#"<wp:docPr id="3" name="logo"/>"#,
        r#"<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
        r#"<pic:pic>"#,
        r#"<pic:nvPicPr><pic:cNvPr id="3" name="l.png"/><pic:cNvPicPr/></pic:nvPicPr>"#,
        r#"<pic:blipFill><a:blip r:embed="rIdL"/>"#,
        r#"<a:stretch><a:fillRect/></a:stretch></pic:blipFill>"#,
        r#"<pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="457200" cy="228600"/></a:xfrm>"#,
        r#"<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>"#,
        r#"</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#,
    )
}

/// The header part: the logo paragraph with the given line rule,
/// then an empty paragraph at `exact 200` (the L4-109 shape).
fn header_xml(line_rule: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:hdr xmlns:w="{}" xmlns:r="{}""#,
            r#" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing""#,
            r#" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#,
            r#" xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture">"#,
            r#"<w:p><w:pPr><w:spacing w:line="240" w:lineRule="{}"/></w:pPr>{}</w:p>"#,
            r#"<w:p><w:pPr><w:spacing w:line="200" w:lineRule="exact"/></w:pPr></w:p>"#,
            r#"</w:hdr>"#,
        ),
        support::W_NS,
        "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
        line_rule,
        inline_run(),
    )
}

/// The header image relationship (rIdL -> media/image1.png).
fn header_rels() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rIdL" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.png"/>"#,
        r#"</Relationships>"#,
    )
    .to_string()
}

/// The body baseline of the first line on page 1 under a header
/// whose logo paragraph carries the given line rule.
fn first_body_baseline(dir: &TempDir, line_rule: &str) -> i32 {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body: Vec<&str> = (0..4).map(|_| "corpo").collect();
    let mut spec = DocxSpec::a4(&body)
        .with_styles(&styles())
        .with_sectpr(concat!(
            r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdH1"/>"#,
            r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="100" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ));
    spec.hf_parts
        .push(("word/header1.xml".to_string(), header_xml(line_rule)));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels
        .push(("word/header1.xml".to_string(), header_rels()));
    spec.media.push((
        "word/media/image1.png".to_string(),
        flat_png(10, 5, 2, 0x42),
    ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    // Lines 0 and 1 are the header (logo, empty exact paragraph); line 2 is the body.
    composed.document.pages[0].lines[2].baseline_tw.get()
}

#[test]
fn atleast_logo_paragraph_adds_no_extra_over_its_image() {
    // The image's line box already exceeds the 240 tw floor, so the
    // atLeast rule must read as auto 240 (zero extra): the body
    // floor is the same under both rules.
    let auto = first_body_baseline(&TempDir::new("hdr-img-auto"), "auto");
    let atleast = first_body_baseline(&TempDir::new("hdr-img-atleast"), "atLeast");
    assert_eq!(
        atleast, auto,
        "atLeast 240 over an image taller than 240 tw must not add the 240 tw extra"
    );
}

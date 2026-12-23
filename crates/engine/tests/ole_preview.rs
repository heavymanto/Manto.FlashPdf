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

//! L1 tests of the OLE object preview (`w:object` carrying a `v:shape`
//! with a `v:imagedata` preview, DOCX-NEW L-DIAG-163): the preview is an
//! inline image of the body run flow, the same law the VML `w:pict`
//! image follows. The dimensions come from the `v:shape/@style`
//! width/height, the part from the `v:imagedata/@r:id` relationship.
//!
//! The golden master (L2-039) draws one such object per page at the
//! shape size. Today the `w:object` element falls to the generic arm of
//! `parse_run`, so the run keeps the honest `Other(w:object)` reason and
//! the preview never composes.
//!
//! RED stage: runtime - the body composes no image, the reason
//! `Other(w:object)` stays.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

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

/// A body paragraph holding one OLE object whose preview is the VML
/// shape of 100 x 50 pt (2000 x 1000 tw) with the image relationship.
fn object_paragraph() -> String {
    concat!(
        r#"<w:p><w:r><w:object w:dxaOrig="4320" w:dyaOrig="2544">"#,
        r#"<v:shape id="_x0000_i1025" style="width:100pt;height:50pt" o:ole="">"#,
        r#"<v:imagedata r:id="rIdMedia1" o:title=""/>"#,
        r#"</v:shape>"#,
        r#"<o:OLEObject Type="Embed" ProgID="PBrush" ShapeID="_x0000_i1025" DrawAspect="Content" ObjectID="_1" r:id="rIdOle1"/>"#,
        r#"</w:object></w:r></w:p>"#,
    )
    .to_string()
}

fn compose(dir: &TempDir, spec: &DocxSpec) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn ole_preview_composes_as_an_inline_image_of_the_body() {
    let dir = TempDir::new("ole-preview-body");
    let mut spec = DocxSpec::a4(&["Corpo"])
        .with_styles(&styles())
        .with_media("word/media/image1.png", flat_png(6, 3, 2, 0x7B));
    spec.extra_body.push_str(&object_paragraph());
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.document.images.len(),
        1,
        "the OLE preview composes as one image"
    );
}

#[test]
fn ole_object_keeps_no_honest_reason_once_the_preview_composes() {
    let dir = TempDir::new("ole-preview-reason");
    let mut spec = DocxSpec::a4(&["Corpo"])
        .with_styles(&styles())
        .with_media("word/media/image1.png", flat_png(6, 3, 2, 0x7B));
    spec.extra_body.push_str(&object_paragraph());
    let composed = compose(&dir, &spec);
    let reasons: Vec<String> = match &composed.decision {
        engine::FallbackDecision::Convert => Vec::new(),
        engine::FallbackDecision::Fallback(reasons) => reasons
            .iter()
            .map(|reason| format!("{:?}", reason.feature))
            .collect(),
    };
    assert!(
        !reasons.iter().any(|feature| feature.contains("w:object")),
        "the w:object reason is gone once the preview composes"
    );
}

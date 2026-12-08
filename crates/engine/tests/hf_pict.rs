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

//! L1 tests of the VML image shape (`w:pict` with `v:imagedata`, no
//! textbox content) inside header/footer parts (DOCX-NEW campaign,
//! causa 3d HF-PICT - law L-HFPICT): the shape is an INLINE image of
//! the run flow - the same law the inline `wp:drawing` follows in a
//! part (T28d law HF-L4, the DOCK-ADV letterheads): the image
//! composes on its own line, the image ascent extends the line, the
//! extent clamps the text area. The dimensions come from the
//! `v:shape/@style` width/height (twips to EMU), the part from the
//! `v:imagedata/@r:id` relationship of the carrying part.
//!
//! The census (`TMP\docx-new\passo0-hfpict.txt`): 8 image picts over
//! 4 DOCX-NEW documents (L4-70 x6, L4-129, L5-56), all the inline
//! form, zero in every certified corpus.
//!
//! The probe-face numbers: A = 176 at 11 pt; header anchor 360; A4
//! with the 720 tw margins, filo 10466. The fixture shape is 100 x
//! 50 pt (2000 x 1000 tw): the image line anchors at 360 + 1000 =
//! 1360, the centered figure at 720 + (10466 - 2000) / 2 = 4953,
//! the extent pushes the body to 1360 + 176 = 1536.
//!
//! RED stage: runtime - today the image pict keeps the honest
//! `Other(w:pict)` reason (a pict without textbox paragraphs) and
//! composes nothing.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use pdf_out::RenderImage;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, flat_png, font_config, ttf};

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing.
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

/// A `w:hdr` part whose only paragraph carries the VML image shape
/// of the fixtures (100 x 50 pt, centered).
fn pict_header() -> String {
    let r_ns = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:hdr xmlns:w="{}""#,
            r#" xmlns:r="{}" xmlns:v="urn:schemas-microsoft-com:vml">"#,
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r><w:pict>"#,
            r#"<v:shape style="width:100pt;height:50pt">"#,
            r#"<v:imagedata r:id="rIdImg1" o:title="logo"/>"#,
            r#"</v:shape></w:pict></w:r></w:p></w:hdr>"#,
        ),
        support::W_NS,
        r_ns,
    )
}

/// The per-part rels of the image-carrying part.
fn image_part_rels() -> String {
    concat!(
        r#"<?xml version="1.0"?><Relationships"#,
        r#" xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#,
        r#"<Relationship Id="rIdImg1""#,
        r#" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image""#,
        r#" Target="media/logo.png"/></Relationships>"#,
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
fn vml_image_in_header_composes_on_its_own_line() {
    // The T28d law HF-L4 on the VML twin: the image composes on its
    // own line (baseline 360 + 1000 = 1360), the centered figure at
    // 720 + (10466 - 2000) / 2 = 4953, the extent clamps the text
    // area and pushes the body to 1536. The honest `w:pict` reason
    // is gone.
    let dir = TempDir::new("hf-pict-hdr");
    let mut spec = DocxSpec::a4(&["Corpo"]).with_styles(&styles());
    spec.hf_parts
        .push(("word/header1.xml".to_string(), pict_header()));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels
        .push(("word/header1.xml".to_string(), image_part_rels()));
    spec.media
        .push(("word/media/logo.png".to_string(), flat_png(6, 3, 2, 0x80)));
    let composed = compose(&dir, &spec);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the VML image pict discharges the honest reason"
    );
    assert_eq!(
        composed.document.images.len(),
        1,
        "the PNG interns as one XObject"
    );
    let page = &composed.document.pages[0];
    let line = page
        .lines
        .iter()
        .find(|line| line.baseline_tw.get() == 1360)
        .expect("the image line anchors at 360 + 1000");
    assert!(
        line.runs.is_empty(),
        "the image sits alone on its line (the mixed lacuna)"
    );
    assert_eq!(
        line.images,
        vec![RenderImage {
            image: 0,
            x_tw: Twips::new(4953),
            y_tw: Twips::new(0),
            width_tw: Twips::new(2000),
            height_tw: Twips::new(1000),
            floating: false,
            behind_doc: false,
            crop: None,
        }],
        "the centered figure, the dimensions from the VML style"
    );
    assert!(
        page.lines.iter().any(|line| line.baseline_tw.get() == 1536),
        "the image extent (clamp 1360) pushes the body down"
    );
}

#[test]
fn vml_image_without_relationship_stays_honest() {
    // A `v:imagedata` whose r:id resolves to nothing (or a shape
    // without dimensions) keeps the honest `w:pict` reason - the
    // channel names the pict, the text of the part still composes.
    let dir = TempDir::new("hf-pict-dangling");
    let header = pict_header().replace("rIdImg1", "rIdMissing");
    let mut spec = DocxSpec::a4(&["Corpo"]).with_styles(&styles());
    spec.hf_parts.push(("word/header1.xml".to_string(), header));
    spec.header_refs.push("header1.xml".to_string());
    spec.part_rels
        .push(("word/header1.xml".to_string(), image_part_rels()));
    spec.media
        .push(("word/media/logo.png".to_string(), flat_png(6, 3, 2, 0x80)));
    let composed = compose(&dir, &spec);
    match &composed.decision {
        FallbackDecision::Fallback(list) => assert!(
            list.iter()
                .any(|reason| format!("{:?}", reason.feature).contains("w:pict")),
            "the dangling image pict keeps its honest reason, found: {list:?}"
        ),
        FallbackDecision::Convert => panic!("a dangling r:id must stay honest"),
    }
}

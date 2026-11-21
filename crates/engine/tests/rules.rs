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

//! L1 tests of the border-rule plumbing of the engine (task T12c,
//! I-06/I-07 amendments ratified 12 Nov 2026): a direct
//! `w:pBdr/w:bottom` travels the whole pipeline - parser, cascade,
//! layout rule emission, `RenderRule` mapping - and a borderless
//! document emits none. The drawing itself has its own L1 suite in
//! `pdf-out` (tests/rules.rs); here only the composition contract.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use pdf_out::{Color, RenderRule};

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_docx, write_probe_font};

/// One paragraph with the corpus Title border (single/8/4, accent
/// blue) and one probe-font run at 11 pt.
const BORDERED_BODY: &str = concat!(
    r#"<w:p><w:pPr><w:pBdr>"#,
    r#"<w:bottom w:val="single" w:sz="8" w:space="4" w:color="4F81BD"/>"#,
    r#"</w:pBdr></w:pPr>"#,
    r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
    r#"<w:t xml:space="preserve">Title text</w:t></w:r></w:p>"#
);

/// An engine over a fixture directory holding only the probe font.
fn fixture_engine(tag: &str) -> (TempDir, Engine) {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    (dir, engine)
}

#[test]
fn a_direct_pbdr_reaches_the_render_document() {
    let (dir, engine) = fixture_engine("pbdr-rule");
    let spec = DocxSpec {
        page: (11906, 16838),
        paragraphs: vec![],
        extra_body: BORDERED_BODY.to_string(),
        styles_xml: None,
        numbering_xml: None,
        media: Vec::new(),
        ..DocxSpec::a4(&[])
    };
    let docx = dir.write("bordered.docx", &docx_bytes(&spec));

    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a modeled bottom border is no fallback reason"
    );
    assert_eq!(composed.document.pages.len(), 1);

    // The probe face at 11 pt: hhea 800/-200 at 1000 upem gives
    // A = 176 and D = 44 twips. First baseline = 720 + 176 = 896;
    // ratified law (page coordinates, from the top): top = 896 +
    // 44 + space(80) = 1020, thickness sz/8 = 20 twips, extents =
    // the column (720..11186 on A4 with 720 twip margins).
    assert_eq!(
        composed.document.pages[0].rules,
        vec![RenderRule {
            x0_tw: Twips::new(720),
            x1_tw: Twips::new(11186),
            top_tw: Twips::new(1020),
            thickness_tw: Twips::new(20),
            color: Some(Color {
                r: f64::from(0x4F) / 255.0,
                g: f64::from(0x81) / 255.0,
                b: f64::from(0xBD) / 255.0,
            }),
        }]
    );
}

#[test]
fn a_plain_document_emits_no_rules() {
    let (dir, engine) = fixture_engine("pbdr-plain");
    let docx = write_docx(&dir, "plain.docx", &["Hello world"]);

    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(composed.document.pages.len(), 1);
    assert!(
        composed.document.pages[0].rules.is_empty(),
        "no border, no rule"
    );
}

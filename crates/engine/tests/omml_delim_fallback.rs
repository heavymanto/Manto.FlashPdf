// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the delimiter fallback law L-DELIMFALLBACK (G3 math
//! laws, verbale `TMP\g3\diag-math\verbale.md` legge 3): a
//! begChr/endChr/sepChr character off the regular math face resolves
//! through the fallback cascade (OpenSymbol, then Lucida Sans
//! Unicode) instead of being dropped. The carrier: L6-240 zone 9,
//! the covariance formula `<a_l a_m*>` - the golden renders U+27E8
//! and U+27E9 from OpenSymbol (GID 2/3, the fontmap probe
//! `fontmap-240.txt`) while the same codepoints in a plain `m:t`
//! already render in both engines (the p3 probe); the bug is
//! confined to the delimiter path, which never consulted the
//! cascade.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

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

/// The probe OpenSymbol face (the omml_fallback_face shape) carrying
/// the mathematical angle brackets the law reads, with the
/// parentheses' own ink box (the cover arithmetic stays comparable).
fn open_symbol() -> FaceSpec {
    FaceSpec {
        family: "OpenSymbol".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 2048,
        hhea: (1825, -443, 0),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        postscript_name: Some("OpenSymbol".to_string()),
    }
    .with_glyph('\u{27e8}', 512) // ⟨
    .with_glyph('\u{27e9}', 512) // ⟩
    .with_ink('\u{27e8}', 128, 384, -512, 1792)
    .with_ink('\u{27e9}', 128, 384, -512, 1792)
}

/// Composes a one-zone document with the math faces and the
/// OpenSymbol fallback face.
fn compose(dir: &TempDir, zone_body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    dir.write("OpenSymbol.ttf", &ttf(&open_symbol()));
    let body = format!("<w:p>{zone_body}</w:p>");
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The zone of the single line of the single page.
fn zone(composed: &engine::Composed) -> &pdf_out::RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    assert_eq!(page.lines[0].math.len(), 1, "one zone per line");
    &page.lines[0].math[0]
}

#[test]
fn off_face_delimiters_render_from_the_cascade() {
    // The L6-240 zone 9 shape: begChr/endChr U+27E8/U+27E9, absent
    // from the Liberation faces, present on OpenSymbol - the golden
    // master's own carrier (fontmap-240.txt: GID 2 and 3).
    let dir = TempDir::new("delim-fallback");
    let body = concat!(
        r#"<m:oMath><m:d><m:dPr><m:begChr m:val="⟨"/>"#,
        r#"<m:endChr m:val="⟩"/></m:dPr>"#,
        r#"<m:e><m:r><m:t>a</m:t></m:r></m:e></m:d></m:oMath>"#,
    );
    let composed = compose(&dir, body);
    let math = zone(&composed);
    let texts: String = math.atoms.iter().map(|atom| atom.text).collect();
    assert_eq!(texts, "⟨a⟩", "the delimiters are not dropped");
    assert_eq!(math.atoms.len(), 3, "beg, the element, end");
    // The delimiters ride the OpenSymbol face; the letter keeps the
    // italic L1 face.
    assert_eq!(
        composed.document.fonts[math.atoms[0].font].name, "OpenSymbol",
        "the opening bracket's face"
    );
    assert_eq!(
        composed.document.fonts[math.atoms[2].font].name, "OpenSymbol",
        "the closing bracket's face"
    );
    assert_eq!(
        composed.document.fonts[math.atoms[1].font].name, "LiberationSerif-Italic",
        "the letter keeps its L1 face"
    );
    // The delimiter law is unchanged: the same cover arithmetic as
    // the paren zone (the fixture shares the ink box), so the pens
    // are the omml_multie single-element ones.
    let pens: Vec<i32> = math.atoms.iter().map(|atom| atom.x_tw.get()).collect();
    assert_eq!(pens, vec![705, 785, 925], "the pen walk");
    assert_eq!(math.atoms[0].y_size_pt, 11.95, "the grown scale");
}

#[test]
fn ascii_delimiters_stay_on_the_regular_face() {
    // The chain order control: the ASCII parentheses live on the
    // regular L1 face and never ride the cascade (the byte-identity
    // guard of every existing delimiter pin).
    let dir = TempDir::new("delim-fallback-ascii");
    let body = r#"<m:oMath><m:d><m:e><m:r><m:t>a</m:t></m:r></m:e></m:d></m:oMath>"#;
    let composed = compose(&dir, body);
    let math = zone(&composed);
    let texts: String = math.atoms.iter().map(|atom| atom.text).collect();
    assert_eq!(texts, "(a)", "the default delimiters");
    assert_eq!(
        composed.document.fonts[math.atoms[0].font].name, "LiberationSerif",
        "the paren stays on the regular face"
    );
}

#[test]
fn plain_text_brackets_already_render() {
    // The verbale's control pin: the SAME codepoint in a plain `m:t`
    // renders through the text-atom cascade in both engines (the p3
    // probe) - the law only repairs the delimiter path.
    let dir = TempDir::new("delim-fallback-text");
    let body = r#"<m:oMath><m:r><m:t>a⟨c</m:t></m:r></m:oMath>"#;
    let composed = compose(&dir, body);
    let math = zone(&composed);
    let texts: String = math.atoms.iter().map(|atom| atom.text).collect();
    assert_eq!(texts, "a⟨c", "the text atoms");
    assert_eq!(
        composed.document.fonts[math.atoms[1].font].name, "OpenSymbol",
        "the text fallback face"
    );
}

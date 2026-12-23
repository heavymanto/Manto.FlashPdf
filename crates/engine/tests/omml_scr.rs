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

//! L1 tests of the mathematical-script law L-SCR-DOUBLESTRUCK (G3
//! math laws, verbale `TMP\g3\diag-math\verbale.md` legge 4):
//! `m:scr="double-struck"` maps the run's characters onto the
//! Mathematical Alphanumeric codepoints (the U+1D400 block with the
//! Unicode holes - 'Z' -> U+2124 ℤ), rendered through the cascade
//! when a face carries the codepoint; every codepoint NO cascade
//! face carries stays the base letter (the measured LO inertia: 15
//! combinations of the p3-scr probe render the base letter, only ℤ
//! maps). The other `m:scr` values (script, fraktur, sans-serif,
//! monospace) never map - the base letter, the already-ours
//! behavior.
//!
//! The carrier: L6-240 zone 1 - "ℤ/5ℤ" of the summary, the golden's
//! ℤ from OpenSymbol GID 1 (fontmap-240.txt); the old engine
//! rendered "Z/5Z" (the scr attribute was a silent no-op).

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

/// The italic math face of the omml suites PLUS the 'Z' and 'l' the
/// scr law exercises. A LOCAL face - the shared `math_italic()` must
/// not gain glyphs (the sorted-codepoint ids would shift under the
/// existing pins).
fn math_italic_scr() -> FaceSpec {
    FaceSpec::math_italic()
        .with_glyph('Z', 1024)
        .with_ink('Z', 128, 896, -384, 896)
        .with_glyph('l', 1024)
        .with_ink('l', 128, 896, -384, 896)
}

/// The probe OpenSymbol face carrying the double-struck Z (the
/// golden's own carrier, fontmap-240.txt GID 1). It does NOT carry
/// the lowercase double-struck block - the availability check of the
/// law keeps those letters base.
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
    .with_glyph('\u{2124}', 1024) // ℤ
    .with_ink('\u{2124}', 128, 896, -384, 896)
}

/// Composes a one-zone document with the math faces and the
/// OpenSymbol fallback face.
fn compose(dir: &TempDir, zone_body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&math_italic_scr()));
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
fn double_struck_z_maps_to_the_cascade() {
    // The L6-240 zone 1 shape: scr=double-struck 'Z' renders ℤ from
    // OpenSymbol - the golden's "ℤ/5ℤ".
    let dir = TempDir::new("scr-double-struck-z");
    let body = concat!(
        r#"<m:oMath><m:r><m:rPr><m:scr m:val="double-struck"/></m:rPr>"#,
        r#"<m:t>Z</m:t></m:r></m:oMath>"#,
    );
    let composed = compose(&dir, body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 1, "one atom");
    assert_eq!(math.atoms[0].text, '\u{2124}', "the double-struck Z");
    assert_eq!(
        composed.document.fonts[math.atoms[0].font].name, "OpenSymbol",
        "the golden's own carrier"
    );
}

#[test]
fn double_struck_letters_off_every_face_stay_base() {
    // The measured inertia: the lowercase double-struck block
    // (U+1D552..) is on NO face of the bench - the letter renders
    // base, on the italic L1 face (the p3-scr probe: 'l' renders
    // 'l' in both engines).
    let dir = TempDir::new("scr-double-struck-l");
    let body = concat!(
        r#"<m:oMath><m:r><m:rPr><m:scr m:val="double-struck"/></m:rPr>"#,
        r#"<m:t>l</m:t></m:r></m:oMath>"#,
    );
    let composed = compose(&dir, body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 1, "one atom");
    assert_eq!(math.atoms[0].text, 'l', "the base letter");
    assert_eq!(
        composed.document.fonts[math.atoms[0].font].name, "LiberationSerif-Italic",
        "the base letter keeps its L1 face"
    );
}

#[test]
fn the_other_scripts_never_map() {
    // The p3-scr probe: script, fraktur, sans-serif and monospace
    // render the base letter in LO - the already-ours behavior, now
    // pinned (15 combinations, only ℤ maps).
    for scr in ["script", "fraktur", "sans-serif", "monospace"] {
        let dir = TempDir::new("scr-inertia");
        let body = format!(
            concat!(
                r#"<m:oMath><m:r><m:rPr><m:scr m:val="{}"/></m:rPr>"#,
                r#"<m:t>Z</m:t></m:r></m:oMath>"#,
            ),
            scr
        );
        let composed = compose(&dir, &body);
        let math = zone(&composed);
        assert_eq!(math.atoms.len(), 1, "one atom ({scr})");
        assert_eq!(math.atoms[0].text, 'Z', "the base letter ({scr})");
        assert_eq!(
            composed.document.fonts[math.atoms[0].font].name, "LiberationSerif-Italic",
            "the base letter keeps its L1 face ({scr})"
        );
    }
}

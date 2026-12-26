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

//! L1 tests of the R-16 fallback chain (T31b, paper-quality series):
//! the four codepoints the golden master renders from Lucida Sans
//! Unicode — `↦` U+21A6, `⋃` U+22C3, `⋄` U+22C4, `⋆` U+22C6 (census
//! `TMP\t31\passo0\census_math_chars.txt`: they are off OpenSymbol
//! too) — render from a SECOND fallback face after OpenSymbol. The
//! chain order mirrors the golden: a character both faces carry
//! renders from OpenSymbol (the master's own carrier); the Lucida
//! face resolves from the SYSTEM cascade only (it is a proprietary
//! Windows font, never bundled — ADR-0018 covers OpenSymbol alone);
//! without it the character stays transparent (the honest gap).
//!
//! Since L-MATHOBJECT (R-16) the pens read the glyph boxes - here the
//! advance, 120 tw for an ink of [15, 105] - and not the bare ink: the
//! pinned values follow the boxes, the worked sums in the comments below
//! still show the ink.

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

/// The probe OpenSymbol face: carries `∈` (and NOT `↦` — the census
/// law: the four Lucida codepoints are off OpenSymbol).
fn open_symbol() -> FaceSpec {
    FaceSpec {
        family: "OpenSymbol".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 2048,
        hhea: (1825, -443, 0),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        // The real face: the bundled OpenSymbol.ttf declares nameID 6
        // "OpenSymbol" (no -Regular suffix).
        postscript_name: Some("OpenSymbol".to_string()),
    }
    .with_glyph('\u{2208}', 1024) // ∈
    .with_ink('\u{2208}', 128, 896, -256, 896)
}

/// The probe Lucida face: carries `↦` and ALSO `∈` (to pin the order
/// — a character both fallback faces cover renders from OpenSymbol).
#[track_caller]
fn lucida(with_element: bool) -> FaceSpec {
    let mut spec = FaceSpec {
        family: "Lucida Sans Unicode".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 2048,
        hhea: (1825, -443, 0),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        // The real face: lucon.ttf declares nameID 6
        // "LucidaSansUnicode" (as the golden LO PDFs emit).
        postscript_name: Some("LucidaSansUnicode".to_string()),
    }
    .with_glyph('\u{21a6}', 900) // ↦
    .with_ink('\u{21a6}', 100, 800, -200, 800);
    if with_element {
        spec = spec
            .with_glyph('\u{2208}', 777) // ∈ — a DIFFERENT advance
            .with_ink('\u{2208}', 111, 666, -222, 666);
    }
    spec
}

/// Composes a one-zone document with the given fallback faces.
fn compose(
    dir: &TempDir,
    zone_body: &str,
    with_open_symbol: bool,
    with_lucida: bool,
) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    if with_open_symbol {
        dir.write("OpenSymbol.ttf", &ttf(&open_symbol()));
    }
    if with_lucida {
        dir.write("LucidaSansUnicode.ttf", &ttf(&lucida(with_open_symbol)));
    }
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
fn lucida_renders_the_codepoints_open_symbol_lacks() {
    // `↦` is off the Liberation faces AND off OpenSymbol (the census
    // law): the second fallback face carries it — upright, never
    // merged, standard pen law.
    let dir = TempDir::new("chain-lucida");
    let body = "<m:oMath><m:r><m:t>a\u{21a6}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, true, true);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "a, the Lucida ↦, c");
    let middle = &math.atoms[1];
    assert_eq!(middle.text, '\u{21a6}', "the second-fallback character");
    assert_eq!(
        composed.document.fonts[middle.font].name, "LucidaSansUnicode",
        "the second fallback face (the PostScript name of the real face)"
    );
    assert_eq!(middle.size_pt, 12.0, "the math size");
    // The pen law (the T30b twin): `a` pen 0, ink [15, 105] at 12 pt,
    // G = 50 tw: the ↦ lsb 100/2048*240 = 11.71875 tw, pen = 105 +
    // 50 - 11.71875 = 143.28125, ink end 143.28125 + 800/2048*240 =
    // 237.03125. The finish normalizes to the ink origin 15, adds
    // the box left 720 (143.28125 - 15 + 720 = 848.28125) and rounds
    // to whole twips (R-06): 848.
    assert_eq!(middle.x_tw.get(), 873, "the second-fallback pen");
    // The trailing `c` continues after the ↦ ink end (pen 237.03125 +
    // 50 - 15 = 272.03125) then - 15 + 720 = 977.03125 -> 977.
    assert_eq!(math.atoms[2].x_tw.get(), 1037, "the next pen");
}

#[test]
fn lucida_absent_keeps_the_honest_gap() {
    // Without the Lucida face in the cascade (a machine without the
    // system font) the character stays transparent — the behavior is
    // exactly the pre-chain one.
    let dir = TempDir::new("chain-absent");
    let body = "<m:oMath><m:r><m:t>a\u{21a6}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, true, false);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "a and c only");
    assert!(math.unmapped.contains(&'\u{21a6}'), "the honest note");
}

#[test]
fn lucida_never_shadows_open_symbol() {
    // The order mirrors the golden master: a character BOTH fallback
    // faces carry renders from OpenSymbol (the Lucida fixture maps ∈
    // with a different advance to make the choice observable).
    let dir = TempDir::new("chain-order");
    let body = "<m:oMath><m:r><m:t>a\u{2208}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, true, true);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "a, the OpenSymbol ∈, c");
    let middle = &math.atoms[1];
    assert_eq!(
        composed.document.fonts[middle.font].name, "OpenSymbol",
        "the first fallback wins"
    );
}

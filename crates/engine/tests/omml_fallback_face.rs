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
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the R-16 L1-bis fallback face (T30b, night campaign):
//! a math character off the L1 map (the `m:t` characters the
//! Liberation Serif cmaps do not carry - the papers' `∈` x218, `∥`
//! x152, `⋅` x48) renders from the OpenSymbol face, the golden
//! master's own carrier for those glyphs (probe
//! `TMP\t30\lo_font_probe2.txt`: LO maps every one of them to its
//! embedded OpenSymbol). The fallback atoms are upright, never merge,
//! and keep the standard pen law; a character off BOTH faces stays
//! transparent (the honest gap, `↦`/`⋃`/`⋄` - LO itself falls back to
//! a system font for those). Without OpenSymbol in the cascade the
//! behavior is unchanged (the lookups just miss).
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

/// The probe OpenSymbol face: family "OpenSymbol", upem 2048, hhea
/// 1825/-443 like the real face, mapping the fallback characters the
/// tests exercise with hand-computable ink boxes.
fn open_symbol() -> FaceSpec {
    FaceSpec {
        family: "OpenSymbol".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 2048,
        hhea: (1825, -443, 0),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        // The REAL face: the bundled OpenSymbol.ttf declares nameID 6
        // "OpenSymbol" (verified with fontTools) - the convention
        // would add a "-Regular" suffix the real font does not carry.
        postscript_name: Some("OpenSymbol".to_string()),
    }
    .with_glyph('\u{2208}', 1024) // ∈
    .with_glyph('\u{2225}', 1024) // ∥
    .with_ink('\u{2208}', 128, 896, -256, 896)
    .with_ink('\u{2225}', 128, 896, -256, 896)
}

/// Composes a one-zone document with the math faces, the fallback
/// face, and the `w:jc`-free display zone shape of the omml suites.
fn compose(dir: &TempDir, zone_body: &str, with_fallback: bool) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    if with_fallback {
        dir.write("OpenSymbol.ttf", &ttf(&open_symbol()));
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
fn fallback_renders_from_open_symbol() {
    let dir = TempDir::new("fallback-face");
    let body = "<m:oMath><m:r><m:t>a\u{2208}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, true);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "a, the fallback ∈, c");
    // The ∈ atom comes from the OpenSymbol face.
    let middle = &math.atoms[1];
    assert_eq!(middle.text, '\u{2208}', "the fallback character");
    assert_eq!(
        composed.document.fonts[middle.font].name, "OpenSymbol",
        "the fallback face"
    );
    assert_eq!(middle.size_pt, 12.0, "the math size");
    // The pen law: the fallback never merges - it places like a
    // sign, ink-anchored one G past the previous ink. `a` pen 0,
    // ink [15, 105] at 12 pt, G = 50 tw: the ∈ lsb 128/2048*240 =
    // 15 tw, pen = 105 + 50 - 15 = 140, ink end 230. The finish
    // normalizes to the ink origin 15 and the display placement
    // adds the box left 720: 140 - 15 + 720 = 845.
    assert_eq!(middle.x_tw.get(), 872, "the fallback pen");
    // The trailing `c` continues after the ∈ ink end (pen 140 + 105
    // = 245) with the same law: pen 280 - 15 + 720 = 985.
    assert_eq!(math.atoms[2].x_tw.get(), 1051, "the next pen");
}

#[test]
fn fallback_off_both_faces_stays_transparent() {
    // `↦` is off the Liberation faces AND off the probe OpenSymbol:
    // the honest transparent gap. (T31b: with a Lucida Sans Unicode
    // face in the cascade it would render from it — the chain suite
    // pins that law; this fixture carries no Lucida.)
    let dir = TempDir::new("fallback-none");
    let body = "<m:oMath><m:r><m:t>a\u{21a6}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, true);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "a and c only");
    assert_eq!(math.atoms[0].text, 'a');
    assert_eq!(math.atoms[1].text, 'c');
    // The unmapped character is noted for the report.
    assert!(math.unmapped.contains(&'\u{21a6}'), "the honest note");
}

#[test]
fn fallback_without_the_face_is_unchanged() {
    // No OpenSymbol in the cascade: the off-map character stays
    // transparent exactly like before the fallback existed.
    let dir = TempDir::new("fallback-absent");
    let body = "<m:oMath><m:r><m:t>a\u{2208}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, false);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "a and c only");
    assert!(math.unmapped.contains(&'\u{2208}'), "the honest note");
}

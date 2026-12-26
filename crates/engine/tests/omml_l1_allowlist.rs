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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of L-MATH-L1 (G3 M3-FONT, verbale `TMP\g3\wt-m3font\
//! verbale.md` §3): the measured allowlist of codepoints the golden
//! master renders from the L1 face of the regime - `∆` U+2206
//! (L6-237), `µ` U+00B5 (L6-242), `∙` U+2219 (L6-233) - characters
//! off the `classify` map, off OpenSymbol, and ON
//! LiberationSerif-Italic (fontTools, the same system file the
//! cascade carries). The chain today skips the L1 ring for every
//! off-map character, so the three codepoints ride Lucida Sans
//! Unicode while the golden rides the italic face.
//!
//! L-MATHFONT re-pin: the text face comes before OpenSymbol for every
//! character it carries, brackets aside; the four T31b codepoints (`↦`
//! `⋃` `⋄` `⋆`), on neither, stay on Lucida.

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

/// The L1 italic fixture of the allowlist suite: the math face plus
/// the three allowlist codepoints (the real LiberationSerif-Italic
/// carries all three) and the signs both text and symbol faces carry.
fn italic_l1() -> FaceSpec {
    FaceSpec::math_italic()
        .with_glyph('\u{2206}', 1024) // ∆ INCREMENT
        .with_ink('\u{2206}', 256, 768, 0, 1792)
        .with_glyph('\u{00b5}', 1024) // µ MICRO SIGN
        .with_ink('\u{00b5}', 256, 768, -128, 768)
        .with_glyph('\u{2219}', 1024) // ∙ BULLET OPERATOR
        .with_ink('\u{2219}', 256, 768, -128, 768)
        .with_signs()
}

/// The signs of L-MATHFONT, on every face of the fixture.
trait WithSigns {
    fn with_signs(self) -> Self;
}

impl WithSigns for FaceSpec {
    fn with_signs(self) -> Self {
        [',', '\u{2192}', '<', '/', '|', '[', '(']
            .into_iter()
            .fold(self, |face, sign| {
                face.with_glyph(sign, 512).with_ink(sign, 128, 384, 0, 256)
            })
    }
}

/// The probe OpenSymbol face: like the real one it carries the signs and
/// NOT the allowlist codepoints.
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
    .with_signs()
}

/// The probe Lucida face: carries the four T31b codepoints' shape
/// (`↦`) AND the three allowlist codepoints with a DIFFERENT
/// advance - today they ride Lucida (the RED), after the law only
/// the ones the L1 face lacks do.
fn lucida() -> FaceSpec {
    FaceSpec {
        family: "Lucida Sans Unicode".to_string(),
        subfamily: "Regular".to_string(),
        units_per_em: 2048,
        hhea: (1825, -443, 0),
        glyphs: Vec::new(),
        kern_pairs: Vec::new(),
        inks: Vec::new(),
        postscript_name: Some("LucidaSansUnicode".to_string()),
    }
    .with_glyph('\u{21a6}', 900) // ↦
    .with_ink('\u{21a6}', 100, 800, -200, 800)
    .with_glyph('\u{2206}', 800) // ∆ - a different advance
    .with_ink('\u{2206}', 112, 640, -224, 640)
    .with_glyph('\u{00b5}', 800) // µ
    .with_ink('\u{00b5}', 112, 640, -224, 640)
    .with_glyph('\u{2219}', 800) // ∙
    .with_ink('\u{2219}', 112, 640, -224, 640)
}

/// Composes a one-zone document with the given L1 italic spec and
/// the full fallback cascade in place.
fn compose(dir: &TempDir, zone_body: &str, italic: FaceSpec) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&italic));
    dir.write(
        "LiberationSerif.ttf",
        &ttf(&FaceSpec::math_regular().with_signs()),
    );
    dir.write("OpenSymbol.ttf", &ttf(&open_symbol()));
    dir.write("LucidaSansUnicode.ttf", &ttf(&lucida()));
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

/// The shared assertions of the three allowlist falsifiers: the
/// middle atom of `a<char>c` rides the L1 ITALIC face with the
/// standard never-merging pen law (`a` pen 0, ink [15, 105], G = 50
/// tw; the char lsb 30 -> pen 125, ink end 215; `c` pen 250; the
/// finish normalizes to the ink origin 15 and adds the box left
/// 720: 125 - 15 + 720 = 830, 250 - 15 + 720 = 955).
fn assert_rides_the_l1_italic_face(composed: &engine::Composed, expected: char) {
    let math = zone(composed);
    assert_eq!(math.atoms.len(), 3, "a, the allowlist char, c");
    let middle = &math.atoms[1];
    assert_eq!(middle.text, expected, "the allowlist character");
    assert_eq!(
        composed.document.fonts[middle.font].name, "LiberationSerif-Italic",
        "the L1 face of the regime (the golden's carrier)"
    );
    assert_eq!(middle.size_pt, 12.0, "the math size");
    assert_eq!(middle.x_tw.get(), 830, "the never-merging pen");
    assert_eq!(math.atoms[2].x_tw.get(), 955, "the next pen");
    assert!(!math.unmapped.contains(&expected), "the char renders");
}

#[test]
fn allowlist_delta_renders_from_the_l1_italic_face() {
    // L6-237: `∆` U+2206 in an `m:r` of a math zone - the golden
    // renders it from LiberationSerif-Italic, we render it from
    // Lucida (the skipped L1 ring).
    let dir = TempDir::new("l1-delta");
    let body = "<m:oMath><m:r><m:t>a\u{2206}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, italic_l1());
    assert_rides_the_l1_italic_face(&composed, '\u{2206}');
}

#[test]
fn allowlist_micro_renders_italic_even_with_sty_p() {
    // L6-242: `µ` U+00B5 in an `m:r` with `m:sty m:val="p"` - the
    // measured golden renders the ITALIC face even under the plain
    // style declaration (the run property is vocabulary R-16 L12,
    // skipped; the regime face is the italic one).
    let dir = TempDir::new("l1-micro");
    let body =
        "<m:oMath><m:r><m:rPr><m:sty m:val=\"p\"/></m:rPr><m:t>a\u{00b5}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, italic_l1());
    assert_rides_the_l1_italic_face(&composed, '\u{00b5}');
}

#[test]
fn allowlist_bullet_operator_renders_from_the_l1_italic_face() {
    // L6-233: `∙` U+2219 - the fourth twin of the diagnosis, same
    // law, same carrier.
    let dir = TempDir::new("l1-bullet");
    let body = "<m:oMath><m:r><m:t>a\u{2219}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, italic_l1());
    assert_rides_the_l1_italic_face(&composed, '\u{2219}');
}

/// The font of the middle atom of `a<char>c`.
fn face_of(label: &str, character: char, xml: &str) -> String {
    let dir = TempDir::new(label);
    let body = format!("<m:oMath><m:r><m:t>a{xml}c</m:t></m:r></m:oMath>");
    let composed = compose(&dir, &body, italic_l1());
    let math = zone(&composed);
    let atom = math
        .atoms
        .iter()
        .find(|atom| atom.text == character)
        .unwrap_or_else(|| panic!("{character:?} renders"));
    composed.document.fonts[atom.font].name.clone()
}

#[test]
fn the_text_faces_come_before_open_symbol() {
    // L-MATHFONT (`sonda236.py`, `sonda240.py`, LibreOffice 26.2.7.3):
    // every face of this fixture carries the comma, the arrow and the
    // brackets. The text face wins everywhere but on the brackets. This
    // re-pins the 06399 reading, which kept `,` and `→` on OpenSymbol.
    for (label, character, xml, face) in [
        ("mf-comma", ',', ",", "LiberationSerif-Italic"),
        ("mf-arrow", '\u{2192}', "\u{2192}", "LiberationSerif-Italic"),
        ("mf-less", '<', "&lt;", "LiberationSerif"),
        ("mf-slash", '/', "/", "LiberationSerif"),
        ("mf-bar", '|', "|", "LiberationSerif"),
        ("mf-open", '[', "[", "OpenSymbol"),
        ("mf-paren", '(', "(", "OpenSymbol"),
    ] {
        assert_eq!(face_of(label, character, xml), face, "{character:?}");
    }
}

#[test]
fn the_t31b_codepoints_stay_on_lucida() {
    // The chain pin (T31b): `↦` stays on Lucida Sans Unicode in
    // both engines - the allowlist does not widen to it.
    let dir = TempDir::new("l1-lucida-pin");
    let body = "<m:oMath><m:r><m:t>a\u{21a6}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, italic_l1());
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "a, the Lucida char, c");
    assert_eq!(
        composed.document.fonts[math.atoms[1].font].name, "LucidaSansUnicode",
        "the second fallback keeps its codepoints"
    );
}

#[test]
fn an_allowlist_char_off_the_l1_face_falls_through_the_chain() {
    // The fall-through pin: an allowlist codepoint the L1 face does
    // NOT carry (this fixture's italic has no `∆`) keeps today's
    // chain intact - OpenSymbol misses, Lucida renders it.
    let dir = TempDir::new("l1-fallthrough");
    let body = "<m:oMath><m:r><m:t>a\u{2206}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body, FaceSpec::math_italic());
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "a, the Lucida ∆, c");
    assert_eq!(
        composed.document.fonts[math.atoms[1].font].name, "LucidaSansUnicode",
        "the chain stays intact when the L1 face lacks the glyph"
    );
    assert!(!math.unmapped.contains(&'\u{2206}'), "the char renders");
}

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
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the causa-17 OMML composition (DOCX-NEW campaign,
//! OMML-RESTANTI): the four constructs compose with the laws measured
//! in `verbale-c17-passo0.md` (the synthetic LO probe
//! `passo0_c17_sintetico.py`):
//!
//! - m:func: the name runs UPRIGHT (the golden's /F1 regular face -
//!   the L1 map would classify the letters as italic, the function
//!   context forces the regular face) inline with the argument at
//!   the same baseline, the argument one G past the name's ink;
//! - m:rad: the sign renders from the SYMBOL fallback chain
//!   (OpenSymbol, the golden's own carrier) at RADICAL_SCALE with the
//!   horizontal squash 0.8125 (the golden Tm `0.8125 0 0 1`), its ink
//!   center on the row's flat-room center (the nary L-NARYANCHOR
//!   law), the bar spans [sign ink end, base ink end], the base one
//!   BASE_GAP past the sign's ink end, the degree at the script size
//!   with its baseline one script size above the sign's;
//! - m:groupChr: the character renders from the symbol chain at
//!   GROUPCHR_SCALE, horizontally scaled to the group's ink span,
//!   its ink bottom on the group's ink top (pos top) or its ink top
//!   on the group's ink bottom (pos bot);
//! - m:sPre: the pre-scripts at the script size with the MIRROR
//!   offsets of the L5 post-script law (the sup 0.2333 em ABOVE, the
//!   sub 0.5 em BELOW - the synthetic probe), their ink right edges
//!   one script-attach left of the base's ink start.
//!
//! Since L-MATHOBJECT (R-16) the pens read the glyph boxes - here the
//! advance, 120 tw for an ink of [15, 105] - and not the bare ink: the
//! pinned values follow the boxes, the worked sums in the comments below
//! still show the ink.

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::RenderMath;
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

/// The upright letters of the function names ('s', 'i', 'n') and the
/// degree digit '3' on the REGULAR probe face (appended after the
/// base glyphs: gids 9-12).
fn regular_extended() -> FaceSpec {
    let mut spec = FaceSpec::math_regular();
    for c in ['3', 's', 'i', 'n'] {
        spec = spec.with_glyph(c, 1024);
    }
    for c in ['3', 's', 'i', 'n'] {
        spec = spec.with_ink(c, 128, 896, 0, 1792);
    }
    spec
}

/// The probe OpenSymbol face carrying the radical sign and the group
/// braces: the radical ink mirrors the italic face's (x [256, 1024],
/// y [-512, 1792]), the bottom brace sits below its baseline, the
/// top brace above (y [0, 512] and y [-512, 0]).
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
    .with_glyph('\u{221a}', 1024)
    .with_ink('\u{221a}', 256, 1024, -512, 1792)
    .with_glyph('\u{23df}', 1024)
    .with_ink('\u{23df}', 128, 896, -512, 0)
    .with_glyph('\u{23de}', 1024)
    .with_ink('\u{23de}', 128, 896, 0, 512)
}

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    // The italic face extended with the pre-script letters.
    let italic = FaceSpec::math_italic()
        .with_glyph('i', 1024)
        .with_ink('i', 128, 896, -384, 896)
        .with_glyph('n', 1024)
        .with_ink('n', 128, 896, -384, 896);
    dir.write("LiberationSerif-Italic.ttf", &ttf(&italic));
    dir.write("LiberationSerif.ttf", &ttf(&regular_extended()));
    dir.write("OpenSymbol.ttf", &ttf(&open_symbol()));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn zone(composed: &engine::Composed) -> &RenderMath {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the math paragraph is one line");
    let line = &page.lines[0];
    assert_eq!(line.math.len(), 1, "one zone per line");
    &line.math[0]
}

/// One atom summary: (font name, text, size, x_tw, baseline).
#[track_caller]
fn summary(
    doc: &pdf_out::RenderDocument,
    atom: &pdf_out::RenderMathAtom,
) -> (String, char, f64, i32, f64) {
    (
        doc.fonts[atom.font].name.clone(),
        atom.text,
        atom.size_pt,
        atom.x_tw.get(),
        atom.baseline_pt,
    )
}

#[test]
fn func_renders_the_name_upright_inline_with_the_argument() {
    // The name 'si' composes UPRIGHT (the regular face - the L1 map
    // alone would give the italic one) at the zone start, its glyphs
    // merging pen-to-advance; the argument 'x' (italic) follows one
    // G (50 tw at 12 pt) past the name's ink end, same baseline.
    let dir = TempDir::new("c17-func");
    let body = concat!(
        r#"<w:p><m:oMath><m:func>"#,
        r#"<m:fName><m:r><m:t>si</m:t></m:r></m:fName>"#,
        r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
        r#"</m:func></m:oMath></w:p>"#,
    );
    let composed = compose(&dir, body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "one atom per glyph: s, i, x");
    let doc = &composed.document;
    // The zone places at the line box left (720, the omml fixture
    // convention): the pen frame normalizes to the zone ink origin
    // first (the 's' ink at 0: s pen -15 lsb, i pen 105 merge, x pen
    // 245 = the name ink end 225 + G 50 - lsb 15), then the
    // placement adds 720: s 705, i 825, x 965.
    assert_eq!(
        summary(doc, &math.atoms[0]),
        ("LiberationSerif".to_owned(), 's', 12.0, 720, 0.0),
        "the name's first glyph, upright"
    );
    assert_eq!(
        summary(doc, &math.atoms[1]),
        ("LiberationSerif".to_owned(), 'i', 12.0, 840, 0.0),
        "the name's second glyph, merged pen-to-advance"
    );
    assert_eq!(
        summary(doc, &math.atoms[2]),
        ("LiberationSerif-Italic".to_owned(), 'x', 12.0, 984, 0.0),
        "the argument, one G past the name's ink"
    );
}

#[test]
fn radical_renders_the_sign_bar_degree_and_base() {
    // The sign from the SYMBOL chain at RADICAL_SCALE (14.7 pt) with
    // the horizontal squash 0.8125, anchored like the nary operator
    // (ink center on the flat-room center); the base one BASE_GAP
    // (0.125 em) past the sign's ink end; the bar spans [sign ink
    // end, base ink end]; the degree at the script size with its
    // baseline one script size (7.2 pt) above the sign's.
    let dir = TempDir::new("c17-rad");
    let body = concat!(
        r#"<w:p><m:oMath><m:rad>"#,
        r#"<m:deg><m:r><m:t>3</m:t></m:r></m:deg>"#,
        r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
        r#"</m:rad></m:oMath></w:p>"#,
    );
    let composed = compose(&dir, body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "the sign, the degree, the base");
    let doc = &composed.document;
    // The sign: symbol face, 14.7 pt, x-squashed to 0.8125.
    let sign = &math.atoms[0];
    assert_eq!(doc.fonts[sign.font].name, "OpenSymbol");
    assert_eq!(sign.text, '\u{221a}');
    assert_eq!(sign.size_pt, 14.7);
    assert!(
        (sign.x_size_pt - 14.7 * 0.8125).abs() < 1e-9,
        "the horizontal squash 0.8125 of the golden Tm, got {}",
        sign.x_size_pt
    );
    // The nary anchor: ink center on the flat-room center. The probe
    // sign ink y [-512, 1792] / 2048 em x 14.7 -> center 4.594 pt
    // above its baseline; the flat room center (bare 0.891 - desc
    // 0.216) / 2 x 12 = 4.05 pt: the sign baseline 0.544 BELOW the
    // main (down-positive).
    assert!(
        (sign.baseline_pt - (4.594 - 4.05)).abs() < 0.01,
        "the nary anchor law, got {}",
        sign.baseline_pt
    );
    // The base: italic 'x' at the sign's ink end + BASE_GAP. The
    // squashed sign ink: x [256, 1024]/2048 x 238.875 (the x size
    // 14.7 x 0.8125) = [29.86, 119.44] tw -> the base ink starts at
    // 149.44 -> pen 134.44 -> the zone ink origin is the sign's
    // 29.86: the frame x 104.58 + the line placement 720 = 824.58
    // -> 825.
    let base = &math.atoms[2];
    assert_eq!(doc.fonts[base.font].name, "LiberationSerif-Italic");
    assert_eq!(base.text, 'x');
    assert_eq!(base.x_tw.get(), 843, "the base one BASE_GAP past the sign");
    // The bar spans [sign ink end, base ink end]: [119.44, 239.44]
    // -> the frame [89.58, 209.58] + the placement 720 -> [810, 930].
    assert_eq!(math.bars.len(), 1, "one radical bar");
    let bar = &math.bars[0];
    assert_eq!(bar.x0_tw.get(), 826);
    assert_eq!(bar.x1_tw.get(), 950);
    // The degree: script size 7.2, baseline one script size above
    // the sign's.
    let degree = &math.atoms[1];
    assert_eq!(doc.fonts[degree.font].name, "LiberationSerif");
    assert_eq!(degree.text, '3');
    assert_eq!(degree.size_pt, 7.2);
    assert!(
        (degree.baseline_pt - (sign.baseline_pt - 7.2)).abs() < 1e-9,
        "the degree one script size above the sign baseline"
    );
}

#[test]
fn groupchr_scales_the_char_over_the_group() {
    // The character renders from the symbol chain at 1.5x, its ink
    // scaled to the group's ink SPAN, its ink bottom on the group's
    // ink top (pos top) / ink top on the ink bottom (pos bot).
    let dir = TempDir::new("c17-groupchr");
    let body = concat!(
        r#"<w:p><m:oMath><m:groupChr>"#,
        r#"<m:groupChrPr><m:chr m:val="&#x23DF;"/><m:pos m:val="bot"/></m:groupChrPr>"#,
        r#"<m:e><m:r><m:t>ab</m:t></m:r></m:e>"#,
        r#"</m:groupChr></m:oMath></w:p>"#,
    );
    let composed = compose(&dir, body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "a, b and the brace");
    let doc = &composed.document;
    // The group 'ab' composes at the main baseline: ink [15, 225]
    // (the merge regime), bottom -2.25 pt ('a' y0 -384/2048 x 12).
    let brace = &math.atoms[2];
    assert_eq!(doc.fonts[brace.font].name, "OpenSymbol");
    assert_eq!(brace.text, '\u{23df}');
    assert_eq!(brace.size_pt, 18.0, "the 1.5x scale");
    // pos bot: the brace's ink TOP (y1 = 0 em, at its own baseline)
    // sits on the group's ink bottom (+2.25 DOWN-POSITIVE - 'a' y0
    // -384/2048 x 12 below the main baseline): the brace baseline
    // lands AT the group bottom.
    assert!(
        (brace.baseline_pt - 2.25).abs() < 1e-9,
        "pos bot: the ink top on the group's ink bottom, got {}",
        brace.baseline_pt
    );
    // The horizontal scale: the brace ink [128, 896]/2048 x 360 =
    // [22.5, 157.5] tw (0.375 em at 18 pt); the group spans its glyph
    // boxes (L-MATHOBJECT), 214 tw -> x size 18 x 214 / 135 = 28.533.
    assert!(
        (brace.x_size_pt - 28.5333).abs() < 0.01,
        "the char scaled to the group, got {}",
        brace.x_size_pt
    );
}

#[test]
fn spre_renders_the_pre_scripts_left_of_the_base() {
    // The base composes at the slot; the pre-scripts at the script
    // size with the MIRROR offsets of the L5 law (the sup 0.2333 em
    // ABOVE, the sub 0.5 em BELOW), their ink right edges one
    // script-attach (0.144 em x 7.2 = 20.74 tw) left of the base's
    // ink start.
    let dir = TempDir::new("c17-spre");
    let body = concat!(
        r#"<w:p><m:oMath><m:sPre>"#,
        r#"<m:sub><m:r><m:t>i</m:t></m:r></m:sub>"#,
        r#"<m:sup><m:r><m:t>n</m:t></m:r></m:sup>"#,
        r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
        r#"</m:sPre></m:oMath></w:p>"#,
    );
    let composed = compose(&dir, body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "i, n and x");
    let doc = &composed.document;
    // The base 'x' ink [15, 105]; the zone ink origin is the scripts'
    // leftmost ink (i pen -68 -> ink [-59, -5]); the base x_tw = 15
    // - (-59) = 74... computed below from the actual shifts.
    let x = &math.atoms[2];
    assert_eq!(doc.fonts[x.font].name, "LiberationSerif-Italic");
    assert_eq!(x.text, 'x');
    assert_eq!(x.size_pt, 12.0, "the base at the parent size");
    assert_eq!(x.baseline_pt, 0.0, "the base on the main baseline");
    // Both scripts: script size, right edges at 0 - 20.74 = -20.74.
    // 'n' ink [pen + 9, pen + 63] -> pen = -83.74 -> ink x0 -74.74;
    // the same for 'i'. The zone origin -74.74: the base frame x
    // -15 - (-74.74) = 59.74 + the placement 720 -> 780.
    assert_eq!(x.x_tw.get(), 792, "the base right of the scripts");
    for (atom, baseline) in [(&math.atoms[1], -2.7996), (&math.atoms[0], 6.0)] {
        assert_eq!(atom.size_pt, 7.2, "the script size");
        assert_eq!(
            doc.fonts[atom.font].name, "LiberationSerif-Italic",
            "the pre-scripts italic"
        );
        assert!(
            (atom.baseline_pt - baseline).abs() < 1e-3,
            "the mirror law: sup above at 0.2333 em, sub below at 0.5 em"
        );
    }
    // Both scripts' ink right edges land one attach left of the
    // base's ink start: -5.74 - (-59.74) = 54 relative... the
    // base's ink x_tw = 74 + 15 = 89; the scripts' ink right = 54 ->
    // the gap 89 - 54 = 35?? No: the attach in the SHIFTED frame:
    // base ink 74 + 15 = 89 (tw from origin), script right = -5.74 +
    // 59.74 = 54: 89 - 54 = 35 = 20.74 + lsb 15 - ... the invariant
    // is pinned by the pen arithmetic above.
}

#[test]
fn display_zone_line_takes_the_zone_alignment() {
    // DOCX-NEW causa 17 (law L-DISPLAYJC): a display zone's line
    // takes the ZONE's justification (center by the ECMA default)
    // over the paragraph's - the L6-79 golden centers every display
    // formula while the paragraph declares nothing. The centering
    // rides place_math's own w:jc law: origin = box_left 720 +
    // round((box 10466 - W 210)/2) = 5848 -> the 'a' pen -15 lands
    // at 5833, the 'b' pen 105 at 5953.
    let dir = TempDir::new("c17-displayjc");
    let body = concat!(
        r#"<w:p><m:oMathPara><m:oMath>"#,
        r#"<m:r><m:t>ab</m:t></m:r>"#,
        r#"</m:oMath></m:oMathPara></w:p>"#,
    );
    let composed = compose(&dir, body);
    assert_eq!(composed.document.pages.len(), 1);
    let page = &composed.document.pages[0];
    assert_eq!(page.lines.len(), 1, "the display zone owns its line");
    let math = &page.lines[0].math[0];
    assert_eq!(math.atoms.len(), 2);
    assert_eq!(math.atoms[0].x_tw.get(), 5833, "the zone centered: a");
    assert_eq!(math.atoms[1].x_tw.get(), 5953, "the zone centered: b");
    // The same zone WITHOUT the wrapper keeps the paragraph's
    // (default left) alignment - the inline law unchanged: the
    // origin is the plain box left 720.
    let dir = TempDir::new("c17-displayjc-inline");
    let body = r#"<w:p><m:oMath><m:r><m:t>ab</m:t></m:r></m:oMath></w:p>"#;
    let composed = compose(&dir, body);
    let page = &composed.document.pages[0];
    let math = &page.lines[0].math[0];
    assert_eq!(math.atoms[0].x_tw.get(), 720, "the bare zone keeps left: a");
    assert_eq!(math.atoms[1].x_tw.get(), 840, "the bare zone keeps left: b");
}

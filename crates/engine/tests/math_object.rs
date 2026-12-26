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

//! L1 tests of the formula as a line object (R-16, L-MATHOBJECT and
//! L-MATHSEAT, measured on `sonda241.py` and `sonda242.py`): how wide the
//! object is, and where it sits on a line of text.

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

/// Composes one paragraph whose text and mark are `half_points` tall.
fn compose(name: &str, half_points: u32, content: &str) -> engine::Composed {
    let dir = TempDir::new(name);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    dir.write("OpenSymbol.ttf", &ttf(&open_symbol()));
    let size = format!(r#"<w:rPr><w:sz w:val="{half_points}"/></w:rPr>"#);
    let content = content.replace("<w:r>", &format!("<w:r>{size}"));
    let body = format!("<w:p><w:pPr>{size}</w:pPr>{content}</w:p>");
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The single line of the single page.
#[track_caller]
fn line(composed: &engine::Composed) -> &pdf_out::RenderLine {
    assert_eq!(composed.document.pages.len(), 1, "one page");
    assert_eq!(composed.document.pages[0].lines.len(), 1, "one line");
    &composed.document.pages[0].lines[0]
}

const ZONE: &str = "<m:oMath><m:r><m:t>a</m:t></m:r></m:oMath>";
const TEXT: &str = "<w:r><w:t>x</w:t></w:r>";

/// The object of a one-row zone: the bare hhea box of the math face at 12 pt
/// and a twentieth of a point on each side.
const ASCENT: f64 = 1825.0 / 2048.0 * 12.0 + 0.05;
const DESCENT: f64 = 443.0 / 2048.0 * 12.0 + 0.05;

/// How far below the text baseline the formula sits when its object is
/// centred on the box of a Probe line (0.8 em over 0.2 em) of `size`.
#[track_caller]
fn drop(size: f64) -> f64 {
    ASCENT - (ASCENT + DESCENT) / 2.0 - 0.3 * size
}

#[test]
fn the_object_is_as_wide_as_its_glyph_boxes() {
    // `a` advances 0.5 em with its ink on 0.0625..0.4375: grown by the
    // 0.054 em border the ink stays inside the advance, so the object is
    // the advance, 6 pt.
    let composed = compose("mo-width", 20, &format!("{TEXT}{ZONE}{TEXT}"));
    let math = &line(&composed).math[0];
    assert_eq!(math.graft.as_ref().expect("on the text line").width_tw, 120);
    assert_eq!(math.atoms[0].x_tw.get(), 720 + 100 + 2, "the pen opens it");
}

#[test]
fn a_formula_is_centred_on_the_line_of_text() {
    for (name, half_points) in [("mo-small", 16), ("mo-large", 40)] {
        let size = f64::from(half_points) / 2.0;
        for content in [format!("{TEXT}{ZONE}"), format!("{ZONE}{TEXT}")] {
            let composed = compose(name, half_points, &content);
            let line = line(&composed);
            let offset = line.math[0].atoms[0].baseline_pt;
            assert!((offset - drop(size)).abs() < 1e-6, "{size} pt: {offset}");
            let ascent = (ASCENT - drop(size)).max(0.8 * size);
            assert_eq!(
                line.baseline_tw.get(),
                720 + (ascent * 20.0).round() as i32,
                "{size} pt"
            );
        }
    }
}

#[test]
fn a_formula_alone_ignores_the_paragraph_mark() {
    let composed = compose("mo-alone", 40, ZONE);
    let line = line(&composed);
    assert_eq!(line.math[0].atoms[0].baseline_pt, 0.0);
    assert_eq!(line.baseline_tw.get(), 720 + (ASCENT * 20.0).round() as i32);
}

#[test]
fn a_symbol_the_italic_face_lacks_leans() {
    // `∈` comes from OpenSymbol, leaning like a simulated italic, and its
    // box follows the leaning outline: ink 128..896 by -256..896 over 2048.
    let zone = "<m:oMath><m:r><m:t>\u{2208}</m:t></m:r></m:oMath>";
    let composed = compose("mo-lean", 20, &format!("{TEXT}{zone}{TEXT}"));
    let math = &line(&composed).math[0];
    assert!(math.atoms[0].slanted);
    let border: f64 = (5.0 / 24.0 - 0.1) / 2.0;
    let left = (128.0 - 0.3463 * 256.0) / 2048.0 - border;
    let right = (896.0 + 0.3463 * 896.0) / 2048.0 + border;
    let width = ((right - left.min(0.0)) * 240.0).round() as i32;
    assert_eq!(
        math.graft.as_ref().expect("on the text line").width_tw,
        width
    );
}

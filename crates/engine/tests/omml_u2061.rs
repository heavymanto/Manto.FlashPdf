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

//! L1 tests of the function-application law L-U2061 (G3 math laws,
//! verbale `TMP\g3\diag-math\verbale.md` legge 5): the U+2061
//! characters of the source `m:t` (pandoc inserts them after the
//! function names - 'Pr', 'ln', 'log', 8 sites on L6-239 and 1 on
//! L6-238) stay in the math text channel, rendering as a zero-width
//! glyph with ToUnicode U+2061. LibreOffice does NOT generate the
//! character composing `m:func` (the p4 probe) - every ⁡ of the
//! golden comes from the source; the old engine dropped it (no face
//! carries the codepoint, the honest transparent gap).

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

/// Composes a one-zone document with the math faces.
fn compose(dir: &TempDir, zone_body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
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
fn function_application_renders_zero_width() {
    // The p4 probe shape: 'log⁡(2)' keeps the ⁡ between the function
    // name and its argument. The atom carries the codepoint (the
    // ToUnicode voice of the channel) at glyph 0 - the empty
    // `.notdef` every face carries - with a zero advance.
    let dir = TempDir::new("u2061");
    let body = "<m:oMath><m:r><m:t>a\u{2061}c</m:t></m:r></m:oMath>";
    let composed = compose(&dir, body);
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 3, "a, the U+2061, c");
    let middle = &math.atoms[1];
    assert_eq!(middle.text, '\u{2061}', "the function application");
    assert_eq!(middle.glyph, 0, "the empty .notdef glyph");
    assert_eq!(middle.size_pt, 12.0, "the math size");
    // The letters keep their face (the italic L1).
    assert_eq!(
        composed.document.fonts[middle.font].name, "LiberationSerif-Italic",
        "the zero-width atom rides the letter face (the golden's own carrier)"
    );
}

#[test]
fn function_application_is_transparent_to_the_pen() {
    // The zero-width law: the character moves NO ink - the following
    // glyph places exactly where it would without the ⁡ (the golden
    // keeps 'log' and '(' at the same pens with and without the
    // source character), and the merge regime of the surrounding
    // letters survives it.
    let plain = TempDir::new("u2061-pen-plain");
    let composed = compose(&plain, "<m:oMath><m:r><m:t>ac</m:t></m:r></m:oMath>");
    let math = zone(&composed);
    assert_eq!(math.atoms.len(), 2, "the control has no extra atom");
    let control_c = math.atoms[1].x_tw.get();

    let with_application = TempDir::new("u2061-pen-mark");
    let composed = compose(
        &with_application,
        "<m:oMath><m:r><m:t>a\u{2061}c</m:t></m:r></m:oMath>",
    );
    let math = zone(&composed);
    assert_eq!(
        math.atoms[2].x_tw.get(),
        control_c,
        "the trailing letter keeps its merged pen"
    );
    // The zero-width atom sits at the merged continuation position
    // (the pen after `a`: the advance 120 tw local, normalized to
    // the ink origin 15 and the display box left 720 -> 825).
    assert_eq!(math.atoms[1].x_tw.get(), 825, "the mark pen");
}

#[test]
fn function_application_carries_its_tounicode_voice() {
    // The render contract: the glyph-0 atom lands in its font's
    // ToUnicode map as U+2061 with a zero /W width - the channel
    // voice the golden's own PDF carries (the F2 gid-1 empty glyph
    // of the p4 probe).
    let dir = TempDir::new("u2061-voice");
    let composed = compose(&dir, "<m:oMath><m:r><m:t>a\u{2061}c</m:t></m:r></m:oMath>");
    let math = zone(&composed);
    let font = &composed.document.fonts[math.atoms[1].font];
    assert_eq!(
        font.to_unicode.get(&0),
        Some(&"\u{2061}".to_string()),
        "the ToUnicode voice of the zero-width glyph"
    );
    assert_eq!(
        font.widths.get(&0),
        Some(&0),
        "the zero width of the function application"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3b (G3, `TMP\g3\verbale-c3b-passo0.md`): multiple VML
//! textboxes anchored in the SAME host paragraph render their OWN
//! text. The L5-198 carrier keeps all 66 shapes in one paragraph:
//! the assembly matched the composed lines by
//! `(paragraph_index, section_index)`, so every textbox took the
//! FIRST one's lines - its text duplicated ~45 times on the page
//! while the other 65 textboxes' text ('Adults' and the whole
//! form) disappeared.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// One VML pict shape: absolute, at the given left offset, with
/// the given text.
fn pict(left_pt: i32, text: &str) -> String {
    format!(
        concat!(
            r##"<w:r><w:pict>"##,
            r##"<v:shapetype id="_x0000_t202" coordsize="21600,21600" o:spt="202" path="m,l,21600r21600,l21600,xe">"#,
            r##"<v:stroke joinstyle="miter"/><v:path gradientshapeok="t" o:connecttype="rect"/></v:shapetype>"##,
            r##"<v:shape id="tbx" type="#_x0000_t202" style="position:absolute;margin-left:{left}pt;margin-top:0;width:120pt;height:30pt;z-index:10;mso-position-horizontal-relative:text" stroked="f">"#,
            r##"<v:textbox inset="0,0,0,0"><w:txbxContent>"##,
            r##"<w:p><w:r><w:t>{text}</w:t></w:r></w:p>"##,
            r##"</w:txbxContent></v:textbox></v:shape></w:pict></w:r>"##
        ),
        left = left_pt,
        text = text,
    )
}

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS
    )
}

/// The composed document over a single host paragraph carrying
/// the given pict shapes.
fn compose_picts(tag: &str, picts: &[String]) -> engine::Composed {
    let dir = TempDir::new(tag);
    write_probe_font(&dir);
    let body = format!(r#"<w:p>{}</w:p>"#, picts.concat());
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles());
    let docx = dir.write("picts.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The text of one rendered textbox, through the merged font's
/// ToUnicode map (the text channel).
fn textbox_text(composed: &engine::Composed, page: usize, textbox: usize) -> String {
    let tb = &composed.document.pages[page].textboxes[textbox];
    let fonts = &composed.document.fonts;
    let mut out = String::new();
    for line in &tb.lines {
        for run in &line.runs {
            for glyph in &run.glyphs {
                out.push_str(
                    &fonts[run.font]
                        .to_unicode
                        .get(&glyph.id)
                        .cloned()
                        .unwrap_or_default(),
                );
            }
        }
    }
    out
}

#[test]
fn two_textboxes_in_one_paragraph_render_their_own_text() {
    // The L5-198 shape: every pict of the form lives in ONE host
    // paragraph. Each textbox keeps its own composed lines - the
    // first's text never leaks into the second.
    let composed = compose_picts(
        "c3b-two-textboxes",
        &[pict(0, "prima etichetta"), pict(100, "seconda etichetta")],
    );
    assert_eq!(
        composed.document.pages[0].textboxes.len(),
        2,
        "both textboxes reach the render document"
    );
    let first = textbox_text(&composed, 0, 0);
    let second = textbox_text(&composed, 0, 1);
    assert!(
        first.contains("prima") && !first.contains("seconda"),
        "the first textbox carries its own text: {first:?}"
    );
    assert!(
        second.contains("seconda") && !second.contains("prima"),
        "the second textbox carries its own text (the L5-198 duplication): {second:?}"
    );
}

#[test]
fn three_textboxes_never_duplicate_the_first() {
    // The scaled shape: N shapes in one paragraph, each text once.
    let composed = compose_picts(
        "c3b-three-textboxes",
        &[pict(0, "uno"), pict(40, "due"), pict(80, "tre")],
    );
    assert_eq!(composed.document.pages[0].textboxes.len(), 3);
    let texts: Vec<String> = (0..3)
        .map(|index| textbox_text(&composed, 0, index))
        .collect();
    let joined = texts.concat();
    assert_eq!(
        joined.matches("uno").count(),
        1,
        "no duplication: {texts:?}"
    );
    assert_eq!(
        joined.matches("due").count(),
        1,
        "no duplication: {texts:?}"
    );
    assert_eq!(
        joined.matches("tre").count(),
        1,
        "no duplication: {texts:?}"
    );
}

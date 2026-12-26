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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-ZEROINK, corrected by L-INNERSPACE (R-03, `sonda219.py`,
//! `sonda220.py`): a run made of spaces only draws its spaces, its
//! underline and its highlight when text follows on the line, in the
//! face it resolves. At the end of a line it places nothing and its
//! face never joins the page resources (L4-125, L5-197, L1-009).
//!
//! Fixture: docDefaults give the Ghost face at 11 pt while the letter
//! runs request Probe, so the spaces-only run resolves Ghost.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The shared run properties of the probe face at 11 pt.
const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// The fixture styles: docDefaults give the default run the GHOST
/// face at 11 pt and zero the paragraph spacing - a run without
/// rPr resolves Ghost, the shape of the real drivers (body Arial,
/// theme-minor Calibri on the lone spaces).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Ghost" w:hAnsi="Ghost"/>"#,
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

/// A letter run in the Probe face.
fn word(text: &str) -> String {
    format!(r#"<w:r>{RPR}<w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// A spaces-only run in the docDefaults face.
fn spaces(properties: &str) -> String {
    format!(r#"<w:r><w:rPr>{properties}</w:rPr><w:t xml:space="preserve"> </w:t></w:r>"#)
}

/// Composes one paragraph: the probe face plus its Ghost twin (same
/// glyphs, different name table) in the hermetic store.
fn compose(runs: &str) -> engine::Composed {
    let dir = TempDir::new("l-zeroink");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write(
        "Ghost.ttf",
        &ttf(&FaceSpec {
            family: "Ghost".to_string(),
            ..FaceSpec::probe()
        }),
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&format!("<w:p>{runs}</w:p>"))
        .with_styles(&styles());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(composed.decision, FallbackDecision::Convert);
    composed
}

/// The font name of every space placed on the page.
fn placed_spaces(composed: &engine::Composed) -> Vec<String> {
    let document = &composed.document;
    document.pages[0]
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .flat_map(|run| {
            let font = &document.fonts[run.font];
            run.glyphs
                .iter()
                .filter(|glyph| font.to_unicode.get(&glyph.id).map(String::as_str) == Some(" "))
                .map(|_| font.name.clone())
        })
        .collect()
}

fn font_names(composed: &engine::Composed) -> Vec<&str> {
    let fonts = &composed.document.fonts;
    fonts.iter().map(|font| font.name.as_str()).collect()
}

#[test]
fn a_spaces_only_run_between_words_draws_its_space() {
    let composed = compose(&format!("{}{}{}", word("hello"), spaces(""), word("world")));
    assert_eq!(placed_spaces(&composed), ["Ghost-Regular"]);
    assert_eq!(font_names(&composed).len(), 2);
}

#[test]
fn a_spaces_only_run_opening_the_line_draws_its_space() {
    let composed = compose(&format!("{}{}", spaces(""), word("world")));
    assert_eq!(placed_spaces(&composed), ["Ghost-Regular"]);
}

#[test]
fn an_underlined_space_between_words_keeps_its_line() {
    let properties = r#"<w:u w:val="single"/>"#;
    let composed = compose(&format!(
        "{}{}{}",
        word("hello"),
        spaces(properties),
        word("world")
    ));
    let underlined = composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .filter(|run| run.underline)
        .count();
    assert_eq!(underlined, 1);
}

#[test]
fn a_spaces_only_run_closing_the_line_registers_no_font() {
    for runs in [
        format!("{}{}", word("hello"), spaces("")),
        format!("{}{}{}", word("hello"), spaces(""), spaces("<w:b/>")),
    ] {
        let composed = compose(&runs);
        assert_eq!(placed_spaces(&composed), Vec::<String>::new());
        assert_eq!(font_names(&composed), ["Probe-Regular"]);
    }
}

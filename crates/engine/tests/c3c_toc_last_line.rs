// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TOC-LASTLINE (G3, L6-233 TOC, verbale `TMP\docx-new\toc-slot5`):
//! the pre of a RIGHT dot-leader tab that wraps over several lines
//! carries its leader and the PAGEREF post on the pre's LAST line.
//! The real TOC entry `2.1.1.1.1.1 <tab left> Last Possible ...
//! Within Chapters <tab right dots> 8` wraps its title after the
//! left stop: the golden puts `Within Chapters.....8` on the second
//! line, ours put the post on the first one.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const TITLE: &str = "Last Possible Subheading Level Within Chapters Last Possible \
Subheading Level Within Chapters";

fn compose_toc_entry(tag: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    let mut face = FaceSpec::probe();
    for digit in "0123456789.".chars() {
        face = face.with_glyph(digit, 280);
    }
    dir.write("Probe.ttf", &ttf(&face));
    let styles = format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    );
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:tabs>"#,
            r#"<w:tab w:val="left" w:pos="1500"/>"#,
            r#"<w:tab w:val="right" w:leader="dot" w:pos="5000"/>"#,
            r#"</w:tabs></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>1.1</w:t><w:tab/><w:t xml:space="preserve">{}</w:t><w:tab/>"#,
            r#"<w:t>8</w:t></w:r></w:p>"#,
        ),
        TITLE
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn line_texts(composed: &engine::Composed) -> Vec<String> {
    let fonts = &composed.document.fonts;
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| {
            let mut text = String::new();
            for run in &line.runs {
                for glyph in &run.glyphs {
                    text.push_str(
                        &fonts[run.font]
                            .to_unicode
                            .get(&glyph.id)
                            .cloned()
                            .unwrap_or_default(),
                    );
                }
            }
            text
        })
        .filter(|text| !text.is_empty())
        .collect()
}

#[test]
fn the_post_of_a_wrapped_pre_sits_on_the_last_pre_line() {
    let composed = compose_toc_entry("c3c-toc-lastline");
    let lines = line_texts(&composed);
    assert!(
        lines.len() >= 2,
        "the title wraps after the left stop: {lines:?}"
    );
    let last = lines.last().expect("at least one line");
    let first = lines.first().expect("at least one line");
    assert!(
        last.ends_with('8'),
        "the PAGEREF post sits on the LAST pre line: {lines:?}"
    );
    assert!(
        !first.ends_with('8'),
        "the first pre line carries no post: {lines:?}"
    );
}

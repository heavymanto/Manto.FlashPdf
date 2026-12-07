// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, law L-STYLETABS, `TMP\g3\c3c_l4149_probe.py`): the
//! STYLE tab stops drive the paragraph.
//!
//! The measured golden (the real L4-149, the TOC entry shape): the
//! toc style carries `left 440` + `right 9062 leader dot`, the
//! entry declares NO direct tabs - and LibreOffice renders the
//! entry on ONE line, the page number ending at the right stop
//! with the dot leader filling the gap. Our resolution dropped
//! the style tabs entirely (the I-03 extension of 9 Nov 2026 -
//! "only the direct stops survive"), so the tabs fell to the
//! default grid and the entry scrambled (`1. <720> Screening
//! <1440> 2` with the number overlapping the text).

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
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            // The TM1 shape of L4-149: the stops live in the STYLE.
            r#"<w:style w:type="paragraph" w:styleId="TocEntry">"#,
            r#"<w:name w:val="toc 1"/>"#,
            r#"<w:pPr><w:tabs>"#,
            r#"<w:tab w:val="left" w:pos="440"/>"#,
            r#"<w:tab w:val="right" w:leader="dot" w:pos="9062"/>"#,
            r#"</w:tabs></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn run_rpr() -> &'static str {
    concat!(
        r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
    )
}

/// The L4-149 TOC entry: "1." <tab> "Screening manual" <tab> "2",
/// the stops coming from the style alone.
fn compose_entry(tag: &str) -> engine::Composed {
    let dir = TempDir::new(tag);
    let mut face = FaceSpec::probe();
    for digit in "0123456789.".chars() {
        face = face.with_glyph(digit, 500);
    }
    dir.write("Probe.ttf", &ttf(&face));
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="TocEntry"/></w:pPr>"#,
            r#"<w:r>{a}<w:t>1.</w:t></w:r>"#,
            r#"<w:r>{a}<w:tab/><w:t>Screening manual</w:t></w:r>"#,
            r#"<w:r>{a}<w:tab/><w:t>2</w:t></w:r></w:p>"#,
        ),
        a = run_rpr(),
    );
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

/// (text, run origins, glyph right edges) of page 1's lines.
fn line_shapes(composed: &engine::Composed) -> Vec<(String, Vec<i32>, Vec<i32>)> {
    let fonts = &composed.document.fonts;
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| {
            let mut text = String::new();
            let mut origins = Vec::new();
            let mut rights = Vec::new();
            for run in &line.runs {
                origins.push(run.x_tw.get());
                for glyph in &run.glyphs {
                    text.push_str(
                        &fonts[run.font]
                            .to_unicode
                            .get(&glyph.id)
                            .cloned()
                            .unwrap_or_default(),
                    );
                    // The probe face: every glyph advances 500/1000
                    // em at 11 pt = 110 tw.
                    rights.push(run.x_tw.get() + 110);
                }
            }
            (text, origins, rights)
        })
        .collect()
}

#[test]
fn the_style_stops_drive_the_toc_entry_on_one_line() {
    // The L4-149 shape: the entry renders as ONE line, the page
    // number ending at the style's right stop (720 margin + 9062
    // stop = 9782 tw) with the dot leader filling the gap.
    let composed = compose_entry("c3c-styletabs");
    let lines = line_shapes(&composed);
    let non_empty: Vec<_> = lines.iter().filter(|(t, _, _)| !t.is_empty()).collect();
    assert_eq!(
        non_empty.len(),
        1,
        "the toc entry renders on ONE line: {:?}",
        non_empty
            .iter()
            .map(|(t, _, _)| t.clone())
            .collect::<Vec<_>>()
    );
    let (text, _, rights) = &non_empty[0];
    assert!(
        text.contains("...."),
        "the style's dot leader renders: {text:?}"
    );
    let max_right = rights.iter().copied().max().unwrap_or_default();
    assert!(
        (max_right - 9782).abs() <= 110,
        "the page number ends at the style's right stop (9782 tw): \
         max right edge {max_right}"
    );
}

#[test]
fn the_first_tab_lands_at_the_style_left_stop() {
    // The probe `style-only`: the first tab advances the pen to
    // the style's left stop (720 margin + 440 = 1160 tw) - the
    // text after it starts there, not at the default grid's 720.
    let composed = compose_entry("c3c-styletabs-left");
    let lines = line_shapes(&composed);
    let non_empty: Vec<_> = lines.iter().filter(|(t, _, _)| !t.is_empty()).collect();
    assert_eq!(non_empty.len(), 1);
    let (_, origins, _) = &non_empty[0];
    // The runs after the first: "Screening manual" begins at the
    // left stop.
    let screening = origins.iter().copied().filter(|x| *x > 1000).min();
    assert_eq!(
        screening,
        Some(1160),
        "the text after the first tab starts at the style's left stop: {origins:?}"
    );
}

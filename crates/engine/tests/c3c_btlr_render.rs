// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, law L-BTLR, stages 2-3 - the composition and the
//! placement, `TMP\g3\verbale-c3c-l5219.md`): the `btLr` cell
//! renders its text ROTATED.
//!
//! The measured golden (L5-219 p3): LibreOffice renders the
//! header cell's `Relative rate (θ)` on ONE vertical line - the
//! words flowing bottom-to-top at a fixed x (the rotated
//! baseline), one Tm `[0 1 -1 0 e f]` per glyph. The pre-law
//! engine ignored the direction, laid the text horizontally in
//! the 23 pt cell and the emergency cut shredded it one letter
//! per line (the 133 lost matrix words).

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
            r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn rpr() -> &'static str {
    concat!(
        r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
    )
}

/// One two-cell row: a narrow (23.25 pt) `btLr` cell and a wide
/// plain cell (the L5-219 header shape).
fn compose_btlr(tag: &str, direction: Option<&str>) -> engine::Composed {
    let dir = match direction {
        Some(val) => format!(r#"<w:textDirection w:val="{val}"/>"#),
        None => String::new(),
    };
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="465"/><w:gridCol w:w="7535"/></w:tblGrid>"#,
            // The tall row: the merged header shape (2000 tw).
            r#"<w:tr><w:trPr><w:trHeight w:val="2000"/></w:trPr>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="465" w:type="dxa"/>{dir}"#,
            r#"<w:vAlign w:val="bottom"/></w:tcPr>"#,
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/>"#,
            r#"<w:jc w:val="left"/></w:pPr>"#,
            r#"<w:r>{r}<w:t>Relative rate</w:t></w:r></w:p></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="7535" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/>"#,
            r#"<w:jc w:val="left"/></w:pPr>"#,
            r#"<w:r>{r}<w:t>wide cell</w:t></w:r></w:p></w:tc>"#,
            r#"</w:tr></w:tbl>"#,
        ),
        dir = dir,
        r = rpr(),
    );
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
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

/// The rendered lines of page 1: (text, x, baseline).
fn lines(composed: &engine::Composed) -> Vec<(String, i32, i32)> {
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
            (text, line.runs[0].x_tw.get(), line.baseline_tw.get())
        })
        .collect()
}

#[test]
fn the_btlr_cell_composes_one_line_not_per_letter() {
    // Stage 2 (the law): the btLr paragraph breaks against the
    // cell's HEIGHT (a tall merged header), never its 23 pt width -
    // 'Relative rate' stays ONE line (the pre-law engine shredded
    // it one letter per line through the emergency cut).
    let composed = compose_btlr("c3c-btlr-line", Some("btLr"));
    let found = lines(&composed);
    let rel: Vec<_> = found
        .iter()
        .filter(|(t, _, _)| t.contains("Relative"))
        .collect();
    assert_eq!(
        rel.len(),
        1,
        "the btLr text composes ONE line: {:?}",
        found.iter().map(|(t, _, _)| t.clone()).collect::<Vec<_>>()
    );
    assert!(
        rel[0].0.contains("rate"),
        "the whole phrase rides the line: {:?}",
        rel[0].0
    );
}

#[test]
fn the_plain_cell_still_wraps_the_narrow_box() {
    // The control: without the direction the narrow cell keeps
    // the ordinary horizontal wrap (the emergency cut shreds the
    // phrase - the pre-law behavior, pinned as the negative).
    let composed = compose_btlr("c3c-btlr-plain", None);
    let found = lines(&composed);
    let frags: Vec<_> = found
        .iter()
        .filter(|(t, _, _)| !t.contains("wide"))
        .collect();
    assert!(
        frags.len() > 1,
        "the plain narrow cell shreds through the cut (the control): {:?}",
        frags
    );
    assert!(
        frags
            .iter()
            .all(|(t, _, _)| !t.contains("rate") || !t.contains("Relative")),
        "no single line carries the whole phrase"
    );
}

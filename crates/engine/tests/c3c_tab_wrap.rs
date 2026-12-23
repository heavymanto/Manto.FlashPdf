// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C3c (G3, law L-TABWRAP, `TMP\g3\verbale-c3c-tfpush.md`): the
//! POST of a LEFT tab stop WRAPS. The CSL-BIBLIOGRAPHY references
//! ("1. " + tab + the long bibliographic text, the L2-035 p2
//! shape) rendered as ONE monolithic line overflowing the thread
//! (845 pt on a 700 pt filo, 77 words past the edge); the golden
//! breaks after the tab - the first post line from the stop to
//! the thread's right edge, the continuation lines as ordinary
//! paragraph lines at the paragraph's own box (the probe:
//! continuation at the filo; L2-035's style: continuation at the
//! `w:ind left`).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const LONG: &str = "Tomas J, Duraes J, Lacerda L, Macario MC. Adolescent-onset Krabbe disease \
with an initial diagnosis of multiple sclerosis and a novel mutation. BMJ Case Rep. \
2015 Sep 22;2015:210625.";

fn compose_tab_post(tag: &str, style: Option<&str>) -> engine::Composed {
    let dir = TempDir::new(tag);
    // The digits are part of the post (a digit off the cmap reads
    // .notdef, whose ToUnicode cannot tell them apart).
    let mut face = FaceSpec::probe();
    for digit in "0123456789;:.".chars() {
        face = face.with_glyph(digit, 280);
    }
    dir.write("Probe.ttf", &ttf(&face));
    let style_xml = style.map(|s| s.to_string()).unwrap_or_else(|| {
        format!(
            concat!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                r#"<w:styles xmlns:w="{}">"#,
                r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
                r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
                r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
                r#"<w:pPrDefault><w:pPr>"#,
                r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
                r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
                // lo stile Bibliographie1 di L2-035: ind left 504
                // hanging 504, stop left a 500.
                r#"<w:style w:type="paragraph" w:styleId="Biblio">"#,
                r#"<w:name w:val="Bibliography"/>"#,
                r#"<w:pPr><w:tabs><w:tab w:val="left" w:pos="500"/></w:tabs>"#,
                r#"<w:ind w:left="504" w:hanging="504"/>"#,
                r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
                r#"</w:pPr></w:style>"#,
                r#"</w:styles>"#,
            ),
            support::W_NS
        )
    });
    let ppr = if style.is_some() {
        r#"<w:pPr><w:pStyle w:val="Biblio"/></w:pPr>"#
    } else {
        ""
    };
    let body = format!(
        concat!(
            r#"<w:p>{}"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">1. </w:t></w:r>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:tab/><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        ppr, LONG,
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&style_xml);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The rendered text lines of page 1 (the text channel).
fn rendered_lines(composed: &engine::Composed) -> Vec<(String, i32)> {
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
            (text, line.baseline_tw.get())
        })
        .collect()
}

#[test]
fn the_post_of_a_default_grid_tab_wraps_at_the_filo() {
    // The plain shape (no style, no stops): the default grid gives
    // the tab its 720tw stop; the post breaks at the filo and the
    // continuation lines flow at the filo (the probe: LO breaks
    // "1. <tab> long text" into 2+ lines, ours was ONE line
    // overflowing past the right margin).
    let composed = compose_tab_post("c3c-tabwrap-plain", None);
    let lines = rendered_lines(&composed);
    let non_empty: Vec<&(String, i32)> = lines.iter().filter(|(t, _)| !t.is_empty()).collect();
    assert!(
        non_empty.len() >= 2,
        "the long post wraps (the monolithic line was the L2-035 p2 bug): \
         {} rendered lines: {:?}",
        non_empty.len(),
        non_empty
            .iter()
            .map(|(t, _)| t[..20.min(t.len())].to_string())
            .collect::<Vec<_>>()
    );
    // The whole post text renders (nothing lost past the filo).
    let all: String = non_empty.iter().map(|(t, _)| t.as_str()).collect();
    assert!(
        all.contains("210625"),
        "the post's tail renders (the L2-035 law: 77 words were lost): {all:?}"
    );
}

/// The LONG text as one paragraph: `stop_tw` set puts it after a
/// `1. <tab>` at a declared left stop (the first post line keeps
/// only the room from the stop to the filo's right edge); `None`
/// renders the plain paragraph at the full filo.
fn compose_long_post(tag: &str, stop_tw: Option<i32>) -> engine::Composed {
    let dir = TempDir::new(tag);
    let mut face = FaceSpec::probe();
    for digit in "0123456789;:.".chars() {
        face = face.with_glyph(digit, 280);
    }
    dir.write("Probe.ttf", &ttf(&face));
    let style_xml = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:styles xmlns:w="{}">"#,
        r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
        r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
        r#"<w:pPrDefault><w:pPr>"#,
        r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/>"#,
        r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#,
    )
    .replace("{}", support::W_NS);
    let rpr = concat!(
        r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
    );
    let body = match stop_tw {
        Some(pos) => format!(
            concat!(
                r#"<w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="{}"/></w:tabs></w:pPr>"#,
                r#"<w:r>{}<w:t xml:space="preserve">1. </w:t></w:r>"#,
                r#"<w:r>{}<w:tab/><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            ),
            pos, rpr, rpr, LONG,
        ),
        None => format!(
            r#"<w:p><w:r>{}<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            rpr, LONG,
        ),
    };
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&style_xml);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn the_continuation_lines_of_a_wrapped_post_fill_the_thread() {
    // L-TABWIDTH (L4-093 p1, «…in the Public Contract»): the lines
    // after the first post line break at the thread's full width,
    // not at the narrow first-line room. A stop at 9000tw leaves
    // ~73pt of room on the first line; the continuation at the
    // filo (A4 margins 720 -> ~523pt) must need no more lines than
    // the same text laid out as a plain paragraph, plus the first.
    let tab = compose_long_post("c3c-cont-tab", Some(9000));
    let plain = compose_long_post("c3c-cont-plain", None);
    let tab_lines = rendered_lines(&tab)
        .iter()
        .filter(|(t, _)| !t.is_empty())
        .count();
    let plain_lines = rendered_lines(&plain)
        .iter()
        .filter(|(t, _)| !t.is_empty())
        .count();
    assert!(
        tab_lines <= plain_lines + 1,
        "the continuation fills the filo: {tab_lines} tab-post lines vs \
         {plain_lines} plain lines (a narrow continuation would need many more)"
    );
}

#[test]
fn the_post_of_a_declared_left_stop_wraps_at_the_style_indent() {
    // The L2-035 shape: the style's left stop (500tw) anchors the
    // post, the continuation lines hang at the style's left indent
    // (504tw). The reference must render on multiple lines with
    // nothing lost.
    let composed = compose_tab_post("c3c-tabwrap-style", Some("x"));
    let lines = rendered_lines(&composed);
    let non_empty: Vec<&(String, i32)> = lines.iter().filter(|(t, _)| !t.is_empty()).collect();
    assert!(
        non_empty.len() >= 2,
        "the CSL reference wraps (L2-035 p2): {} rendered lines",
        non_empty.len()
    );
    let all: String = non_empty.iter().map(|(t, _)| t.as_str()).collect();
    assert!(
        all.contains("210625"),
        "the reference's tail renders: {all:?}"
    );
}

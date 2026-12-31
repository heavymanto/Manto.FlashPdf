// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! The automatic space of HTML paragraphs (R-04 par. 4.7): how much it
//! is worth in a document saved in the web view, and where it stands
//! inside a table cell.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const AUTO: &str = r#"w:before="100" w:beforeAutospacing="1" w:after="100" w:afterAutospacing="1""#;
const ZERO: &str = r#"w:before="0" w:after="0""#;
const WEB: &str = r#"<w:view w:val="web"/>"#;
const SUM: &str = "<w:compat><w:doNotUseHTMLParagraphAutoSpacing/></w:compat>";

const NUMBERING: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0">"#,
    r#"<w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="-"/>"#,
    r#"<w:lvlJc w:val="left"/></w:lvl></w:abstractNum>"#,
    r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    r#"</w:numbering>"#,
);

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
            r#"</w:pPr></w:pPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    )
}

fn settings(content: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:settings xmlns:w="{}">{content}</w:settings>"#,
        support::W_NS
    )
}

fn paragraph(spacing: &str) -> String {
    format!(r#"<w:p><w:pPr><w:spacing {spacing}/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#)
}

fn baselines(tag: &str, body: &str, options: &str) -> Vec<i32> {
    let dir = TempDir::new(tag);
    let face = FaceSpec::probe().with_glyph('a', 500).with_glyph('-', 300);
    dir.write("Probe.ttf", &ttf(&face));
    let spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles())
        .with_numbering(NUMBERING)
        .with_settings(&settings(options));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    lines.iter().map(|line| line.baseline_tw.get()).collect()
}

/// What the spacing adds to every step between the lines of `body`,
/// whose plain twin is `bare`.
fn added(tag: &str, body: &str, bare: &str, options: &str) -> Vec<i32> {
    let steps = |tag: &str, body: &str| {
        let lines = baselines(tag, body, options);
        let steps = lines.windows(2).map(|pair| pair[1] - pair[0]);
        steps.collect::<Vec<i32>>()
    };
    let bare = steps(&format!("{tag}-bare"), bare);
    let spaced = steps(tag, body);
    spaced.iter().zip(&bare).map(|(s, b)| s - b).collect()
}

#[test]
fn the_web_view_shrinks_the_automatic_space() {
    let (auto, zero) = (paragraph(AUTO).repeat(2), paragraph(ZERO).repeat(2));
    assert_eq!(added("autosp-print", &auto, &zero, ""), [280]);
    assert_eq!(added("autosp-web", &auto, &zero, WEB), [49]);
    // The switch of the old spacing rules wins over the view.
    let both = format!("{WEB}{SUM}");
    assert_eq!(added("autosp-both", &auto, &zero, &both), [200]);
    // A declared space does not depend on the view.
    let declared = paragraph(r#"w:before="0" w:after="200""#).repeat(2);
    assert_eq!(added("autosp-declared", &declared, &zero, WEB), [200]);
}

/// A line, a table of one cell with the given paragraphs, a line.
fn table(paragraphs: &str) -> String {
    let edge = paragraph(ZERO);
    format!(
        concat!(
            r#"{edge}<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{paragraphs}</w:tc></w:tr></w:tbl>{edge}"#,
        ),
        edge = edge,
        paragraphs = paragraphs
    )
}

/// The space above the first paragraph of the cell, between each two
/// and below the last.
fn in_cell(tag: &str, spacings: &[&str], options: &str) -> Vec<i32> {
    let paragraphs: String = spacings.iter().map(|s| paragraph(s)).collect();
    let bare = paragraph(ZERO).repeat(spacings.len());
    added(tag, &table(&paragraphs), &table(&bare), options)
}

#[test]
fn the_automatic_space_of_a_cell_stands_only_between_paragraphs() {
    assert_eq!(in_cell("cellauto-two", &[AUTO, AUTO], ""), [0, 280, 0]);
    assert_eq!(in_cell("cellauto-one", &[AUTO], ""), [0, 0]);
    assert_eq!(in_cell("cellauto-web", &[AUTO, AUTO], WEB), [0, 49, 0]);
    // A declared space stays where it is, the larger one wins.
    let declared = r#"w:before="400" w:after="400""#;
    assert_eq!(
        in_cell("cellauto-mixed", &[AUTO, declared], ""),
        [0, 400, 400]
    );
    let off = r#"w:before="100" w:beforeAutospacing="0" w:after="0""#;
    assert_eq!(in_cell("cellauto-off", &[off, off], ""), [100, 100, 0]);
}

#[test]
fn the_old_spacing_rules_add_the_spaces_of_a_cell() {
    assert_eq!(in_cell("cellsum-auto", &[AUTO, AUTO], SUM), [100, 200, 100]);
    let declared = r#"w:before="400" w:after="300""#;
    assert_eq!(
        in_cell("cellsum-decl", &[declared, declared], SUM),
        [400, 700, 300]
    );
}

#[test]
fn the_items_of_one_list_touch_in_a_cell() {
    let list = |count: usize, tail: &str| {
        let item = |spacing: &str| {
            let number = r#"<w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#;
            paragraph(spacing).replace("<w:pPr>", number)
        };
        let spaced = table(&(item(AUTO).repeat(count) + tail));
        let bare = table(&(item(ZERO).repeat(count) + &tail.replace(AUTO, ZERO)));
        added("cellauto-list", &spaced, &bare, "")
    };
    // The last item keeps its space below, at the floor of the cell too.
    assert_eq!(list(3, ""), [0, 0, 0, 280]);
    assert_eq!(list(2, &paragraph(AUTO)), [0, 0, 280, 0]);
}

/// One table of one cell with the given content.
fn cell(content: &str) -> String {
    let whole = table(content);
    let edge = paragraph(ZERO);
    whole[edge.len()..whole.len() - edge.len()].to_string()
}

/// L-TABLEAUTO (`sonda681.py`): what an automatic space is worth beside a
/// table.
#[test]
fn an_automatic_space_below_a_table_stands_in_the_body() {
    let below = |tag: &str, spacing: &str| {
        let whole = cell(&paragraph(ZERO)) + &paragraph(spacing);
        let twin = cell(&paragraph(ZERO)) + &paragraph(ZERO);
        added(tag, &whole, &twin, "")
    };
    assert_eq!(below("tabauto-body", AUTO), [280]);
    // The automatic space wins over a declared one.
    let declared = r#"w:before="400" w:beforeAutospacing="1" w:after="0""#;
    assert_eq!(below("tabauto-declared", declared), [280]);
}

#[test]
fn an_automatic_space_below_a_table_of_a_cell_vanishes() {
    let nested = cell(&paragraph(ZERO));
    let body =
        |after: &str| table(&(paragraph(ZERO) + &nested + &paragraph(after) + &paragraph(ZERO)));
    let opening = r#"w:before="100" w:beforeAutospacing="1" w:after="0""#;
    assert_eq!(
        added("tabauto-cell", &body(opening), &body(ZERO), ""),
        [0, 0, 0, 0, 0]
    );
    let declared = r#"w:before="200" w:after="0""#;
    assert_eq!(
        added("tabauto-cell-decl", &body(declared), &body(ZERO), ""),
        [0, 0, 200, 0, 0]
    );
}

#[test]
fn a_table_of_a_cell_opens_with_its_automatic_space_below_a_paragraph() {
    let nested = |spacing: &str| cell(&paragraph(spacing)) + &paragraph(ZERO);
    let below = |spacing: &str| table(&(paragraph(ZERO) + &nested(spacing)));
    let first = |spacing: &str| table(&nested(spacing));
    let opening = r#"w:before="100" w:beforeAutospacing="1" w:after="0""#;
    assert_eq!(
        added("tabauto-below", &below(opening), &below(ZERO), ""),
        [0, 280, 0, 0]
    );
    assert_eq!(
        added("tabauto-first", &first(opening), &first(ZERO), ""),
        [0, 0, 0]
    );
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! R-04 par. 4.8 (law L-LISTAUTO): between two items of one list the
//! automatic spacing of the first item says which terms die. A direct
//! `w:beforeAutospacing`/`w:afterAutospacing` on it hides the ones of
//! its style.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const NUMBERING: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0">"#,
    r#"<w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="-"/>"#,
    r#"<w:lvlJc w:val="left"/><w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
    r#"</w:lvl></w:abstractNum>"#,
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
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Web"><w:name w:val="Normal (Web)"/><w:pPr>"#,
            r#"<w:spacing w:before="100" w:beforeAutospacing="1" w:after="100" w:afterAutospacing="1"/>"#,
            r#"</w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Plain"><w:name w:val="Plain"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="Other"><w:name w:val="Other"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// The space two items of one list leave between them, over the bare
/// line pitch: `first` and `second` are their `w:spacing` attributes.
fn gap(tag: &str, style: &str, first: &str, second: &str) -> i32 {
    gap_between(tag, [style, style], first, second)
}

/// The same with a style for each item.
fn gap_between(tag: &str, styled: [&str; 2], first: &str, second: &str) -> i32 {
    let step = |tag: &str, first: &str, second: &str| {
        let dir = TempDir::new(tag);
        let face = FaceSpec::probe().with_glyph('a', 500).with_glyph('-', 300);
        dir.write("Probe.ttf", &ttf(&face));
        let item = |style: &str, spacing: &str| {
            format!(
                concat!(
                    r#"<w:p><w:pPr><w:pStyle w:val="{}"/>"#,
                    r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr>"#,
                    r#"<w:spacing {}/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#,
                ),
                style, spacing
            )
        };
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&(item(styled[0], first) + &item(styled[1], second)))
            .with_styles(&styles())
            .with_numbering(NUMBERING);
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let engine = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds");
        let composed = engine.compose(&docx).expect("the fixture composes");
        let lines = &composed.document.pages[0].lines;
        lines[1].baseline_tw.get() - lines[0].baseline_tw.get()
    };
    let zero = r#"w:before="0" w:beforeAutospacing="0" w:after="0" w:afterAutospacing="0""#;
    step(tag, first, second) - step(&format!("{tag}-bare"), zero, zero)
}

#[test]
fn a_direct_attribute_hides_the_automatic_space_of_the_style() {
    // The first item of L4-137: its own before is 0, the automatic
    // after of the style comes back.
    let own_before = r#"w:before="0" w:beforeAutospacing="0""#;
    assert_eq!(gap("listauto-before", "Web", own_before, ""), 280);
    // The mirror: its own after is 0, the next before comes back.
    let own_after = r#"w:after="0" w:afterAutospacing="0""#;
    assert_eq!(gap("listauto-after", "Web", own_after, ""), 280);
}

#[test]
fn the_style_alone_or_both_attributes_leave_no_space() {
    assert_eq!(gap("listauto-style", "Web", "", ""), 0);
    let both = r#"w:before="120" w:beforeAutospacing="0" w:after="120" w:afterAutospacing="0""#;
    assert_eq!(gap("listauto-both", "Web", both, ""), 0);
    assert_eq!(gap("listauto-both-plain", "Plain", both, both), 0);
    // A plain `w:before` dies too after such an item.
    assert_eq!(gap("listauto-decl", "Plain", both, r#"w:before="60""#), 0);
}

#[test]
fn the_second_item_alone_loses_only_an_active_space() {
    let inactive = r#"w:before="60" w:beforeAutospacing="0""#;
    assert_eq!(gap("listauto-second-0", "Plain", "", inactive), 60);
    let active = r#"w:before="100" w:beforeAutospacing="1""#;
    assert_eq!(gap("listauto-second-1", "Plain", "", active), 0);
}

#[test]
fn another_style_keeps_its_own_space() {
    // The last two items of L1-012.
    let both = r#"w:before="120" w:beforeAutospacing="0" w:after="120" w:afterAutospacing="0""#;
    let styles = ["Plain", "Other"];
    let declared = r#"w:before="60""#;
    assert_eq!(gap_between("listauto-styles", styles, both, declared), 60);
    // A declared after without its attribute stays what it says.
    let after = r#"w:before="0" w:beforeAutospacing="0" w:after="160""#;
    assert_eq!(gap("listauto-after-decl", "Web", after, ""), 160);
}

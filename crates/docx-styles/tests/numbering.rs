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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the numbering-indent suppression (task T12f, rule
//! R-05 par. 4.6 errata of 13 Nov 2026, interface I-03 amendment):
//! an effective `w:numPr` (direct or from the style chain) whose
//! `w:numId` is 0 or is not defined in `word/numbering.xml`
//! switches off the whole `w:ind` of the style chain (left,
//! firstLine, hanging); the direct indent survives. A `w:numPr`
//! without `w:numId` stays "no numbering" (R-01 par. 5). A defined
//! `w:numId` takes the level geometry instead (T16b, see
//! tests/numbering_geometry.rs). Black-box law of the golden
//! master, probes `TMP\t12f\passo0\` (13 cases, 13 Nov 2026).

mod common;

use common::{THEME, numbered_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Indent, NumberingRef, Paragraph};
use docx_styles::Styles;
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

/// docDefaults + Normal + the probe styles: `ListParagraph` carries
/// the corpus indent (left=720, based on Normal), `FirstIndented`
/// and `HangingPara` the other two `w:ind` slots, `NumStyle` a
/// style-level dangling `w:numPr` with its own indent.
fn styles_with(extra: &str) -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US"/>"#,
            r#"</w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="ListParagraph">"#,
            r#"<w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:ind w:left="720"/></w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="FirstIndented">"#,
            r#"<w:name w:val="First Indented"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:ind w:firstLine="720"/></w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="HangingPara">"#,
            r#"<w:name w:val="Hanging Para"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="NumStyle">"#,
            r#"<w:name w:val="Num Style"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="102"/></w:numPr>"#,
            r#"<w:ind w:left="720"/></w:pPr></w:style>"#,
            r#"{}"#,
            r#"</w:styles>"#,
        ),
        common::W_NS,
        extra
    )
}

/// The numbering part of the fixtures: numId 1 and 2 defined, 102
/// and everything else dangling. The level geometry (left=1440
/// hanging=360) is deliberately different from the style indent:
/// the defined branch is out of scope (T12f Q3), the level
/// geometry must not leak into the resolution.
const NUMBERING: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:abstractNum w:abstractNumId="0">"#,
    r#"<w:multiLevelType w:val="singleLevel"/>"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
    r#"<w:lvlText w:val="·"/>"#,
    r#"<w:pPr><w:ind w:left="1440" w:hanging="360"/></w:pPr></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    r#"<w:num w:numId="2"><w:abstractNumId w:val="0"/></w:num>"#,
    r#"</w:numbering>"#,
);

/// Parse a body fragment against the probe styles with the
/// numbering part present: the document and the Styles share one
/// package.
fn resolve_with(inner: &str) -> (Document, Styles) {
    resolve_parts(inner, Some(NUMBERING))
}

/// Same without `word/numbering.xml`: every numId is dangling.
fn resolve_without_numbering(inner: &str) -> (Document, Styles) {
    resolve_parts(inner, None)
}

fn resolve_parts(inner: &str, numbering: Option<&str>) -> (Document, Styles) {
    let bytes = numbered_docx_with(
        &wrap_body(inner),
        Some(&styles_with("")),
        Some(THEME),
        numbering,
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    (document, styles)
}

fn paragraph(document: &Document, index: usize) -> &Paragraph {
    let Block::Paragraph(paragraph) = &document.sections[0].body[index] else {
        panic!("block {index} is not a paragraph");
    };
    paragraph
}

fn left(value: i32) -> Option<Indent> {
    Some(Indent {
        left: Some(Twips::new(value)),
        right: None,
        first_line: None,
        hanging: None,
    })
}

#[test]
fn dangling_numid_suppresses_the_style_chain_indent() {
    // The corpus shape (319 paragraphs): ListParagraph (style chain
    // left=720) + a direct numPr pointing at a numId that
    // numbering.xml never defines. The golden renders it
    // unindented (probe round 1 case A: +0.00).
    let (document, styles) = resolve_with(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="102"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, None);
    // Only the indent is suppressed: the numbering reference itself
    // survives (the marker rendering stays out of scope).
    assert_eq!(
        props.numbering,
        Some(NumberingRef {
            num_id: 102,
            level: 0
        })
    );
}

#[test]
fn numid_zero_suppresses_like_a_dangling_numid() {
    // The golden treats numId=0 exactly like a dangling numId
    // (probe round 3 case Z: +0.00), a declared deviation from the
    // ECMA reading ("numbering removed" would restore the style
    // indent).
    let (document, styles) = resolve_with(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="0"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, None);
}

#[test]
fn numpr_without_numid_keeps_the_style_chain_indent() {
    // A numPr carrying only w:ilvl is "no numbering" (R-01 par. 5):
    // the style indent applies normally (probe round 3 case Y:
    // +36.00).
    let (document, styles) = resolve_with(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, left(720));
    assert_eq!(props.numbering, None);
}

#[test]
fn defined_numid_takes_the_level_left() {
    // T16b (13 Nov 2026, ratifica differita): a numId defined in
    // numbering.xml takes the LEVEL geometry, not the style chain
    // indent - the level left=1440 replaces the chain left=720 and
    // the level hanging=360 never becomes a text offset (golden law
    // L1, TMP\t16\passo0\word-level-report.txt). This test pinned
    // the T12f placeholder ("keeps the style indent, out of scope")
    // and was updated with the law it deferred.
    let (document, styles) = resolve_with(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, left(1440));
}

#[test]
fn direct_indent_survives_the_dangling_numid() {
    // The suppression only switches off the style chain: a direct
    // w:ind survives untouched (probe round 1 case E: +36.00).
    let (document, styles) = resolve_with(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="102"/></w:numPr>"#,
        r#"<w:ind w:left="360"/></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, left(360));
}

#[test]
fn missing_numbering_part_makes_every_numid_dangling() {
    // Without word/numbering.xml every numId is undefined, so every
    // effective numPr suppresses the style-chain indent.
    let (document, styles) = resolve_without_numbering(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, None);
}

#[test]
fn suppression_drops_the_style_first_line_too() {
    // The suppression drops the whole w:ind of the style chain,
    // firstLine included (probe round 2 case I: +0.00 on the first
    // line as well).
    let (document, styles) = resolve_with(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="FirstIndented"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="102"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, None);
}

#[test]
fn suppression_drops_the_style_hanging_too() {
    // The hanging slot of the style chain drops with the rest of
    // the w:ind.
    let (document, styles) = resolve_with(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="HangingPara"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="102"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, None);
}

#[test]
fn style_level_dangling_numpr_suppresses_the_chain_indent() {
    // The effective numPr comes from the style chain, not from the
    // paragraph: the suppression is numPr-driven, style-agnostic
    // (probe round 2 case G). The style's own indent drops with it.
    let (document, styles) = resolve_with(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="NumStyle"/></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, None);
    assert_eq!(
        props.numbering,
        Some(NumberingRef {
            num_id: 102,
            level: 0
        })
    );
}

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

//! L1 tests of the numbering level geometry (task T16b, rule R-05
//! amendment "ratifica differita", interface I-03 amendment): a
//! numId defined in `word/numbering.xml` replaces the `w:ind` of the
//! style chain with the geometry of its level - the level `left`
//! becomes the text indent of EVERY line (golden probes:
//! `TMP\t16\passo0\word-level-report.txt`, content at
//! `left` on first and wrapped lines alike), while the level
//! `hanging` is the marker zone and never a text offset. The direct
//! `w:ind` slots win; the chain `right` survives. A level without
//! `w:ind` - and a level missing from the abstract altogether -
//! defaults to zero (L-EMPTYLABEL, errata to the T12f probe D).
//!
//! The parse side pins the public numbering index: numId ->
//! abstractNum levels (numFmt, lvlText, left, hanging, start) plus
//! the per-level startOverride table (the restart of numId 11 in the
//! 50-target corpus).

mod common;

use common::{THEME, numbered_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Indent, Paragraph};
use docx_styles::{NumberingFormat, NumberingInstance, NumberingLevel, Styles};
use mantoconvert_units::Twips;

/// The probe styles: `ListParagraph` carries the corpus chain indent
/// (left=720), `RightPara` a right-only indent for the survival law.
fn styles_xml() -> String {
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
            r#"<w:style w:type="paragraph" w:styleId="RightPara">"#,
            r#"<w:name w:val="Right Para"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:right="1440"/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        common::W_NS
    )
}

/// The numbering fixture, shaped like the 50-target corpus:
/// abstractNum 9 is the multilevel decimal (left = 720*(ilvl+1),
/// hanging = 720, lvlText "%N."), abstractNum 8 a bullet level
/// without `w:ind`, numId 11 the restart instance.
const NUMBERING: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:abstractNum w:abstractNumId="9">"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:lvlText w:val="%1."/>"#,
    r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
    r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:lvlText w:val="%2."/>"#,
    r#"<w:pPr><w:ind w:left="1440" w:hanging="720"/></w:pPr></w:lvl>"#,
    r#"<w:lvl w:ilvl="2"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/>"#,
    r#"<w:lvlText w:val="%3."/>"#,
    r#"<w:pPr><w:ind w:left="2160" w:hanging="720"/></w:pPr></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:abstractNum w:abstractNumId="8">"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
    r#"<w:lvlText w:val="\uf0b7"/></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:num w:numId="10"><w:abstractNumId w:val="9"/></w:num>"#,
    r#"<w:num w:numId="11"><w:abstractNumId w:val="9"/>"#,
    r#"<w:lvlOverride w:ilvl="0"><w:startOverride w:val="1"/></w:lvlOverride>"#,
    r#"<w:lvlOverride w:ilvl="1"><w:startOverride w:val="1"/></w:lvlOverride>"#,
    r#"</w:num>"#,
    r#"<w:num w:numId="12"><w:abstractNumId w:val="8"/></w:num>"#,
    r#"</w:numbering>"#,
);

/// Resolve one body fragment against the fixture styles and the
/// numbering part.
fn resolve(inner: &str) -> (Document, Styles) {
    let bytes = numbered_docx_with(
        &wrap_body(inner),
        Some(&styles_xml()),
        Some(THEME),
        Some(NUMBERING),
    );
    let package = ooxml_pkg::Package::from_bytes(&bytes).expect("package opens");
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

/// One ListParagraph-styled numbered paragraph at the given level.
fn numbered(ilvl: u32, extra_ppr: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
            r#"<w:numPr><w:ilvl w:val="{}"/><w:numId w:val="10"/></w:numPr>{}"#,
            r#"</w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        ),
        ilvl, extra_ppr,
    )
}

fn indent(left: i32, right: Option<i32>, first_line: Option<i32>, hanging: Option<i32>) -> Indent {
    Indent {
        left: Some(Twips::new(left)),
        right: right.map(Twips::new),
        first_line: first_line.map(Twips::new),
        hanging: hanging.map(Twips::new),
    }
}

#[test]
fn defined_numid_replaces_the_chain_left_with_the_level_left() {
    // Golden law L1: at ilvl 1 the text sits at left=1440 on every
    // line, not at the style chain's 720 (word-level-report.txt,
    // leg-03: content_x = 72.00 pt at ilvl 1).
    let (document, styles) = resolve(&numbered(1, ""));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, Some(indent(1440, None, None, None)));
}

#[test]
fn level_hanging_never_becomes_a_text_offset() {
    // The level hanging=720 is the marker zone (the golden marker
    // sits at left-hanging, the content at left): the first text
    // line is NOT pulled back, so the resolved indent carries no
    // hanging and no firstLine.
    let (document, styles) = resolve(&numbered(0, ""));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, Some(indent(720, None, None, None)));
}

#[test]
fn a_level_without_ind_has_no_indent() {
    // L-EMPTYLABEL (`sonda317.py`, `sonda319.py`): what a level leaves
    // out of its indent is zero (errata to the T12f probe D).
    let (document, styles) = resolve(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="ListParagraph"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="12"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, Some(indent(0, None, None, None)));
}

#[test]
fn missing_ilvl_defaults_to_360() {
    // A level the abstract does not define: the 360 of the T12f
    // decision (declared, not measured).
    let (document, styles) = resolve(&numbered(5, ""));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, Some(indent(360, None, None, None)));
}

#[test]
fn direct_left_wins_over_the_level_geometry() {
    // The direct w:ind wins over the level left as it wins over the
    // style chain (R-01 composition, declared decision).
    let (document, styles) = resolve(&numbered(1, r#"<w:ind w:left="360"/>"#));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, Some(indent(360, None, None, None)));
}

#[test]
fn direct_first_line_and_hanging_survive() {
    // The direct firstLine/hanging slots survive on a defined
    // numbered paragraph (declared decision, ratifica differita);
    // the level still provides the left.
    let (document, styles) = resolve(&numbered(
        0,
        r#"<w:ind w:firstLine="500" w:hanging="200"/>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, Some(indent(720, None, Some(500), Some(200))));
}

#[test]
fn chain_right_survives_the_level_replacement() {
    // The level geometry replaces the chain LEFT only: a style-chain
    // right indent survives (RightPara carries right=1440).
    let (document, styles) = resolve(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="RightPara"/>"#,
        r#"<w:numPr><w:ilvl w:val="1"/><w:numId w:val="10"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.indent, Some(indent(1440, Some(1440), None, None)));
}

#[test]
fn numbering_instance_exposes_the_parsed_levels() {
    // The public index: numId 10 resolves to the three levels of
    // abstractNum 9 with their geometry, text and start.
    let (_document, styles) = resolve("");
    let instance: &NumberingInstance = styles.numbering_instance(10).expect("numId 10 defined");
    assert_eq!(instance.levels.len(), 3);
    assert_eq!(
        instance.levels[&0],
        NumberingLevel {
            num_fmt: NumberingFormat::Decimal,
            lvl_text: "%1.".to_string(),
            left_tw: Twips::new(720),
            hanging_tw: Twips::new(720),
            first_line_tw: None,
            tab_stop_tw: None,
            suffix: docx_styles::NumberSuffix::Tab,
            number_side: docx_styles::NumberSide::Start,
            start: 1,
            marker_font: None,
            marker_size: None,
            marker_bold: None,
            marker_on_baseline: false,
            marker_italic: None,
            marker_color: None,
            picture: None,
        }
    );
    assert_eq!(instance.levels[&1].left_tw, Twips::new(1440));
    // The bullet level without w:ind carries a zero indent.
    let bullet = styles.numbering_instance(12).expect("numId 12 defined");
    assert_eq!(bullet.levels[&0].num_fmt, NumberingFormat::Bullet);
    assert_eq!(bullet.levels[&0].left_tw, Twips::new(0));
    assert_eq!(bullet.levels[&0].hanging_tw, Twips::new(0));
    // An unknown format classifies as Other with the raw value.
    assert_eq!(
        styles.numbering_instance(10).unwrap().levels[&2].num_fmt,
        NumberingFormat::Other("lowerLetter".to_string())
    );
    // A dangling numId resolves to None.
    assert!(styles.numbering_instance(102).is_none());
}

#[test]
fn start_overrides_parse_per_level() {
    // numId 11 (the corpus restart instance) carries
    // startOverride=1 on levels 0 and 1; numId 10 carries none.
    let (_document, styles) = resolve("");
    let restart = styles.numbering_instance(11).expect("numId 11 defined");
    assert_eq!(restart.start_overrides.len(), 2);
    assert_eq!(restart.start_overrides[&0], 1);
    assert_eq!(restart.start_overrides[&1], 1);
    assert!(
        styles
            .numbering_instance(10)
            .unwrap()
            .start_overrides
            .is_empty()
    );
}

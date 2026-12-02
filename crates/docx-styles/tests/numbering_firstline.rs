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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the numbering firstLine vocabulary (DOCX-NEW campaign,
//! causa 13 FIRSTLINE-NUM): a level whose `w:ind` carries `w:firstLine`
//! (without `w:hanging`) keeps it as `first_line_tw` - the golden L2-16
//! override level (left 432, firstLine 135) renders its marker at
//! `left + firstLine`, measured to the twip. `w:suff` decides the
//! separator after the marker (law L-NUMTAB): `tab` (the default),
//! `space` and `nothing` (the goldens L5-60 and L3-112). The LEVEL's
//! firstLine replaces the style chain's (probe
//! `probe_c13b_left_absent.py`: the L5-114 shape re-measured - the
//! style's firstLine=0 does not pull the marker back), and a `w:ind`
//! present without `w:left` reads left as zero.
//!
//! RED stage: today `w:firstLine` in a level is a declared lacuna of
//! `parse_level_ind` and `w:suff` is not in the vocabulary at all.

mod common;

use common::{THEME, numbered_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Paragraph};
use docx_styles::{NumberSuffix, Styles};
use ooxml_pkg::Package;

/// The probe styles: `Normal` plain, `ZeroFirst` carrying a
/// firstLine=0 (the L5-114 Heading1 shape).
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
            r#"<w:style w:type="paragraph" w:styleId="ZeroFirst">"#,
            r#"<w:name w:val="Zero First"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:ind w:firstLine="0"/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        common::W_NS
    )
}

/// abstract 50: the L2-16 override shape (left 432, firstLine 135);
/// abstract 51: the suff variants; abstract 52: the style-merge level
/// (firstLine 216, the L5-114 shape).
const NUMBERING: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:abstractNum w:abstractNumId="50">"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:lvlText w:val="%1."/>"#,
    r#"<w:pPr><w:ind w:left="432" w:firstLine="135"/></w:pPr></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:abstractNum w:abstractNumId="51">"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:suff w:val="space"/>"#,
    r#"<w:lvlText w:val="%1."/>"#,
    r#"<w:pPr><w:ind w:left="0" w:firstLine="288"/></w:pPr></w:lvl>"#,
    r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:suff w:val="nothing"/>"#,
    r#"<w:lvlText w:val="%2."/>"#,
    r#"<w:pPr><w:ind w:left="0" w:firstLine="288"/></w:pPr></w:lvl>"#,
    r#"<w:lvl w:ilvl="2"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:lvlText w:val="%3."/>"#,
    r#"<w:pPr><w:ind w:left="0" w:firstLine="288"/></w:pPr></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:abstractNum w:abstractNumId="52">"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:lvlText w:val="%1."/>"#,
    r#"<w:pPr><w:ind w:left="0" w:firstLine="216"/></w:pPr></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:abstractNum w:abstractNumId="53">"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:lvlText w:val="%1."/>"#,
    r#"<w:pPr><w:ind w:firstLine="216"/></w:pPr></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:num w:numId="50"><w:abstractNumId w:val="50"/></w:num>"#,
    r#"<w:num w:numId="51"><w:abstractNumId w:val="51"/></w:num>"#,
    r#"<w:num w:numId="52"><w:abstractNumId w:val="52"/></w:num>"#,
    r#"<w:num w:numId="53"><w:abstractNumId w:val="53"/></w:num>"#,
    r#"</w:numbering>"#,
);

fn resolve(inner: &str) -> (Document, Styles) {
    let bytes = numbered_docx_with(
        &wrap_body(inner),
        Some(&styles_xml()),
        Some(THEME),
        Some(NUMBERING),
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

fn numbered(num_id: u32, ilvl: u32, style: Option<&str>) -> String {
    let style_xml = style
        .map(|s| format!(r#"<w:pStyle w:val="{s}"/>"#))
        .unwrap_or_default();
    format!(
        concat!(
            r#"<w:p><w:pPr>{}"#,
            r#"<w:numPr><w:ilvl w:val="{}"/><w:numId w:val="{}"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
        ),
        style_xml, ilvl, num_id,
    )
}

#[test]
fn level_ind_parses_firstline() {
    // Law L-FIRSTLINE-NUM (golden L2-16): the override level's
    // `w:ind w:left="432" w:firstLine="135"` keeps its firstLine -
    // the marker renders at left + firstLine.
    let (_, styles) = resolve(&numbered(50, 0, None));
    let instance = styles.numbering_instance(50).expect("num 50 resolves");
    let level = &instance.levels[&0];
    assert_eq!(level.first_line_tw.map(|tw| tw.get()), Some(135));
    assert_eq!(level.left_tw.get(), 432);
}

#[test]
fn level_parses_the_suffix() {
    // Law L-NUMTAB: `w:suff` decides the separator - `space` (the
    // L5-60 golden), `nothing` (L3-112) and the `tab` default.
    let (_, styles) = resolve(&numbered(51, 0, None));
    let instance = styles.numbering_instance(51).expect("num 51 resolves");
    assert_eq!(instance.levels[&0].suffix, NumberSuffix::Space);
    assert_eq!(instance.levels[&1].suffix, NumberSuffix::Nothing);
    assert_eq!(instance.levels[&2].suffix, NumberSuffix::Tab);
}

#[test]
fn resolve_merges_the_level_firstline() {
    // The resolver merges the level's firstLine into the effective
    // indent of a numbered paragraph (the engine's marker reads it):
    // left 432, firstLine 135.
    let (document, styles) = resolve(&numbered(50, 0, None));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    let indent = props.indent.expect("the numbered indent resolves");
    assert_eq!(indent.left.map(|tw| tw.get()), Some(432));
    assert_eq!(indent.first_line.map(|tw| tw.get()), Some(135));
}

#[test]
fn level_firstline_replaces_the_style_one() {
    // Probe `probe_c13b_left_absent.py` (the L5-114 shape
    // re-measured): the LEVEL's firstLine wins - the ZeroFirst
    // style's firstLine=0 does not pull the marker back, the resolved
    // indent keeps the level's 216 (the T16b chain-replacement
    // philosophy extended to the firstLine slot).
    let (document, styles) = resolve(&numbered(52, 0, Some("ZeroFirst")));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    let indent = props.indent.expect("the numbered indent resolves");
    assert_eq!(indent.first_line.map(|tw| tw.get()), Some(216));
}

#[test]
fn ind_without_left_reads_zero() {
    // Probe `probe_c13b_left_absent.py`: a `w:ind` element present
    // without `w:left` reads left as ZERO (the marker sits at
    // firstLine past the filo), not the 360 default of a level with
    // no `w:ind` at all (the T12f probe D case, unchanged).
    let (_, styles) = resolve(&numbered(53, 0, None));
    let instance = styles.numbering_instance(53).expect("num 53 resolves");
    let level = &instance.levels[&0];
    assert_eq!(level.left_tw.get(), 0);
    assert_eq!(level.first_line_tw.map(|tw| tw.get()), Some(216));
}

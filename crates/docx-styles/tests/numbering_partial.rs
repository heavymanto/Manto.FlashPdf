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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the per-component numPr cascade merge (G3 batch 15,
//! law L-NUMPARTIAL, `TMP\g3\diag-c8\verbale.md` section 7).
//!
//! A style may declare `w:numPr` with only one component: the EM
//! templates declare `EMLevel1Paragraph` as `<w:numPr><w:ilvl
//! w:val="1"/></w:numPr>` (no numId) based on `EMSectionHeading`
//! (numId 14/ilvl 0), and LibreOffice numbers those paragraphs
//! 14/1 ('1.1', '1.2', ... level-1 markers on the shared abstract)
//! while the wholesale merge counted them as level 0 ('2.', '3.',
//! ... - the L3-065 mappa, diag-c8 step22). The law: the two
//! numPr components merge INDEPENDENTLY along the basedOn chain -
//! a style declaring only `w:ilvl` inherits the chain's `w:numId`
//! keeping its own level, and a style declaring only `w:numId`
//! inherits the chain's `w:ilvl` keeping its own instance. A chain
//! that never declares a numId stays "no numbering at all" (R-01
//! par. 5, the Subtitle pin), and the direct paragraph numPr still
//! wins wholesale (unmeasured direction, pinned to the current
//! behavior).

mod common;

use common::{THEME, numbered_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, NumberingRef, Paragraph};
use docx_styles::Styles;
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

/// Normal + the probe chain: `Base` carries a full numPr (numId 1,
/// ilvl 0), `IlvlOnly` declares only the level, `NumIdOnly` only
/// the instance, `OrphanPartial` a level with no numId anywhere in
/// its chain, `ZeroKill` a numId-0 override.
fn styles() -> String {
    concat!(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
        r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-US"/>"#,
        r#"</w:rPr></w:rPrDefault>"#,
        r#"<w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>"#,
        r#"</w:docDefaults>"#,
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Base">"#,
        r#"<w:name w:val="Base"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="IlvlOnly">"#,
        r#"<w:name w:val="Ilvl Only"/><w:basedOn w:val="Base"/>"#,
        r#"<w:pPr><w:numPr><w:ilvl w:val="1"/></w:numPr></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="NumIdOnly">"#,
        r#"<w:name w:val="NumId Only"/><w:basedOn w:val="IlvlOnly"/>"#,
        r#"<w:pPr><w:numPr><w:numId w:val="2"/></w:numPr></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="OrphanPartial">"#,
        r#"<w:name w:val="Orphan Partial"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:numPr><w:ilvl w:val="2"/></w:numPr></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="ZeroKill">"#,
        r#"<w:name w:val="Zero Kill"/><w:basedOn w:val="Base"/>"#,
        r#"<w:pPr><w:numPr><w:numId w:val="0"/></w:numPr></w:pPr></w:style>"#,
        r#"</w:styles>"#,
    )
    .to_owned()
}

/// numId 1 and 2 defined on one abstract (the L3-065 shape: 14/15
/// share abstract 9), with distinct level geometry so the resolved
/// level is observable in the indent too.
const NUMBERING: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
    r#"<w:abstractNum w:abstractNumId="0">"#,
    r#"<w:multiLevelType w:val="multilevel"/>"#,
    r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:lvlText w:val="%1."/>"#,
    r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
    r#"<w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
    r#"<w:lvlText w:val="%1.%2"/>"#,
    r#"<w:pPr><w:ind w:left="1440" w:hanging="360"/></w:pPr></w:lvl>"#,
    r#"</w:abstractNum>"#,
    r#"<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>"#,
    r#"<w:num w:numId="2"><w:abstractNumId w:val="0"/></w:num>"#,
    r#"</w:numbering>"#,
);

fn resolve_with(inner: &str) -> (Document, Styles) {
    let bytes = numbered_docx_with(
        &wrap_body(inner),
        Some(&styles()),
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

#[test]
fn ilvl_only_style_keeps_its_level_and_inherits_the_chain_numid() {
    // The measured law (L3-065: EMLevel1Paragraph inherits numId 14
    // from EMSectionHeading keeping its own ilvl 1 - LibreOffice
    // renders '1.1', '1.2', the wholesale merge rendered '2.').
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="IlvlOnly"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.numbering,
        Some(NumberingRef {
            num_id: 1,
            level: 1
        })
    );
    // The level geometry follows the resolved level (T16b): level 1
    // sits at left 1440, not the level-0 720.
    assert_eq!(
        props.indent.map(|ind| ind.left),
        Some(Some(Twips::new(1440)))
    );
}

#[test]
fn numid_only_style_keeps_its_numid_and_inherits_the_chain_ilvl() {
    // The symmetric direction: a style declaring only `w:numId`
    // inherits the chain's level (here IlvlOnly's 1).
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="NumIdOnly"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.numbering,
        Some(NumberingRef {
            num_id: 2,
            level: 1
        })
    );
}

#[test]
fn partial_numpr_without_any_chain_numid_stays_no_numbering() {
    // R-01 par. 5 pin (the Subtitle style of the corpus template):
    // a chain that never declares a numId carries no numbering -
    // the per-component merge must not invent one.
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="OrphanPartial"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.numbering, None);
}

#[test]
fn direct_numpr_wins_wholesale_over_the_partial_chain() {
    // The direct paragraph numPr is complete by vocabulary (I-02:
    // a missing ilvl is 0) and replaces the chain entirely - the
    // per-component law lives in the style cascade only.
    let (document, styles) = resolve_with(concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="IlvlOnly"/>"#,
        r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:t>x</w:t></w:r></w:p>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.numbering,
        Some(NumberingRef {
            num_id: 2,
            level: 0
        })
    );
}

#[test]
fn zero_numid_declared_at_the_leaf_wins_per_component() {
    // A numId-0 override at the leaf kills the instance whatever
    // the chain declares (the T12f law reads the merged numId).
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="ZeroKill"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.numbering,
        Some(NumberingRef {
            num_id: 0,
            level: 0
        })
    );
}

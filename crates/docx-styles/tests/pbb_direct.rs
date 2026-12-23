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

//! L1 tests of the direct `w:pageBreakBefore` override (G3 batch 15,
//! law L-PBB-DIRECT, `TMP\g3\diag-c8\verbale.md` section 1 and
//! `TMP\g3\wt-pbb-direct\passo0.txt`).
//!
//! The L4-105 shape: the `PartHeading` style carries
//! `<w:keepNext/><w:keepLines/><w:pageBreakBefore/>` while the
//! "Index" paragraph carries the DIRECT `<w:pageBreakBefore
//! w:val="0"/>` Word writes on the first part after the document
//! start. LibreOffice honors the override - the whole 92-entry TOC
//! stays on page 1 (239 words vs our 30: the entire 76-page
//! document shifts by one page). The law is BIDIRECTIONAL, measured
//! on the real document with three LO probes (passo0.txt):
//!
//! - probeA (override removed, style ON): LO OPENS the page - the
//!   golden's page 1 comes from the direct OFF winning;
//! - probeB (style declares OFF, direct `w:val="1"`): LO OPENS the
//!   page - the direct ON wins against the declared style OFF;
//! - probeC (style declares OFF, no direct): LO KEEPS page 1 - the
//!   style's declared OFF is a value, not an absence.
//!
//! RED: `direct_off_suppresses_the_style_on` (the OR merge of
//! `finish` turns the direct off into a no-op). The other tests pin
//! directions that already work (the style overlay is
//! property-by-property since T08, the direct ON already ORs in).

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Paragraph};
use docx_styles::Styles;
use ooxml_pkg::Package;

/// Normal + the L4-105 chain: `PH` is the PartHeading shape
/// (keepNext/keepLines/pageBreakBefore), `PHOff` the same chain
/// with a DECLARED off at the leaf (probeC shape).
fn styles() -> String {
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
            r#"<w:style w:type="paragraph" w:styleId="PH">"#,
            r#"<w:name w:val="Part Heading"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:keepNext/><w:keepLines/><w:pageBreakBefore/></w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="PHOff">"#,
            r#"<w:name w:val="Part Heading Off"/><w:basedOn w:val="PH"/>"#,
            r#"<w:pPr><w:pageBreakBefore w:val="0"/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        common::W_NS
    )
}

fn resolve_with(inner: &str) -> (Document, Styles) {
    let bytes = styled_docx_with(&wrap_body(inner), Some(&styles()), Some(THEME));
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

/// One body paragraph: the given raw `w:pPr` inner XML.
fn body_of(ppr: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr>"#,
            r#"<w:r><w:t>Index</w:t></w:r></w:p>"#,
        ),
        ppr
    )
}

#[test]
fn direct_off_suppresses_the_style_on() {
    // THE LAW (L4-105): the style chain declares the break ON, the
    // paragraph's own pPr carries the explicit OFF override Word
    // writes there - the resolved flag must be OFF. Today the
    // `finish` OR merge cannot see the difference between "absent"
    // and "declared off" in the direct properties, so the style's
    // ON wins and the whole TOC shifts one page.
    let (document, styles) = resolve_with(&body_of(
        r#"<w:pStyle w:val="PH"/><w:pageBreakBefore w:val="0"/>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.page_break_before,
        Some(false),
        "the direct w:val=0 suppresses the style-declared break"
    );
}

#[test]
fn direct_on_beats_the_declared_style_off() {
    // probeB (bidirectional pin): the style chain declares OFF, the
    // direct `w:val="1"` turns it back on.
    let (document, styles) = resolve_with(&body_of(
        r#"<w:pStyle w:val="PHOff"/><w:pageBreakBefore w:val="1"/>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.page_break_before,
        Some(true),
        "the direct w:val=1 wins against the style-declared off"
    );
}

#[test]
fn absent_direct_inherits_the_style_on() {
    // Pin of the inheritance: no direct declaration, the chain's ON
    // flows through unchanged (the L5-199 TOCHeading shape).
    let (document, styles) = resolve_with(&body_of(r#"<w:pStyle w:val="PH"/>"#));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.page_break_before,
        Some(true),
        "an absent direct declaration inherits the style's on"
    );
}

#[test]
fn style_leaf_off_wins_over_the_chain_on() {
    // probeC pin (cascade side): a style that DECLARES off is a
    // value - it suppresses the parent's ON instead of falling
    // through to it (the overlay is property-by-property).
    let (document, styles) = resolve_with(&body_of(r#"<w:pStyle w:val="PHOff"/>"#));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.page_break_before,
        Some(false),
        "a style-declared off is a value, not an absence"
    );
}

#[test]
fn plain_paragraph_stays_off() {
    // Pin of the floor: no style, no direct declaration.
    let (document, styles) = resolve_with(r#"<w:p><w:r><w:t>Index</w:t></w:r></w:p>"#);
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.page_break_before, None,
        "nothing declared anywhere resolves to no declaration"
    );
}

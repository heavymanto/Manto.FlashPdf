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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the direct `w:contextualSpacing` override (G3 batch
//! 16, law L-CTX-BEFORE stage D1, `TMP\g3\consentement\verbale.md`
//! section 5, the L-PBB-DIRECT pattern of `tests/pbb_direct.rs`).
//!
//! The L5-178 shape: the `ListParagraph` style carries
//! `<w:contextualSpacing/>` (on) while the paragraphs [89]/[91]
//! carry the DIRECT `<w:contextualSpacing w:val="0"/>` Word writes
//! there - and LibreOffice honors the override (mutation mutA on
//! the real document: removing the explicit 0 lets the style's on
//! suppress the before of the empty [90], 55.45 -> 32.20 pt). The
//! L4-095 signature is the after-side twin: three bullets with the
//! explicit 0 under the style's on, dy = -8/-16/-24 pt against the
//! golden because our OR merge suppresses the after=160 LO keeps
//! applying (`l4095-align.txt`).
//!
//! RED: `direct_off_suppresses_the_style_on` (the OR merge of
//! `finish` cannot see the difference between "absent" and
//! "declared off" in the direct properties). The other tests pin
//! directions that already work.

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Paragraph};
use docx_styles::Styles;
use ooxml_pkg::Package;

/// Normal + the L5-178 chain: `Ctx` is the ListParagraph shape
/// (contextualSpacing on), `CtxOff` the same chain with a DECLARED
/// off at the leaf.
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
            r#"<w:style w:type="paragraph" w:styleId="Ctx">"#,
            r#"<w:name w:val="List Paragraph"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:contextualSpacing/></w:pPr></w:style>"#,
            r#"<w:style w:type="paragraph" w:styleId="CtxOff">"#,
            r#"<w:name w:val="List Paragraph Off"/><w:basedOn w:val="Ctx"/>"#,
            r#"<w:pPr><w:contextualSpacing w:val="0"/></w:pPr></w:style>"#,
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
            r#"<w:r><w:t>J'autorise</w:t></w:r></w:p>"#,
        ),
        ppr
    )
}

#[test]
fn direct_off_suppresses_the_style_on() {
    // THE LAW (L5-178 / L4-095): the style chain declares
    // contextualSpacing ON, the paragraph's own pPr carries the
    // explicit OFF - the resolved flag must be OFF. Today the
    // `finish` OR merge cannot tell "absent" from "declared off" in
    // the direct properties, so the style's ON wins and the
    // spacing terms LO keeps applying get suppressed (the
    // -23.25 pt drift of L5-178 p4, the -8/-16/-24 signature of
    // L4-095).
    let (document, styles) = resolve_with(&body_of(
        r#"<w:pStyle w:val="Ctx"/><w:contextualSpacing w:val="0"/>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.contextual_spacing,
        Some(false),
        "the direct w:val=0 suppresses the style-declared flag"
    );
}

#[test]
fn direct_on_beats_the_declared_style_off() {
    // Bidirectional pin: the style chain declares OFF, the direct
    // `w:val="1"` turns it back on.
    let (document, styles) = resolve_with(&body_of(
        r#"<w:pStyle w:val="CtxOff"/><w:contextualSpacing w:val="1"/>"#,
    ));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.contextual_spacing,
        Some(true),
        "the direct w:val=1 wins against the style-declared off"
    );
}

#[test]
fn absent_direct_inherits_the_style_on() {
    // Pin of the inheritance: no direct declaration, the chain's ON
    // flows through unchanged (the [88] boundary of the real form -
    // LO suppresses its before because BOTH flags are on).
    let (document, styles) = resolve_with(&body_of(r#"<w:pStyle w:val="Ctx"/>"#));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.contextual_spacing,
        Some(true),
        "an absent direct declaration inherits the style's on"
    );
}

#[test]
fn style_leaf_off_wins_over_the_chain_on() {
    // Cascade-side pin: a style that DECLARES off is a value - it
    // suppresses the parent's ON instead of falling through to it
    // (the overlay is property-by-property).
    let (document, styles) = resolve_with(&body_of(r#"<w:pStyle w:val="CtxOff"/>"#));
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.contextual_spacing,
        Some(false),
        "a style-declared off is a value, not an absence"
    );
}

#[test]
fn plain_paragraph_stays_undeclared() {
    // Pin of the floor: no style, no direct declaration.
    let (document, styles) =
        resolve_with(r#"<w:p><w:r><w:t>J'autorise</w:t></w:r></w:p>"#);
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.contextual_spacing, None,
        "nothing declared anywhere resolves to no declaration"
    );
}

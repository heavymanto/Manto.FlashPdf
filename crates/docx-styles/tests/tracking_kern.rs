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

//! L1 tests of the tracking/kern cascade (task T12e, I-03 amendment
//! ratified 13 Nov 2026): `w:rPr/w:spacing` (character tracking) and
//! `w:kern` are declared in styles and merged like the other run
//! properties - overlay wholesale, `val=0` explicit is a value, the
//! direct declaration wins. Since T12e they are no longer dropped
//! properties: the `Property::Kerning` and `Property::CharacterSpacing`
//! variants left the epilogue enum.
//!
//! RED stage: compile-time (`RunProps::tracking`/`kern` on the
//! resolved run).

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Document, Paragraph};
use docx_styles::{StyleReport, Styles};
use ooxml_pkg::Package;

fn base_styles(extra: &str) -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
            r#"<w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
            r#"{}"#,
            r#"</w:styles>"#,
        ),
        common::W_NS,
        extra
    )
}

fn resolve_with(inner: &str, styles: &str) -> (Document, Styles) {
    let bytes = styled_docx_with(&wrap_body(inner), Some(styles), Some(THEME));
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    (document, styles)
}

fn first_run_props(document: &Document, styles: &Styles) -> docx_model::RunProps {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("block 0 is not a paragraph");
    };
    styles.resolve_run(paragraph, &paragraph.runs[0])
}

fn paragraph_of(document: &Document) -> &Paragraph {
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("block 0 is not a paragraph");
    };
    paragraph
}

#[test]
fn style_declared_tracking_and_kern_flow_into_the_run() {
    // The corpus shape: the Title style declares both (kern=28,
    // spacing=5); a run without direct rPr inherits them.
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:spacing w:val="5"/><w:kern w:val="28"/><w:sz w:val="52"/></w:rPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>AV</w:t></w:r></w:p>"#,
        &styles,
    );
    let props = first_run_props(&document, &resolver);
    assert_eq!(props.tracking, Some(5), "style tracking cascades");
    assert_eq!(props.kern, Some(28), "style kern cascades");
    assert_eq!(
        props.font_size,
        Some(mantoconvert_units::HalfPoints::new(52))
    );
}

#[test]
fn direct_declaration_wins_over_the_style() {
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:spacing w:val="5"/><w:kern w:val="28"/></w:rPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:rPr><w:spacing w:val="15"/></w:rPr><w:t>AV</w:t></w:r></w:p>"#,
        &styles,
    );
    let props = first_run_props(&document, &resolver);
    assert_eq!(props.tracking, Some(15), "direct spacing wins");
    assert_eq!(props.kern, Some(28), "undeclared kern inherits");
}

#[test]
fn explicit_zero_overrides_the_style() {
    // K1: kern consumption is boolean on val > 0, so an explicit
    // zero in the direct rPr must reach the resolution as Some(0) -
    // it switches the kerning off against a style that asks for it.
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:spacing w:val="5"/><w:kern w:val="28"/></w:rPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:rPr><w:kern w:val="0"/></w:rPr><w:t>AV</w:t></w:r></w:p>"#,
        &styles,
    );
    let props = first_run_props(&document, &resolver);
    assert_eq!(
        props.kern,
        Some(0),
        "explicit zero is a value, not an absence"
    );
    assert_eq!(props.tracking, Some(5), "undeclared tracking inherits");
}

#[test]
fn based_on_chain_carries_tracking_and_kern() {
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:styleId="Base">"#,
        r#"<w:name w:val="Base"/>"#,
        r#"<w:rPr><w:spacing w:val="15"/><w:kern w:val="28"/></w:rPr>"#,
        r#"</w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Derived">"#,
        r#"<w:name w:val="Derived"/><w:basedOn w:val="Base"/>"#,
        r#"<w:rPr><w:sz w:val="24"/></w:rPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Derived"/></w:pPr><w:r><w:t>AV</w:t></w:r></w:p>"#,
        &styles,
    );
    let props = first_run_props(&document, &resolver);
    assert_eq!(
        props.tracking,
        Some(15),
        "tracking climbs the basedOn chain"
    );
    assert_eq!(props.kern, Some(28), "kern climbs the basedOn chain");
}

#[test]
fn tracking_and_kern_are_no_longer_dropped_properties() {
    // Before T12e a style-declared w:kern/w:spacing landed in
    // report().dropped (Property::Kerning/CharacterSpacing); the
    // variants left the enum with the amendment, so a style that
    // declares only these two properties reports nothing dropped.
    let styles = base_styles(concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:spacing w:val="5"/><w:kern w:val="28"/></w:rPr>"#,
        r#"</w:style>"#,
    ));
    let (document, resolver) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>AV</w:t></w:r></w:p>"#,
        &styles,
    );
    let _ = paragraph_of(&document);
    let report: &StyleReport = resolver.report();
    assert!(
        report.dropped.is_empty(),
        "modeled properties are not dropped: {:?}",
        report.dropped
    );
}

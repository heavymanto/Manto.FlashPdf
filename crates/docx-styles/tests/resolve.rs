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

//! L1 tests of the style resolution (task T08, rule R-01,
//! interface I-03): tiny in-memory packages, one behavior per
//! test. The cascade order is R-01 par. 4 (docDefaults -> style
//! chain -> direct); the value semantics are R-01 par. 4.5.

mod common;

use common::{THEME, bare_docx, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{
    Block, BorderBottom, BorderStyle, Color, Document, Paragraph, UnderlineStyle, VertAlign,
};
use docx_styles::{
    DroppedProperty, Property, StyleNote, StyleReport, StyleType, Styles, ThemeSlot,
};
use mantoconvert_units::{HalfPoints, Twips};
use ooxml_pkg::Package;

/// docDefaults + the default paragraph style "Normal": the shared
/// prefix of most fixtures (body resolves to the theme minor font
/// at 11 pt, 10 pt after, 1.15 line spacing).
fn base_styles(extra: &str) -> String {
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
            r#"{}"#,
            r#"</w:styles>"#,
        ),
        common::W_NS,
        extra
    )
}

/// Parse a body fragment against the given styles and open the
/// resolver: the document and the Styles share one package.
fn resolve_with(inner: &str, styles: &str) -> (Document, Styles) {
    resolve_parts(&wrap_body(inner), Some(styles), Some(THEME))
}

/// Parse a body fragment with full control over styles and theme.
fn resolve_parts(
    document_xml: &str,
    styles: Option<&str>,
    theme: Option<&str>,
) -> (Document, Styles) {
    let bytes = styled_docx_with(document_xml, styles, theme);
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

fn has_note(report: &StyleReport, note: &StyleNote) -> bool {
    report.notes.iter().any(|found| found == note)
}

fn dropped_count(report: &StyleReport, property: &Property) -> Option<usize> {
    report
        .dropped
        .iter()
        .find(|dropped: &&DroppedProperty| &dropped.property == property)
        .map(|dropped| dropped.count)
}

#[test]
fn doc_defaults_and_theme_flow_into_resolution() {
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:t>corpo</w:t></w:r></w:p>"#,
        &base_styles(""),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(200)));
    assert_eq!(
        props.line_spacing,
        Some(docx_model::LineSpacing::Multiple(276.0 / 240.0))
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some("Cambria"));
    assert_eq!(run.font_theme, None);
    assert_eq!(run.font_size, Some(HalfPoints::new(22)));
}

#[test]
fn default_paragraph_style_wins_over_doc_defaults() {
    // Normal declares spacing after=100: the default style of the
    // type overrides docDefaults (R-01 par. 4.1).
    let styles_xml = concat!(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:pPrDefault><w:pPr><w:spacing w:after="200"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
        r#"<w:name w:val="Normal"/><w:pPr><w:spacing w:after="100"/></w:pPr></w:style>"#,
        r#"</w:styles>"#,
    );
    let (document, styles) = resolve_parts(
        &wrap_body(r#"<w:p><w:r><w:t>x</w:t></w:r></w:p>"#),
        Some(styles_xml),
        None,
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(100)));
}

#[test]
fn based_on_chain_merges_root_to_leaf() {
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Base">"#,
        r#"<w:name w:val="Base"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:before="50" w:after="100"/></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Mid">"#,
        r#"<w:name w:val="Mid"/><w:basedOn w:val="Base"/>"#,
        r#"<w:pPr><w:spacing w:before="100"/></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Leaf">"#,
        r#"<w:name w:val="Leaf"/><w:basedOn w:val="Mid"/>"#,
        r#"<w:pPr><w:spacing w:after="300"/></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Leaf"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    // Root-to-leaf: the closest declaration of each property wins.
    assert_eq!(props.spacing_before, Some(Twips::new(100)));
    assert_eq!(props.spacing_after, Some(Twips::new(300)));
}

#[test]
fn style_border_bottom_cascades_to_the_paragraph() {
    // I-02 amendment (T11a, R-04 section 4.1 errata): the
    // style-declared bottom border reaches the resolved
    // properties. In the corpus it lives in the Title style, never
    // in a direct pPr.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4"/></w:pBdr></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.border_bottom,
        Some(BorderBottom {
            style: BorderStyle::Single,
            width_eighths: 8,
            space_pt: 4,
            color: None
        })
    );
}

#[test]
fn direct_border_bottom_wins_over_the_style() {
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4"/></w:pBdr></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/><w:pBdr><w:bottom w:val="dashed" w:sz="12" w:space="2"/></w:pBdr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.border_bottom,
        Some(BorderBottom {
            style: BorderStyle::Dashed,
            width_eighths: 12,
            space_pt: 2,
            color: None
        })
    );
}

#[test]
fn border_bottom_nil_is_a_value_and_overrides_a_lower_single() {
    // R-01 par. 4.5: an explicit off is a value, distinct from
    // absence. A leaf style declaring w:val="nil" suppresses the
    // border of its parent style instead of falling through to it.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Bordered">"#,
        r#"<w:name w:val="Bordered"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4"/></w:pBdr></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Plain">"#,
        r#"<w:name w:val="Plain"/><w:basedOn w:val="Bordered"/>"#,
        r#"<w:pPr><w:pBdr><w:bottom w:val="nil"/></w:pBdr></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Plain"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.border_bottom,
        Some(BorderBottom {
            style: BorderStyle::Nil,
            width_eighths: 0,
            space_pt: 0,
            color: None
        })
    );
}

#[test]
fn style_border_color_cascades_to_the_paragraph() {
    // I-02 amendment (T12c): the `w:color` of the style border
    // rides the border through the cascade - D7: an explicit val
    // wins over the `w:themeColor` sitting next to it (the shape
    // every corpus Title border has).
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:color="4F81BD" w:themeColor="accent1"/></w:pBdr></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.border_bottom,
        Some(BorderBottom {
            style: BorderStyle::Single,
            width_eighths: 8,
            space_pt: 4,
            color: Some(Color {
                r: 0x4F,
                g: 0x81,
                b: 0xBD
            })
        })
    );
}

#[test]
fn direct_border_color_wins_over_the_style() {
    // The border is one value: a direct declaration replaces the
    // style one wholesale, its color included.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:color="4F81BD"/></w:pBdr></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/><w:pBdr><w:bottom w:val="dashed" w:sz="12" w:space="2" w:color="365F91"/></w:pBdr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(
        props.border_bottom,
        Some(BorderBottom {
            style: BorderStyle::Dashed,
            width_eighths: 12,
            space_pt: 2,
            color: Some(Color {
                r: 0x36,
                g: 0x5F,
                b: 0x91
            })
        })
    );
}

#[test]
fn border_theme_color_without_val_is_noted() {
    // I-02 amendment (T12c): a border color declared only through
    // `w:themeColor` leaves the color undeclared and noted in the
    // transparency report - the border itself still cascades (it
    // feeds the vertical geometry of R-04 section 4.1).
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:themeColor="accent1"/></w:pBdr></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    let border = props.border_bottom.as_ref().expect("the border cascades");
    assert_eq!(border.style, BorderStyle::Single);
    assert_eq!(border.color, None);
    assert!(
        has_note(styles.report(), &StyleNote::BorderColorThemeWithoutVal),
        "the transparency report must note the theme-only border color"
    );
}

#[test]
fn the_theme_reference_wins_over_the_explicit_ascii() {
    // L-ASCIITHEME (L4-138, `sonda524.py`): inside one `w:rFonts` the
    // theme reference beats the name, in the style and on the run; an
    // unknown reference leaves the name, and so does a level above.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="GeorgiaBody">"#,
        r#"<w:name w:val="GeorgiaBody"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:rFonts w:ascii="Georgia" w:asciiTheme="minorHAnsi"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="GeorgiaBody"/></w:pPr><w:r><w:t>a</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr><w:pStyle w:val="GeorgiaBody"/></w:pPr><w:r><w:rPr><w:rFonts w:ascii="Trebuchet MS"/></w:rPr><w:t>b</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Georgia" w:asciiTheme="majorHAnsi"/></w:rPr><w:t>c</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Georgia" w:asciiTheme="none"/></w:rPr><w:t>d</w:t></w:r></w:p>"#,
        ),
        &base_styles(extra),
    );
    let family = |index| {
        let paragraph = paragraph(&document, index);
        styles
            .resolve_run(paragraph, &paragraph.runs[0])
            .font_family
    };
    assert_eq!(family(0).as_deref(), Some("Cambria"));
    assert_eq!(family(1).as_deref(), Some("Trebuchet MS"));
    assert_eq!(family(2).as_deref(), Some("Calibri"));
    assert_eq!(family(3).as_deref(), Some("Georgia"));
}

#[test]
fn runs_inherit_the_paragraph_style_rpr() {
    // R-01 par. 4.2.3: the paragraph style shapes the runs too.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:rFonts w:asciiTheme="majorHAnsi"/><w:sz w:val="52"/><w:color w:val="17365D"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>titolo</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some("Calibri"));
    assert_eq!(run.font_size, Some(HalfPoints::new(52)));
    assert_eq!(
        run.color,
        Some(docx_model::Color {
            r: 0x17,
            g: 0x36,
            b: 0x5D
        })
    );
}

#[test]
fn character_style_overrides_paragraph_style_for_runs() {
    // R-01 par. 4.2: docDefaults -> paragraph style rPr ->
    // character style rPr -> direct rPr, each level overriding.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Title">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:sz w:val="52"/></w:rPr></w:style>"#,
        r#"<w:style w:type="character" w:styleId="Strong">"#,
        r#"<w:name w:val="Strong"/><w:rPr><w:sz w:val="40"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rStyle w:val="Strong"/></w:rPr><w:t>a</w:t></w:r>"#,
            r#"<w:r><w:rPr><w:rStyle w:val="Strong"/><w:sz w:val="30"/></w:rPr><w:t>b</w:t></w:r>"#,
            r#"<w:r><w:t>c</w:t></w:r>"#,
            r#"</w:p>"#,
        ),
        &base_styles(extra),
    );
    let paragraph = paragraph(&document, 0);
    let character = styles.resolve_run(paragraph, &paragraph.runs[0]);
    assert_eq!(character.font_size, Some(HalfPoints::new(40)));
    let direct = styles.resolve_run(paragraph, &paragraph.runs[1]);
    assert_eq!(direct.font_size, Some(HalfPoints::new(30)));
    let inherited = styles.resolve_run(paragraph, &paragraph.runs[2]);
    assert_eq!(inherited.font_size, Some(HalfPoints::new(52)));
}

#[test]
fn direct_off_overrides_style_on() {
    // R-01 par. 4.5: an explicit off is a value that overrides
    // the style declaration.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="BoldPara">"#,
        r#"<w:name w:val="BoldPara"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:b/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="BoldPara"/></w:pPr><w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.bold, Some(false));
}

#[test]
fn unknown_pstyle_falls_back_to_default_with_note() {
    // R-01 D2: an unknown style reference resolves as if it were
    // absent (default of the type) and is noted, never an error.
    let styles_xml = format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:pPrDefault><w:pPr><w:spacing w:after="200"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/><w:pPr><w:spacing w:after="100"/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        common::W_NS
    );
    let (document, styles) = resolve_parts(
        &wrap_body(r#"<w:p><w:pPr><w:pStyle w:val="Ghost"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#),
        Some(&styles_xml),
        None,
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(100)));
    assert!(has_note(
        styles.report(),
        &StyleNote::UnknownStyleRef {
            style_id: "Ghost".to_owned()
        }
    ));
}

#[test]
fn based_on_cycle_is_cut_with_note() {
    // R-01 D3: a basedOn cycle is truncated at the first repeated
    // style and noted; never an error, never a loop.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="LoopA">"#,
        r#"<w:name w:val="LoopA"/><w:basedOn w:val="LoopB"/>"#,
        r#"<w:pPr><w:spacing w:after="111"/></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="LoopB">"#,
        r#"<w:name w:val="LoopB"/><w:basedOn w:val="LoopA"/>"#,
        r#"<w:pPr><w:spacing w:before="222"/></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="LoopA"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(111)));
    assert_eq!(props.spacing_before, Some(Twips::new(222)));
    assert!(has_note(
        styles.report(),
        &StyleNote::BasedOnCycle {
            style_id: "LoopA".to_owned()
        }
    ));
}

#[test]
fn based_on_missing_parent_truncates_with_note() {
    // R-01 D3: a basedOn pointing at nothing truncates the chain
    // and is noted.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Orphan">"#,
        r#"<w:name w:val="Orphan"/><w:basedOn w:val="Nobody"/>"#,
        r#"<w:pPr><w:spacing w:after="150"/></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Orphan"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(150)));
    assert!(has_note(
        styles.report(),
        &StyleNote::BasedOnMissing {
            style_id: "Orphan".to_owned(),
            parent: "Nobody".to_owned()
        }
    ));
}

#[test]
fn localized_default_style_id_resolves() {
    // R-01 par. 5 (evidence 7.1): the Word dialect of the
    // laundered tier localizes style ids; the default is found
    // through w:default, never through the name.
    let styles_xml = concat!(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:pPrDefault><w:pPr><w:spacing w:after="200"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normale">"#,
        r#"<w:name w:val="Normal"/><w:pPr><w:spacing w:after="120"/></w:pPr></w:style>"#,
        r#"</w:styles>"#,
    );
    let (document, styles) = resolve_parts(
        &wrap_body(r#"<w:p><w:r><w:t>x</w:t></w:r></w:p>"#),
        Some(styles_xml),
        None,
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(120)));
}

#[test]
fn rstyle_through_linked_paragraph_style() {
    // R-01 D4: an rStyle pointing at a paragraph style resolves
    // through the character style it is linked to.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Titolo">"#,
        r#"<w:name w:val="Title"/><w:basedOn w:val="Normal"/><w:link w:val="TitoloCar"/>"#,
        r#"<w:rPr><w:sz w:val="52"/></w:rPr></w:style>"#,
        r#"<w:style w:type="character" w:styleId="TitoloCar">"#,
        r#"<w:name w:val="Title Char"/><w:rPr><w:i/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:rPr><w:rStyle w:val="Titolo"/></w:rPr><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.italic, Some(true));
    // The paragraph style rPr still applies underneath the linked
    // character style.
    assert_eq!(run.font_size, Some(HalfPoints::new(52)));
}

#[test]
fn rstyle_to_wrong_type_is_ignored_with_note() {
    // R-01 D4: an rStyle toward a non-paragraph, non-character
    // style is ignored and noted.
    let extra = concat!(
        r#"<w:style w:type="table" w:styleId="Tabella">"#,
        r#"<w:name w:val="Tabella"/><w:rPr><w:b/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:rPr><w:rStyle w:val="Tabella"/></w:rPr><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.bold, None);
    assert!(has_note(
        styles.report(),
        &StyleNote::WrongStyleType {
            style_id: "Tabella".to_owned()
        }
    ));
}

#[test]
fn numpr_without_numid_yields_no_numbering() {
    // R-01 par. 5 (evidence 7.7): the Subtitle style of the corpus
    // template carries a numPr without numId; LibreOffice renders
    // no marker, so there is no numbering to resolve.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Subtitle">"#,
        r#"<w:name w:val="Subtitle"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:numPr><w:ilvl w:val="1"/></w:numPr></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Subtitle"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.numbering, None);
}

#[test]
fn style_tabs_join_the_direct_ones_in_the_resolution() {
    // C3c (G3, law L-STYLETABS, L4-149): the STYLE tab stops join
    // the direct ones - the TOC entries carry their stops in the
    // toc style (TM1: left 440 + right 9062 dot leader), and
    // LibreOffice honors them (the hermetic merge probes:
    // union by position, the direct declaration wins at the same
    // position, `clear` removes the inherited stop). The old
    // convention (I-03 extension, 9 Nov 2026 - "only the direct
    // stops survive") held only because the corpus never used a
    // tab run through a tabbed style.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Tabbed">"#,
        r#"<w:name w:val="Tabbed"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:tabs><w:tab w:val="center" w:pos="4680"/></w:tabs></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Tabbed"/><w:tabs><w:tab w:val="right" w:pos="9360"/></w:tabs></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.tabs.len(), 2, "the style stop joins the direct one");
    assert_eq!(props.tabs[0].position, Twips::new(4680));
    assert_eq!(props.tabs[1].position, Twips::new(9360));
    assert_eq!(
        dropped_count(styles.report(), &Property::Other("w:tabs".to_owned())),
        None,
        "the style tabs are no longer dropped"
    );
}

#[test]
fn style_only_tabs_drive_the_paragraph() {
    // The L4-149 shape: the entry declares NO direct tabs - the
    // stops come from the style alone (probe `style-only`: LO
    // renders the left stop and the dot leader exactly there).
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="TocEntry">"#,
        r#"<w:name w:val="toc 1"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:tabs>"#,
        r#"<w:tab w:val="left" w:pos="440"/>"#,
        r#"<w:tab w:val="right" w:leader="dot" w:pos="9062"/>"#,
        r#"</w:tabs></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="TocEntry"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.tabs.len(), 2);
    assert_eq!(props.tabs[0].position, Twips::new(440));
    assert_eq!(props.tabs[0].alignment, docx_model::TabAlignment::Left);
    assert_eq!(props.tabs[1].position, Twips::new(9062));
    assert_eq!(props.tabs[1].alignment, docx_model::TabAlignment::Right);
    assert_eq!(
        props.tabs[1].leader,
        Some(docx_model::TabLeader::Dots),
        "the style leader survives"
    );
}

#[test]
fn direct_wins_at_the_same_tab_position() {
    // Probe `same-pos-direct-wins`: the direct stop at the same
    // position replaces the style one (the direct dot leader
    // shows, the style plain does not).
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Tabbed">"#,
        r#"<w:name w:val="Tabbed"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:tabs><w:tab w:val="right" w:pos="5000"/></w:tabs></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Tabbed"/><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="5000"/></w:tabs></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.tabs.len(), 1, "same position merges, never doubles");
    assert_eq!(props.tabs[0].leader, Some(docx_model::TabLeader::Dots));
}

#[test]
fn clear_removes_the_inherited_tab_stop() {
    // Probe `clear-removes`: a direct `clear` removes the style
    // stop at that position - the surviving stops drive the line.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Tabbed">"#,
        r#"<w:name w:val="Tabbed"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:tabs>"#,
        r#"<w:tab w:val="right" w:pos="5000"/>"#,
        r#"<w:tab w:val="right" w:pos="8000"/>"#,
        r#"</w:tabs></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Tabbed"/><w:tabs><w:tab w:val="clear" w:pos="5000"/></w:tabs></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.tabs.len(), 1, "the cleared stop is gone");
    assert_eq!(props.tabs[0].position, Twips::new(8000));
}

#[test]
fn missing_styles_part_resolves_directs_only() {
    // I-03: parts absent => no error, direct properties only, and
    // the report carries the note (StyleNote::StylesPartMissing,
    // ratified 9 Nov 2026).
    let bytes = bare_docx(&wrap_body(
        r#"<w:p><w:pPr><w:spacing w:after="50"/></w:pPr><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>x</w:t></w:r></w:p>"#,
    ));
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(50)));
    assert_eq!(props.spacing_before, None);
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_size, Some(HalfPoints::new(24)));
    assert_eq!(run.font_family, None);
    assert!(has_note(styles.report(), &StyleNote::StylesPartMissing));
}

#[test]
fn theme_unresolved_slot_is_noted() {
    // R-01 par. 4.4: a theme reference whose theme slot is empty
    // leaves the font undeclared and is noted per slot.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Themed">"#,
        r#"<w:name w:val="Themed"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:rFonts w:asciiTheme="majorHAnsi"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_parts(
        &wrap_body(
            r#"<w:p><w:pPr><w:pStyle w:val="Themed"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        ),
        Some(&base_styles(extra)),
        Some(common::EMPTY_THEME),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family, None);
    assert!(has_note(
        styles.report(),
        &StyleNote::ThemeFontUnresolved {
            slot: ThemeSlot::Ascii
        }
    ));
}

#[test]
fn direct_font_theme_reference_resolves_against_theme() {
    // R-01 par. 4.4 (I-02 amendment): the theme reference of a
    // direct rPr crosses the parser and resolves here; the
    // reference is consumed (font_family set, font_theme cleared).
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:rPr><w:rFonts w:asciiTheme="majorHAnsi"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
        &base_styles(""),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some("Calibri"));
    assert_eq!(run.font_theme, None);
}

#[test]
fn major_bidi_empty_cs_slot_resolves_to_the_empty_family() {
    // L-EMPTYFONT (G3, TMP/g3/diag-render verbale L2): a run whose
    // ascii slot references the complex-script theme slot while the
    // theme DECLARES it empty (a:cs typeface="") resolves to the
    // EMPTY NAME, not to an unresolved slot - LibreOffice renders
    // such runs from its empty-name fallback (Liberation Serif
    // regular / Bodoni MT Black bold, the store's measured rows),
    // measured on the L2-035 golden where the w:ascii="" mutant is
    // identical to the original. The reference is consumed like any
    // other resolution.
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:rPr><w:rFonts w:asciiTheme="majorBidi"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
        &base_styles(""),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some(""));
    assert_eq!(run.font_theme, None);
    assert!(
        !styles
            .report()
            .notes
            .iter()
            .any(|note| matches!(note, StyleNote::ThemeFontUnresolved { .. })),
        "the declared-empty cs slot resolves to a name, it is not unresolved"
    );
}

#[test]
fn duplicate_default_first_wins_with_note() {
    // R-01 D3: two defaults of the same type - the first in
    // document order wins, and the report notes it.
    let styles_xml = concat!(
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:pPrDefault><w:pPr><w:spacing w:after="200"/></w:pPr></w:pPrDefault></w:docDefaults>"#,
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="First">"#,
        r#"<w:name w:val="First"/><w:pPr><w:spacing w:after="100"/></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Second">"#,
        r#"<w:name w:val="Second"/><w:pPr><w:spacing w:after="999"/></w:pPr></w:style>"#,
        r#"</w:styles>"#,
    );
    let (document, styles) = resolve_parts(
        &wrap_body(r#"<w:p><w:r><w:t>x</w:t></w:r></w:p>"#),
        Some(styles_xml),
        None,
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(100)));
    assert!(has_note(
        styles.report(),
        &StyleNote::DuplicateDefault {
            style_type: StyleType::Paragraph
        }
    ));
}

#[test]
fn duplicate_style_id_first_wins_with_note() {
    // Two styles sharing one id: the first in document order wins
    // and the report notes the duplicate.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Dup">"#,
        r#"<w:name w:val="Dup first"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:after="100"/></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Dup">"#,
        r#"<w:name w:val="Dup second"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:spacing w:after="999"/></w:pPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Dup"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let props = styles.resolve_paragraph(paragraph(&document, 0));
    assert_eq!(props.spacing_after, Some(Twips::new(100)));
    assert!(has_note(
        styles.report(),
        &StyleNote::DuplicateStyleId {
            style_id: "Dup".to_owned()
        }
    ));
}

#[test]
fn font_slot_divergence_is_noted() {
    // R-01 D5: the hAnsi/eastAsia/cs slots are resolved
    // internally but not carried by the vocabulary; a divergence
    // from the ascii slot is a note.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Divergent">"#,
        r#"<w:name w:val="Divergent"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:rFonts w:ascii="Ari" w:hAnsi="Bet"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Divergent"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.font_family.as_deref(), Some("Ari"));
    assert!(has_note(
        styles.report(),
        &StyleNote::FontSlotDivergence {
            slot: ThemeSlot::HAnsi
        }
    ));
}

#[test]
fn underline_none_is_noted_and_declared_off() {
    // R-01 D8: u val="none" is declared off; the style-level
    // declaration is noted by the resolver.
    let extra = concat!(
        r#"<w:style w:type="character" w:styleId="Quiet">"#,
        r#"<w:name w:val="Quiet"/><w:rPr><w:u w:val="none"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:r><w:rPr><w:rStyle w:val="Quiet"/></w:rPr><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.underline, Some(UnderlineStyle::None));
    assert!(has_note(styles.report(), &StyleNote::UnderlineNone));
}

#[test]
fn theme_color_without_val_is_noted() {
    // R-01 D7: a color declared only through themeColor leaves the
    // color undeclared and is noted.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="ThemedColor">"#,
        r#"<w:name w:val="ThemedColor"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:color w:themeColor="accent1"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="ThemedColor"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.color, None);
    assert!(has_note(styles.report(), &StyleNote::ColorThemeWithoutVal));
}

#[test]
fn resolution_is_deterministic() {
    // I-03 invariant: same Styles, same input, same output - the
    // resolution is pure and carries no mutable state.
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Normal"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(""),
    );
    let paragraph = paragraph(&document, 0);
    let first = styles.resolve_paragraph(paragraph);
    let second = styles.resolve_paragraph(paragraph);
    assert_eq!(first, second);
    let run_first = styles.resolve_run(paragraph, &paragraph.runs[0]);
    let run_second = styles.resolve_run(paragraph, &paragraph.runs[0]);
    assert_eq!(run_first, run_second);
}

#[test]
fn dropped_properties_are_counted_on_the_closure() {
    // R-01 D6/D9 + I-03 extension: the declarations the cascade
    // drops are counted on the closure of the document references
    // (docDefaults + referenced styles + ancestors).
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Kerned">"#,
        r#"<w:name w:val="Kerned"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:kern w:val="28"/><w:sz w:val="40"/><w:szCs w:val="40"/><w:spacing w:val="5"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Kerned"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let report = styles.report();
    // docDefaults szCs 22 + Kerned szCs 40: G3 SCRIPT-COMPLESSI
    // (law L-SIZCS) - the complex-script twins left the dropped
    // epilogue for the cascade (font_size_cs), the kern/spacing
    // precedent's shape, so the closure counts none of them and the
    // Kerned style resolves szCs onto the run instead.
    assert_eq!(dropped_count(report, &Property::ComplexScriptVariant), None);
    // T12e (13 Nov 2026): w:kern and the run w:spacing left the
    // dropped epilogue - they are modeled in the cascade now, so the
    // Kerned style resolves them onto the run instead of counting
    // them.
    let paragraph = paragraph(&document, 0);
    let props = styles.resolve_run(paragraph, &paragraph.runs[0]);
    assert_eq!(props.kern, Some(28));
    assert_eq!(props.tracking, Some(5));
    assert_eq!(props.font_size_cs, Some(HalfPoints::new(40)));
    assert_eq!(dropped_count(report, &Property::Language), Some(1));
}

#[test]
fn underline_and_vertalign_map_through_the_cascade() {
    // The resolved run carries the vocabulary values of the style
    // chain (R-01 par. 4.5) - a sanity check that the character
    // formatting survives the merge, not just the defaults.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Marked">"#,
        r#"<w:name w:val="Marked"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:rPr><w:u w:val="single"/><w:vertAlign w:val="superscript"/></w:rPr></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Marked"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    let run = styles.resolve_run(paragraph(&document, 0), &paragraph(&document, 0).runs[0]);
    assert_eq!(run.underline, Some(UnderlineStyle::Single));
    assert_eq!(run.vert_align, Some(VertAlign::Superscript));
}

#[test]
fn style_keep_lines_flows_into_resolution() {
    // I-02 amendment (T11b): a style-declared w:keepLines travels
    // the cascade onto the styled paragraph (the corpus shape:
    // Heading1-9 carry it in every document). The Plain control
    // style stays off.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Keep">"#,
        r#"<w:name w:val="Keep"/><w:basedOn w:val="Normal"/>"#,
        r#"<w:pPr><w:keepLines/></w:pPr></w:style>"#,
        r#"<w:style w:type="paragraph" w:styleId="Plain">"#,
        r#"<w:name w:val="Plain"/><w:basedOn w:val="Normal"/></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Keep"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    assert!(styles.resolve_paragraph(paragraph(&document, 0)).keep_lines);
}

#[test]
fn style_without_keep_lines_stays_off() {
    // Control: the Plain style resolves keep_lines false - the flag
    // is not injected by the cascade machinery itself.
    let extra = concat!(
        r#"<w:style w:type="paragraph" w:styleId="Plain">"#,
        r#"<w:name w:val="Plain"/><w:basedOn w:val="Normal"/></w:style>"#,
    );
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:pStyle w:val="Plain"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(extra),
    );
    assert!(!styles.resolve_paragraph(paragraph(&document, 0)).keep_lines);
}

#[test]
fn direct_keep_lines_without_style_resolves_on() {
    // Direct declaration on an unstyled paragraph: the parser feeds
    // the flag, the resolution passes it through.
    let (document, styles) = resolve_with(
        r#"<w:p><w:pPr><w:keepLines/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#,
        &base_styles(""),
    );
    assert!(styles.resolve_paragraph(paragraph(&document, 0)).keep_lines);
}

#[test]
fn an_automatic_color_clears_the_inherited_one() {
    // Law L-AUTOCOLOR (R-36): `auto` in a style is a declaration. It
    // drops the parent's color, and a style above it may set one again.
    let style = |id: &str, parent: &str, rpr: &str| {
        format!(
            r#"<w:style w:type="paragraph" w:styleId="{id}"><w:name w:val="{id}"/><w:basedOn w:val="{parent}"/><w:rPr>{rpr}</w:rPr></w:style>"#
        )
    };
    let styles = base_styles(&format!(
        "{}{}{}{}",
        style("Blue", "Normal", r#"<w:color w:val="2F5496"/>"#),
        style("Auto", "Blue", r#"<w:color w:val="auto"/>"#),
        style("Child", "Auto", "<w:b/>"),
        style("Red", "Auto", r#"<w:color w:val="FF0000"/>"#),
    ));
    let color = |id: &str| {
        let (document, styles) = resolve_with(
            &format!(
                r#"<w:p><w:pPr><w:pStyle w:val="{id}"/></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#
            ),
            &styles,
        );
        let paragraph = paragraph(&document, 0);
        styles.resolve_run(paragraph, &paragraph.runs[0]).color
    };
    assert!(color("Blue").is_some());
    assert_eq!(color("Auto"), None);
    assert_eq!(color("Child"), None);
    assert_eq!(
        color("Red"),
        Some(Color {
            r: 0xFF,
            g: 0,
            b: 0
        })
    );
}

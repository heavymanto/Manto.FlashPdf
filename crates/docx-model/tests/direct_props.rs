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

//! L1 tests of the direct paragraph and run properties (task T08,
//! rule R-01 par. 4.5): the parser fills `ParagraphProps` and
//! `RunProps` with what `document.xml` declares, verbatim. The
//! cascade (docDefaults, style chains, theme) belongs to
//! `docx-styles` (I-03) and has its own tests; here only the
//! declared values and their parse semantics.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{
    Alignment, Block, BorderBottom, BorderStyle, Color, Document, Indent, LineSpacing,
    NumberingRef, Run, ThemeFontKind, UnderlineStyle, VertAlign,
};
use mantoconvert_units::{HalfPoints, Twips};
use ooxml_pkg::Package;

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn paragraph(document: &Document, index: usize) -> &docx_model::Paragraph {
    let Block::Paragraph(paragraph) = &document.sections[0].body[index] else {
        panic!("block {index} is not a paragraph");
    };
    paragraph
}

fn run(document: &Document, paragraph_index: usize, run_index: usize) -> &Run {
    &paragraph(document, paragraph_index).runs[run_index]
}

fn skipped_count(document: &Document, name: &str) -> Option<usize> {
    document
        .skipped_elements()
        .iter()
        .find(|element| element.element == name)
        .map(|element| element.count)
}

#[test]
fn paragraph_jc_maps_to_alignment() {
    let document = parse_body(
        r#"<w:p><w:pPr><w:jc w:val="left"/></w:pPr></w:p><w:p><w:pPr><w:jc w:val="center"/></w:pPr></w:p><w:p><w:pPr><w:jc w:val="right"/></w:pPr></w:p><w:p><w:pPr><w:jc w:val="both"/></w:pPr></w:p><w:p><w:pPr><w:jc w:val="distribute"/></w:pPr></w:p>"#,
    );
    assert_eq!(
        paragraph(&document, 0).props.alignment,
        Some(Alignment::Left)
    );
    assert_eq!(
        paragraph(&document, 1).props.alignment,
        Some(Alignment::Center)
    );
    assert_eq!(
        paragraph(&document, 2).props.alignment,
        Some(Alignment::Right)
    );
    assert_eq!(
        paragraph(&document, 3).props.alignment,
        Some(Alignment::Justify)
    );
    assert_eq!(
        paragraph(&document, 4).props.alignment,
        Some(Alignment::Distribute)
    );
}

#[test]
fn paragraph_without_jc_has_no_alignment() {
    let document = parse_body(r#"<w:p><w:r><w:t>x</w:t></w:r></w:p>"#);
    assert_eq!(paragraph(&document, 0).props.alignment, None);
}

#[test]
fn paragraph_spacing_before_after_in_twips() {
    let document =
        parse_body(r#"<w:p><w:pPr><w:spacing w:before="360" w:after="120"/></w:pPr></w:p>"#);
    let props = &paragraph(&document, 0).props;
    assert_eq!(props.spacing_before, Some(Twips::new(360)));
    assert_eq!(props.spacing_after, Some(Twips::new(120)));
}

#[test]
fn paragraph_line_spacing_rules() {
    let document = parse_body(
        r#"<w:p><w:pPr><w:spacing w:line="276" w:lineRule="auto"/></w:pPr></w:p><w:p><w:pPr><w:spacing w:line="240" w:lineRule="auto"/></w:pPr></w:p><w:p><w:pPr><w:spacing w:line="280" w:lineRule="exact"/></w:pPr></w:p><w:p><w:pPr><w:spacing w:line="300" w:lineRule="atLeast"/></w:pPr></w:p>"#,
    );
    assert_eq!(
        paragraph(&document, 0).props.line_spacing,
        Some(LineSpacing::Multiple(276.0 / 240.0))
    );
    assert_eq!(
        paragraph(&document, 1).props.line_spacing,
        Some(LineSpacing::Multiple(1.0))
    );
    assert_eq!(
        paragraph(&document, 2).props.line_spacing,
        Some(LineSpacing::Exact(Twips::new(280)))
    );
    assert_eq!(
        paragraph(&document, 3).props.line_spacing,
        Some(LineSpacing::AtLeast(Twips::new(300)))
    );
}

#[test]
fn paragraph_indent_fields() {
    let document = parse_body(
        r#"<w:p><w:pPr><w:ind w:left="720" w:right="360" w:firstLine="240" w:hanging="480"/></w:pPr></w:p>"#,
    );
    assert_eq!(
        paragraph(&document, 0).props.indent,
        Some(Indent {
            left: Some(Twips::new(720)),
            right: Some(Twips::new(360)),
            first_line: Some(Twips::new(240)),
            hanging: Some(Twips::new(480)),
        })
    );
}

#[test]
fn paragraph_boolean_flags() {
    let document = parse_body(
        r#"<w:p><w:pPr><w:contextualSpacing/><w:pageBreakBefore/><w:keepNext/><w:widowControl/></w:pPr></w:p>"#,
    );
    let props = &paragraph(&document, 0).props;
    assert_eq!(props.contextual_spacing, Some(true));
    assert_eq!(props.page_break_before, Some(true));
    assert!(props.keep_with_next);
    assert_eq!(props.widow_control, Some(true));
}

#[test]
fn paragraph_widow_control_explicit_off() {
    // R-01 par. 4.5: an explicit "off" is a value, distinct from
    // absence (f-06 p[9] exercises this in the corpus).
    let document = parse_body(r#"<w:p><w:pPr><w:widowControl w:val="0"/></w:pPr></w:p>"#);
    assert_eq!(paragraph(&document, 0).props.widow_control, Some(false));
}

#[test]
fn paragraph_page_break_before_explicit_off_is_a_value() {
    // L-PBB-DIRECT (G3 batch 15, `TMP\g3\diag-c8\verbale.md`
    // par. 1): an explicit off is a value, distinct from absence -
    // the direct `w:val="0"` Word writes on the first part after
    // the document start must survive the vocabulary to suppress a
    // style-declared break (the L4-105 "Index" shape). A plain
    // `bool` flattens it into "absent" and the cascade's OR merge
    // lets the style's on win.
    let document = parse_body(r#"<w:p><w:pPr><w:pageBreakBefore w:val="0"/></w:pPr></w:p>"#);
    assert_eq!(paragraph(&document, 0).props.page_break_before, Some(false));
}

#[test]
fn paragraph_page_break_before_on_and_absent() {
    // Pins of the vocabulary's other two states (the same contract
    // as `w:widowControl`, R-01 par. 4.5).
    let on = parse_body(r#"<w:p><w:pPr><w:pageBreakBefore/></w:pPr></w:p>"#);
    assert_eq!(paragraph(&on, 0).props.page_break_before, Some(true));
    let absent = parse_body(r#"<w:p/>"#);
    assert_eq!(paragraph(&absent, 0).props.page_break_before, None);
}

#[test]
fn paragraph_contextual_spacing_explicit_off_is_a_value() {
    // L-CTX-BEFORE (G3 batch 16, `TMP\g3\consentement\verbale.md`
    // law D1, the L-PBB-DIRECT pattern): an explicit off is a
    // value, distinct from absence - the direct `w:val="0"` the
    // Consentement form writes on the ListParagraph paragraphs
    // [89]/[91] must survive the vocabulary to switch the resolved
    // flag off under a style-declared on. A plain `bool` flattens
    // it into "absent" and the cascade's OR merge lets the style's
    // on win (mutC-MC byte-identical, `mut\mut-report.txt`).
    let document = parse_body(r#"<w:p><w:pPr><w:contextualSpacing w:val="0"/></w:pPr></w:p>"#);
    assert_eq!(
        paragraph(&document, 0).props.contextual_spacing,
        Some(false)
    );
}

#[test]
fn paragraph_contextual_spacing_on_and_absent() {
    // Pins of the vocabulary's other two states (the `w:widowControl`
    // contract, R-01 par. 4.5).
    let on = parse_body(r#"<w:p><w:pPr><w:contextualSpacing/></w:pPr></w:p>"#);
    assert_eq!(paragraph(&on, 0).props.contextual_spacing, Some(true));
    let absent = parse_body(r#"<w:p/>"#);
    assert_eq!(paragraph(&absent, 0).props.contextual_spacing, None);
}

#[test]
fn paragraph_autospacing_attributes() {
    // ERRATA L-LISTSPACING (`TMP\g3\lsp-errata\verbale-passo0.md`):
    // the autospacing attributes of `w:spacing` enter the vocabulary
    // as Option<bool> - Some means PRESENT, the value is carried for
    // the record (LibreOffice ignores it for the list boundary: "0"
    // activates the auto mode too, matrix auto0-both == auto1-both).
    // The L1-012 signature: both attributes declared with value 0.
    let document = parse_body(
        r#"<w:p><w:pPr><w:spacing w:before="120" w:beforeAutospacing="0" w:after="120" w:afterAutospacing="0" w:line="276" w:lineRule="auto"/></w:pPr></w:p>"#,
    );
    let props = &paragraph(&document, 0).props;
    assert_eq!(props.before_autospacing, Some(false));
    assert_eq!(props.after_autospacing, Some(false));
    assert_eq!(props.spacing_before, Some(Twips::new(120)));
    assert_eq!(props.spacing_after, Some(Twips::new(120)));
}

#[test]
fn paragraph_autospacing_absent_is_none() {
    // L4-096 signature: a plain `w:spacing` without the autospacing
    // attributes - None, the mode stays off and the declared terms
    // apply at every boundary (the errata's whole point).
    let document = parse_body(
        r#"<w:p><w:pPr><w:spacing w:after="160" w:line="288" w:lineRule="auto"/></w:pPr></w:p>"#,
    );
    let props = &paragraph(&document, 0).props;
    assert_eq!(props.before_autospacing, None);
    assert_eq!(props.after_autospacing, None);
}

#[test]
fn paragraph_without_flags_has_nothing_set() {
    let document = parse_body(r#"<w:p/>"#);
    let props = &paragraph(&document, 0).props;
    assert_eq!(props.contextual_spacing, None);
    assert_eq!(props.page_break_before, None);
    assert!(!props.keep_with_next);
    assert_eq!(props.widow_control, None);
}

#[test]
fn paragraph_numbering_reference() {
    let document = parse_body(
        r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="2"/></w:numPr></w:pPr></w:p>"#,
    );
    assert_eq!(
        paragraph(&document, 0).props.numbering,
        Some(NumberingRef {
            num_id: 2,
            level: 1
        })
    );
}

#[test]
fn paragraph_mark_rpr_is_parsed() {
    // I-02 amendment (T28m, law M1): the paragraph-mark rPr enters
    // the vocabulary as the paragraph's mark run - the metrics of
    // an empty paragraph's line. No longer counted as skipped (the
    // R-01 D10 deferral is closed; `mark_rpr.rs` owns the field).
    let document =
        parse_body(r#"<w:p><w:pPr><w:rPr><w:b/></w:rPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#);
    let mark = paragraph(&document, 0)
        .mark
        .as_ref()
        .expect("the paragraph-mark rPr parses");
    assert_eq!(mark.props.bold, Some(true));
    assert_eq!(skipped_count(&document, "w:pPr/w:rPr"), None);
}

#[test]
fn unrepresentable_ppr_children_are_counted() {
    // R-01 D9: declared but not representable direct properties
    // are counted, never silent. (`w:pBdr` left this list in T11a:
    // its bottom side is parsed, `w:keepLines` in T11b - both have
    // their own tests below.)
    let document =
        parse_body(r#"<w:p><w:pPr><w:outlineLvl w:val="0"/><w:jc w:val="center"/></w:pPr></w:p>"#);
    assert_eq!(skipped_count(&document, "w:outlineLvl"), Some(1));
    assert_eq!(
        paragraph(&document, 0).props.alignment,
        Some(Alignment::Center)
    );
}

#[test]
fn keep_lines_is_parsed() {
    // I-02 amendment (T11b): `w:keepLines` enters the vocabulary
    // and feeds the paginator's whole-paragraph withdrawal (R-12
    // D7, already ratified). No longer counted as skipped.
    let document = parse_body(r#"<w:p><w:pPr><w:keepLines/><w:jc w:val="center"/></w:pPr></w:p>"#);
    assert!(paragraph(&document, 0).props.keep_lines);
    assert_eq!(skipped_count(&document, "w:keepLines"), None);
}

#[test]
fn keep_lines_explicit_off_is_false() {
    // The flag is a plain bool like `keep_with_next`: an explicit
    // off parses as false (turning a chain declaration off is not
    // representable - declared T08 limitation, OR merge).
    let document = parse_body(r#"<w:p><w:pPr><w:keepLines w:val="0"/></w:pPr></w:p>"#);
    assert!(!paragraph(&document, 0).props.keep_lines);
    assert_eq!(skipped_count(&document, "w:keepLines"), None);
}

#[test]
fn pbdr_bottom_is_parsed() {
    // I-02 amendment (T11a, R-04 section 4.1 errata): the bottom
    // paragraph border feeds the paragraph-boundary step. This is
    // the Title-style declaration of the corpus template (the
    // +5.00 pt of the Title->body boundary: space 4 pt + sz 8/8
    // pt); since T12c the color rides too (D7: an explicit val
    // wins).
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="single" w:sz="8" w:space="4" w:color="4F81BD"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(
        paragraph(&document, 0).props.border_bottom,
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
    assert_eq!(skipped_count(&document, "w:pBdr"), None);
}

#[test]
fn pbdr_top_is_parsed() {
    // L-SSIM-136-P41 (L-BORDERTOP, I-02 amendment pending
    // ratification): the top paragraph border feeds the
    // paragraph-boundary step of the arriving side. A direct
    // `w:pBdr/w:top` must reach `ParagraphProps::border_top`.
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:top w:val="single" w:sz="4" w:space="1" w:color="auto"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(
        paragraph(&document, 0).props.border_top,
        Some(BorderBottom {
            style: BorderStyle::Single,
            width_eighths: 4,
            space_pt: 1,
            color: None
        })
    );
}

#[test]
fn pbdr_side_borders_are_parsed() {
    // L-PBDRSIDE (R-26, I-02 amendment of 25 Dec 2026): the left and
    // right sides are modeled like the bottom and nothing is counted.
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:top w:val="single" w:sz="4" w:space="1"/><w:left w:val="single" w:sz="4" w:space="1"/><w:bottom w:val="double" w:sz="4" w:space="0"/><w:right w:val="single" w:sz="4" w:space="1"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(
        paragraph(&document, 0).props.border_bottom,
        Some(BorderBottom {
            style: BorderStyle::Double,
            width_eighths: 4,
            space_pt: 0,
            color: None
        })
    );
    assert_eq!(skipped_count(&document, "w:pBdr/w:top"), None);
    let side = Some(Box::new(BorderBottom {
        style: BorderStyle::Single,
        width_eighths: 4,
        space_pt: 1,
        color: None,
    }));
    assert_eq!(paragraph(&document, 0).props.border_left, side);
    assert_eq!(paragraph(&document, 0).props.border_right, side);
    assert_eq!(skipped_count(&document, "w:pBdr/w:left"), None);
    assert_eq!(skipped_count(&document, "w:pBdr/w:right"), None);
    assert_eq!(skipped_count(&document, "w:pBdr"), None);
}

#[test]
fn pbdr_without_bottom_parses_no_border() {
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:top w:val="single" w:sz="4" w:space="1"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(paragraph(&document, 0).props.border_bottom, None);
    assert_eq!(skipped_count(&document, "w:pBdr/w:top"), None);
}

#[test]
fn pbdr_nil_and_unknown_values_and_missing_attributes() {
    // "nil" is the explicit no-border (it must survive the cascade
    // as a value, not an absence, R-01 par. 4.5); anything unknown
    // is preserved raw; a missing w:sz or w:space defaults to zero
    // (both attributes are optional in the schema).
    let document =
        parse_body(r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="nil"/></w:pBdr></w:pPr></w:p>"#);
    assert_eq!(
        paragraph(&document, 0).props.border_bottom,
        Some(BorderBottom {
            style: BorderStyle::Nil,
            width_eighths: 0,
            space_pt: 0,
            color: None
        })
    );
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:bottom w:val="wave" w:sz="4"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(
        paragraph(&document, 0).props.border_bottom,
        Some(BorderBottom {
            style: BorderStyle::Other("wave".to_owned()),
            width_eighths: 4,
            space_pt: 0,
            color: None
        })
    );
}

#[test]
fn pbdr_bottom_without_val_is_counted() {
    // `w:val` is required by the schema; a side that cannot say
    // what it is cannot become a border: counted, never silent.
    let document = parse_body(
        r#"<w:p><w:pPr><w:pBdr><w:bottom w:sz="8" w:space="4"/></w:pBdr></w:pPr></w:p>"#,
    );
    assert_eq!(paragraph(&document, 0).props.border_bottom, None);
    assert_eq!(skipped_count(&document, "w:pBdr/w:bottom"), Some(1));
}

#[test]
fn pbdr_empty_element_carries_nothing() {
    let document = parse_body(r#"<w:p><w:pPr><w:pBdr/></w:pPr></w:p>"#);
    assert_eq!(paragraph(&document, 0).props.border_bottom, None);
    assert_eq!(skipped_count(&document, "w:pBdr"), None);
}

#[test]
fn run_rstyle_is_captured() {
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:rStyle w:val="Strong"/></w:rPr><w:t>x</w:t></w:r></w:p>"#,
    );
    assert_eq!(run(&document, 0, 0).style_id.as_deref(), Some("Strong"));
}

#[test]
fn run_bold_and_italic_on_and_off() {
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:b/></w:rPr><w:t>a</w:t></w:r><w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t>b</w:t></w:r><w:r><w:rPr><w:i/></w:rPr><w:t>c</w:t></w:r><w:r><w:t>d</w:t></w:r></w:p>"#,
    );
    assert_eq!(run(&document, 0, 0).props.bold, Some(true));
    assert_eq!(run(&document, 0, 1).props.bold, Some(false));
    assert_eq!(run(&document, 0, 2).props.italic, Some(true));
    assert_eq!(run(&document, 0, 3).props.bold, None);
    assert_eq!(run(&document, 0, 3).props.italic, None);
}

#[test]
fn run_underline_styles() {
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:u w:val="single"/></w:rPr><w:t>a</w:t></w:r><w:r><w:rPr><w:u w:val="wavy"/></w:rPr><w:t>b</w:t></w:r></w:p>"#,
    );
    assert_eq!(
        run(&document, 0, 0).props.underline,
        Some(UnderlineStyle::Single)
    );
    assert_eq!(
        run(&document, 0, 1).props.underline,
        Some(UnderlineStyle::Wavy)
    );
}

#[test]
fn run_font_size_in_half_points() {
    let document =
        parse_body(r#"<w:p><w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>a</w:t></w:r></w:p>"#);
    assert_eq!(
        run(&document, 0, 0).props.font_size,
        Some(HalfPoints::new(24))
    );
}

#[test]
fn run_font_family_explicit() {
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Georgia" w:hAnsi="Georgia"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
    );
    assert_eq!(
        run(&document, 0, 0).props.font_family.as_deref(),
        Some("Georgia")
    );
}

#[test]
fn run_font_theme_reference_is_captured() {
    // R-01 par. 4.4 (I-02 amendment, 9 Nov 2026): a direct theme
    // reference of the ascii slot crosses the parser and is
    // resolved against the theme by docx-styles. The explicit
    // w:ascii still wins over the theme reference (D1).
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:rFonts w:asciiTheme="minorHAnsi"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
    );
    assert_eq!(
        run(&document, 0, 0).props.font_theme,
        Some(ThemeFontKind::MinorHAnsi)
    );
}

#[test]
fn run_color_hex() {
    let document =
        parse_body(r#"<w:p><w:r><w:rPr><w:color w:val="C0504D"/></w:rPr><w:t>a</w:t></w:r></w:p>"#);
    assert_eq!(
        run(&document, 0, 0).props.color,
        Some(Color {
            r: 0xC0,
            g: 0x50,
            b: 0x4D
        })
    );
}

#[test]
fn run_highlight_named_color() {
    // R-01 par. 4.5: ST_HighlightColor names map to the Word
    // palette (the corpus exercises "yellow" in f-03).
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:highlight w:val="yellow"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
    );
    assert_eq!(
        run(&document, 0, 0).props.highlight,
        Some(Color {
            r: 0xFF,
            g: 0xFF,
            b: 0x00
        })
    );
}

#[test]
fn run_vert_align() {
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:vertAlign w:val="subscript"/></w:rPr><w:t>a</w:t></w:r><w:r><w:rPr><w:vertAlign w:val="superscript"/></w:rPr><w:t>b</w:t></w:r></w:p>"#,
    );
    assert_eq!(
        run(&document, 0, 0).props.vert_align,
        Some(VertAlign::Subscript)
    );
    assert_eq!(
        run(&document, 0, 1).props.vert_align,
        Some(VertAlign::Superscript)
    );
}

#[test]
fn unrepresentable_rpr_children_are_counted() {
    // R-01 D6/D9: complex-script variants and other declared
    // but unrepresentable run properties are counted. Since T12e
    // (I-02 amendment, 13 Nov 2026) `w:kern` is parsed into
    // `RunProps.kern` instead: the raw value survives (here 28)
    // and nothing lands in the skipped epilogue. G3
    // SCRIPT-COMPLESSI (law L-SIZCS) did the same to `w:bCs` and
    // `w:szCs`: the complex-script twins parse into `RunProps`
    // (bold_cs, font_size_cs) and leave the skipped epilogue too -
    // the re-pin of the same shape as the kern precedent.
    let document = parse_body(
        r#"<w:p><w:r><w:rPr><w:b/><w:bCs/><w:sz w:val="24"/><w:szCs w:val="24"/><w:kern w:val="28"/></w:rPr><w:t>a</w:t></w:r></w:p>"#,
    );
    let props = &run(&document, 0, 0).props;
    assert_eq!(props.bold, Some(true));
    assert_eq!(props.font_size, Some(HalfPoints::new(24)));
    assert_eq!(props.kern, Some(28));
    assert_eq!(props.bold_cs, Some(true));
    assert_eq!(props.font_size_cs, Some(HalfPoints::new(24)));
    assert_eq!(skipped_count(&document, "w:bCs"), None);
    assert_eq!(skipped_count(&document, "w:szCs"), None);
    assert_eq!(skipped_count(&document, "w:kern"), None);
}

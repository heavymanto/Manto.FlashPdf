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

//! L1 tests of the strict-OOXML measurement vocabulary (DOCX-NEW
//! campaign, causa 7 ANNIDAMENTO, law L-UMASURE - the L5-77 golden):
//! the strict flavor writes its lengths as ST_UniversalMeasure
//! values with a unit suffix (`612pt`, `155.85pt`) instead of bare
//! twip integers, and its `w:ind` uses the `w:start`/`w:end`
//! synonyms of `w:left`/`w:right`. ECMA-376 Part 1 §22.9.2.15
//! admits mm/cm/in/pt/pc; the conversion is the unit factor to
//! twips, rounded to the nearest integer (`612pt` = 12240 twips =
//! the Letter page, `155.85pt` = 3117 twips). The transitional
//! attribute wins when both spellings appear (`left` over `start`).
//!
//! Census (`TMP\docx-new\passo0_c7_units.py`): 191 suffixed values
//! over L5-77 ONLY, zero in every certified corpus (byte-immune by
//! construction). Today the first suffixed attribute fails the
//! whole part parse as invalid XML (the integer-only
//! `attribute_twips`), and `w:start` indents drop silently.

mod common;

use common::{PACKAGE_RELS, zip_bytes};
use docx_model::{Block, Document, LineSpacing, TableWidth, parse};
use ooxml_pkg::Package;

/// Parse a document whose body inner XML is `inner`.
fn parse_body(inner: &str) -> Document {
    let document = common::wrap_body(inner);
    let entries: Vec<(&str, &[u8])> = vec![
        ("[Content_Types].xml", common::CONTENT_TYPES.as_bytes()),
        ("_rels/.rels", PACKAGE_RELS.as_bytes()),
        ("word/document.xml", document.as_bytes()),
    ];
    let package = Package::from_bytes(&zip_bytes(&entries)).expect("package opens");
    parse(&package).expect("parse succeeds")
}

#[test]
fn universal_measures_parse_throughout_the_vocabulary() {
    // The strict shape of L5-77: page, margins, spacing, line,
    // indent and cell widths all in pt.
    let document = parse_body(concat!(
        r#"<w:p><w:pPr><w:spacing w:before="40pt" w:after="24pt" w:line="12pt" w:lineRule="auto"/>"#,
        r#"<w:ind w:start="36pt" w:hanging="18pt"/></w:pPr>"#,
        r#"<w:r><w:t>Corpo</w:t></w:r></w:p>"#,
        r#"<w:tbl><w:tblPr><w:tblW w:w="311.7pt" w:type="dxa"/></w:tblPr>"#,
        r#"<w:tblGrid><w:gridCol w:w="155.85pt"/></w:tblGrid>"#,
        r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="155.85pt" w:type="dxa"/></w:tcPr>"#,
        r#"<w:p><w:r><w:t>cella</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        r#"<w:sectPr><w:pgSz w:w="612pt" w:h="792pt"/>"#,
        r#"<w:pgMar w:top="72pt" w:right="72pt" w:bottom="72pt" w:left="72pt""#,
        r#" w:header="36pt" w:footer="36pt" w:gutter="0pt"/>"#,
        r#"<w:cols w:space="36pt"/></w:sectPr>"#,
    ));
    // The section: the Letter page and the 72pt margins.
    let section = &document.sections[0];
    assert_eq!(section.page.width.get(), 12_240, "612pt = the Letter width");
    assert_eq!(
        section.page.height.get(),
        15_840,
        "792pt = the Letter height"
    );
    assert_eq!(section.page.margins.top.get(), 1_440, "72pt");
    assert_eq!(section.page.margins.header.get(), 720, "36pt");
    // The paragraph: spacing 40pt/24pt, line 12pt auto (240/240 = 1.0).
    let Block::Paragraph(paragraph) = &section.body[0] else {
        panic!("the first block is a paragraph");
    };
    assert_eq!(paragraph.props.spacing_before.unwrap().get(), 800, "40pt");
    assert_eq!(paragraph.props.spacing_after.unwrap().get(), 480, "24pt");
    assert_eq!(
        paragraph.props.line_spacing,
        Some(LineSpacing::Multiple(1.0)),
        "12pt auto = 240 twips = single"
    );
    // The strict indent synonyms: start -> left, hanging verbatim.
    let indent = paragraph.props.indent.as_ref().expect("the ind parses");
    assert_eq!(indent.left.unwrap().get(), 720, "w:start 36pt -> left");
    assert_eq!(indent.hanging.unwrap().get(), 360, "w:hanging 18pt");
    // The table: the dxa widths in pt (155.85pt = 3117 twips).
    let Block::Table(table) = &section.body[1] else {
        panic!("the second block is a table");
    };
    match table.props.width {
        TableWidth::Fixed(width) => assert_eq!(width.get(), 6_234, "311.7pt"),
        other => panic!("the tblW is fixed dxa, got {other:?}"),
    }
    assert_eq!(table.grid[0].get(), 3_117, "the gridCol 155.85pt");
    match table.rows[0].cells[0].width {
        TableWidth::Fixed(width) => assert_eq!(width.get(), 3_117, "the tcW 155.85pt"),
        other => panic!("the tcW is fixed dxa, got {other:?}"),
    }
}

#[test]
fn every_unit_converts_at_its_factor() {
    // The ECMA-376 units on one spacing attribute each: pt x20,
    // pc x240, in x1440, cm x 1440/2.54, mm x 1440/25.4 - rounded
    // to the nearest twip.
    let document = parse_body(concat!(
        r#"<w:p><w:pPr><w:spacing w:after="1pt"/></w:pPr></w:p>"#,
        r#"<w:p><w:pPr><w:spacing w:after="1pc"/></w:pPr></w:p>"#,
        r#"<w:p><w:pPr><w:spacing w:after="1in"/></w:pPr></w:p>"#,
        r#"<w:p><w:pPr><w:spacing w:after="1cm"/></w:pPr></w:p>"#,
        r#"<w:p><w:pPr><w:spacing w:after="1mm"/></w:pPr></w:p>"#,
    ));
    let section = &document.sections[0];
    let expected = [20i32, 240, 1440, 567, 57];
    for (block, want) in section.body.iter().zip(expected) {
        let Block::Paragraph(paragraph) = block else {
            panic!("a paragraph");
        };
        assert_eq!(
            paragraph.props.spacing_after.unwrap().get(),
            want,
            "the unit factor conversion"
        );
    }
}

#[test]
fn transitional_left_wins_over_the_strict_start_synonym() {
    let document = parse_body(r#"<w:p><w:pPr><w:ind w:left="720" w:start="1440"/></w:pPr></w:p>"#);
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("a paragraph");
    };
    let indent = paragraph.props.indent.as_ref().expect("the ind parses");
    assert_eq!(
        indent.left.unwrap().get(),
        720,
        "the transitional attribute wins"
    );
}

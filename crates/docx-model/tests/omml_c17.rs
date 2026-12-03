// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the causa-17 OMML vocabulary (DOCX-NEW campaign,
//! OMML-RESTANTI): four constructs join the R-16 perimeter - the
//! radical `m:rad` (degree + base, `m:degHide` suppresses the
//! degree), the function `m:func` (`m:fName` + `m:e`), the group
//! character `m:groupChr` (`m:chr` + `m:pos` top/bot + `m:e`) and
//! the pre-script pair `m:sPre` (`m:sub`/`m:sup` to the LEFT of the
//! `m:e` base). Plus the measured errata of the T29 nary parser: the
//! `m:grow` flag inside `m:naryPr` is a BENIGN property (the A/B
//! probe `passo0_c17_sonde.py` on L6-82: LO renders the four grown
//! summations byte-identically with and without the flag) - it fell
//! into the out-of-perimeter arm and kept the WHOLE zone honest,
//! the reason that blocks 9 of the 11 causa-17 carriers.
//!
//! The measured laws live in `verbale-c17-passo0.md` (the synthetic
//! LO probe: the radical sign from OpenSymbol 14.7 pt squashed
//! sx 0.8125, the 0.4 pt bar, the 7.2 pt degree; the function name
//! in the UPRIGHT face inline with the argument; the group character
//! 18 pt sx 0.6102 above/below; the pre-scripts at script size).

mod common;

use common::docx_bytes;
use docx_model::parse;
use docx_model::{Block, Document, MathNode, MathZone, Paragraph, RunContent};
use ooxml_pkg::Package;

const M_NS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

fn wrap_math(inner: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="{}" xmlns:r="{}" xmlns:m="{}"><w:body>{inner}</w:body></w:document>"#,
        common::W_NS,
        common::R_NS,
        M_NS
    )
}

fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_math(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn first_zone(document: &Document) -> &MathZone {
    for section in &document.sections {
        for block in &section.body {
            let Block::Paragraph(paragraph) = block else {
                continue;
            };
            for run in &paragraph.runs {
                for content in &run.content {
                    if let RunContent::Math(zone) = content {
                        return zone;
                    }
                }
            }
        }
    }
    panic!("the document carries no math zone");
}

#[test]
fn nary_grow_flag_is_a_benign_property() {
    // The L6-82 shape verbatim: <m:nary><m:naryPr><m:chr m:val="sum"
    // /><m:grow m:val="1"/>... - the grow flag is geometrically
    // INERT in LO (the A/B probe) and must never keep the zone
    // honest.
    let document = parse_body(concat!(
        r#"<w:p><m:oMath><m:r><m:t>=</m:t></m:r>"#,
        r#"<m:nary><m:naryPr><m:chr m:val="&#x2211;"/>"#,
        r#"<m:grow m:val="1"/></m:naryPr>"#,
        r#"<m:sub><m:r><m:t>k</m:t></m:r></m:sub>"#,
        r#"<m:sup><m:r><m:t>n</m:t></m:r></m:sup>"#,
        r#"<m:e><m:r><m:t>x</m:t></m:r></m:e></m:nary>"#,
        r#"</m:oMath></w:p>"#,
    ));
    let zone = first_zone(&document);
    assert!(
        zone.unsupported.is_empty(),
        "the grow flag is not a reason, got {:?}",
        zone.unsupported
    );
    assert!(matches!(
        &zone.nodes[1],
        MathNode::Nary { op, .. } if op == "\u{2211}"
    ));
}

#[test]
fn radical_parses_the_degree_and_base() {
    let document = parse_body(concat!(
        r#"<w:p><m:oMath><m:rad>"#,
        r#"<m:radPr><m:degHide m:val="0"/></m:radPr>"#,
        r#"<m:deg><m:r><m:t>3</m:t></m:r></m:deg>"#,
        r#"<m:e><m:r><m:t>z</m:t></m:r></m:e>"#,
        r#"</m:rad></m:oMath></w:p>"#,
    ));
    let zone = first_zone(&document);
    assert!(zone.unsupported.is_empty());
    let MathNode::Radical { deg, base } = &zone.nodes[0] else {
        panic!("the radical parses, got {:?}", zone.nodes[0]);
    };
    assert_eq!(
        deg.as_ref().expect("the degree carries the 3"),
        &zone_nodes("3")
    );
    assert_eq!(base, &zone_nodes("z"));
}

#[test]
fn radical_deghide_suppresses_the_degree() {
    let document = parse_body(concat!(
        r#"<w:p><m:oMath><m:rad>"#,
        r#"<m:radPr><m:degHide m:val="1"/></m:radPr>"#,
        r#"<m:deg/>"#,
        r#"<m:e><m:r><m:t>z</m:t></m:r></m:e>"#,
        r#"</m:rad></m:oMath></w:p>"#,
    ));
    let zone = first_zone(&document);
    let MathNode::Radical { deg, .. } = &zone.nodes[0] else {
        panic!("the radical parses");
    };
    assert!(deg.is_none(), "degHide reads as no degree");
}

#[test]
fn func_parses_the_name_and_argument() {
    let document = parse_body(concat!(
        r#"<w:p><m:oMath><m:func>"#,
        r#"<m:fName><m:r><m:t>sin</m:t></m:r></m:fName>"#,
        r#"<m:e><m:r><m:t>x</m:t></m:r></m:e>"#,
        r#"</m:func></m:oMath></w:p>"#,
    ));
    let zone = first_zone(&document);
    assert!(zone.unsupported.is_empty());
    let MathNode::Func { name, base } = &zone.nodes[0] else {
        panic!("the function parses, got {:?}", zone.nodes[0]);
    };
    assert_eq!(name, &zone_nodes("sin"));
    assert_eq!(base, &zone_nodes("x"));
}

#[test]
fn groupchr_parses_the_char_and_position() {
    let document = parse_body(concat!(
        r#"<w:p><m:oMath><m:groupChr>"#,
        r#"<m:groupChrPr><m:chr m:val="&#x23DF;"/><m:pos m:val="bot"/></m:groupChrPr>"#,
        r#"<m:e><m:r><m:t>ab</m:t></m:r></m:e>"#,
        r#"</m:groupChr></m:oMath></w:p>"#,
    ));
    let zone = first_zone(&document);
    assert!(zone.unsupported.is_empty());
    let MathNode::GroupChr { base, chr, pos_top } = &zone.nodes[0] else {
        panic!("the group character parses, got {:?}", zone.nodes[0]);
    };
    assert_eq!(chr, "\u{23df}");
    assert!(!pos_top, "pos bot");
    assert_eq!(base, &zone_nodes("ab"));
}

#[test]
fn spre_parses_the_pre_scripts() {
    let document = parse_body(concat!(
        r#"<w:p><m:oMath><m:sPre>"#,
        r#"<m:sub><m:r><m:t>i</m:t></m:r></m:sub>"#,
        r#"<m:sup><m:r><m:t>n</m:t></m:r></m:sup>"#,
        r#"<m:e><m:r><m:t>X</m:t></m:r></m:e>"#,
        r#"</m:sPre></m:oMath></w:p>"#,
    ));
    let zone = first_zone(&document);
    assert!(zone.unsupported.is_empty());
    let MathNode::SPre { base, sub, sup } = &zone.nodes[0] else {
        panic!("the pre-script parses, got {:?}", zone.nodes[0]);
    };
    assert_eq!(sub, &zone_nodes("i"));
    assert_eq!(sup, &zone_nodes("n"));
    assert_eq!(base, &zone_nodes("X"));
}

/// The one-text-run construct list.
fn zone_nodes(text: &str) -> Vec<MathNode> {
    vec![MathNode::TextRun(text.to_owned())]
}

#[test]
fn omath_para_zone_defaults_to_center() {
    // DOCX-NEW causa 17 (law L-DISPLAYJC): the `m:oMathPara`
    // wrapper marks its zones DISPLAY - LibreOffice centers them in
    // the column by the ECMA default (`m:oMathParaPr/m:jc` default
    // center; the L6-79 golden renders every display formula
    // centered with no jc declared anywhere).
    let document = parse_body(concat!(
        r#"<w:p><m:oMathPara><m:oMath>"#,
        r#"<m:r><m:t>a</m:t></m:r>"#,
        r#"</m:oMath></m:oMathPara></w:p>"#,
    ));
    let zone = first_zone(&document);
    assert_eq!(
        zone.display_jc,
        Some(docx_model::Alignment::Center),
        "the display zone defaults to center"
    );
}

#[test]
fn omath_para_declared_jc_overrides_the_default() {
    let document = parse_body(concat!(
        r#"<w:p><m:oMathPara>"#,
        r#"<m:oMathParaPr><m:jc m:val="left"/></m:oMathParaPr>"#,
        r#"<m:oMath><m:r><m:t>a</m:t></m:r></m:oMath>"#,
        r#"</m:oMathPara></w:p>"#,
    ));
    let zone = first_zone(&document);
    assert_eq!(zone.display_jc, Some(docx_model::Alignment::Left));
}

#[test]
fn bare_omath_zone_stays_inline() {
    // A bare `m:oMath` (no wrapper) keeps the inline placement -
    // the T29c graft law, unchanged.
    let document = parse_body(concat!(
        r#"<w:p><m:oMath><m:r><m:t>a</m:t></m:r></m:oMath></w:p>"#,
    ));
    let zone = first_zone(&document);
    assert_eq!(zone.display_jc, None, "no wrapper, no display");
}

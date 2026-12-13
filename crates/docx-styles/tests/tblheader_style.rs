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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TBLHEADER-STYLE (G3 lotto 33, bucket WRAP-CELLA - verbale
//! `TMP\g3\wt-wrapcella\verbale.md` par. 2.3/4 RED-2, ratifica
//! differita): the `w:tblStylePr w:type="firstRow"` of a table
//! style can carry `<w:trPr><w:tblHeader/></w:trPr>` - row 0 of
//! every table referencing that style (with the look selecting
//! firstRow) repeats at the top of each continuation page, exactly
//! like a direct `w:tblHeader` in the row's own `w:trPr` (the
//! T28c laws L5/L6 machine, unchanged). Measured on the L4-161
//! golden (the DHSCtable style declares it, 11 tripletta tables,
//! `l4161_style.py`; the controlled probe `tblheader_default.py`
//! shows the repetition needs the flag - the look alone is
//! inert), zero direct tblHeader in those rows.
//!
//! RED stage: compile-time - `w:tblStylePr` parses only its
//! `w:tcPr` and `w:rPr` children (C5a/C5b); the `w:trPr` block is
//! skipped, so `TableCondProps` carries no `tbl_header` field.

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::Block;
use docx_model::parse;
use docx_styles::Styles;
use ooxml_pkg::Package;

/// The corpus styles (table_styles precedent) with one extra
/// header-bearing table style.
fn styles_xml(extra: &str) -> String {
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
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar>"#,
            r#"</w:tblPr></w:style>"#,
            r#"{}"#,
            r#"</w:styles>"#,
        ),
        common::W_NS,
        extra
    )
}

/// The DHSCtable shape of L4-161: a table style whose firstRow
/// condition carries `w:trPr/w:tblHeader`.
const HDR_STYLE: &str = concat!(
    r#"<w:style w:type="table" w:styleId="Hdr">"#,
    r#"<w:name w:val="Hdr"/><w:basedOn w:val="Tabellanormale"/>"#,
    r#"<w:tblStylePr w:type="firstRow">"#,
    r#"<w:trPr><w:tblHeader/></w:trPr>"#,
    r#"</w:tblStylePr>"#,
    r#"</w:style>"#,
);

/// One one-cell table referencing `Hdr` (the look selects
/// firstRow, the row itself carries NO direct tblHeader - the
/// L4-161 tripletta shape).
fn hdr_document() -> String {
    concat!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="Hdr"/>"#,
        r#"<w:tblLayout w:type="fixed"/>"#,
        r#"<w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/>"#,
        r#"</w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
        r#"<w:tr><w:tc><w:p><w:r><w:t>Head</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
        r#"<w:p><w:r><w:t>Body</w:t></w:r></w:p>"#,
    )
    .to_string()
}

fn open(inner: &str, extra_styles: &str) -> (docx_model::Table, Styles) {
    let bytes = styled_docx_with(
        &wrap_body(inner),
        Some(&styles_xml(extra_styles)),
        Some(THEME),
    );
    let package = Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    let table = document
        .sections
        .iter()
        .flat_map(|section| section.body.iter())
        .find_map(|block| match block {
            Block::Table(table) => Some(table.clone()),
            _ => None,
        })
        .expect("the fixture carries a table");
    (table, styles)
}

#[test]
fn a_firstrow_condition_parses_its_tblheader() {
    let (table, styles) = open(&hdr_document(), HDR_STYLE);
    let resolution = styles.resolve_table(&table);
    assert_eq!(
        resolution.conditional.first_row.tbl_header,
        Some(true),
        "the firstRow trPr tblHeader joins the conditional props"
    );
}

#[test]
fn a_tblheader_val_zero_parses_off() {
    // The PBB precedent: an explicit `w:val="0"` is a VALUE - it
    // switches the condition's flag off (and, in the chain, a
    // nearer `val="0"` suppresses a parent's bare `<w:tblHeader/>`).
    let style = concat!(
        r#"<w:style w:type="table" w:styleId="Hdr">"#,
        r#"<w:name w:val="Hdr"/><w:basedOn w:val="Tabellanormale"/>"#,
        r#"<w:tblStylePr w:type="firstRow">"#,
        r#"<w:trPr><w:tblHeader w:val="0"/></w:trPr>"#,
        r#"</w:tblStylePr></w:style>"#,
    );
    let (table, styles) = open(&hdr_document(), style);
    let resolution = styles.resolve_table(&table);
    assert_eq!(resolution.conditional.first_row.tbl_header, Some(false));
}

#[test]
fn a_condition_without_trpr_stays_none() {
    // The C5b shape (a run-props-only condition) declares no
    // header flag.
    let style = concat!(
        r#"<w:style w:type="table" w:styleId="Hdr">"#,
        r#"<w:name w:val="Hdr"/><w:basedOn w:val="Tabellanormale"/>"#,
        r#"<w:tblStylePr w:type="firstRow">"#,
        r#"<w:rPr><w:b/></w:rPr>"#,
        r#"</w:tblStylePr></w:style>"#,
    );
    let (table, styles) = open(&hdr_document(), style);
    let resolution = styles.resolve_table(&table);
    assert_eq!(resolution.conditional.first_row.tbl_header, None);
}

#[test]
fn the_chain_merges_the_flag_per_declared_field() {
    // Per-field nearest-wins (the C5a overlay rule): a parent's
    // declared flag survives a child whose firstRow block does
    // not declare it (left), and the child's explicit value wins
    // over the parent's (right).
    let parent_on = concat!(
        r#"<w:style w:type="table" w:styleId="HdrParent">"#,
        r#"<w:name w:val="Hp"/><w:basedOn w:val="Tabellanormale"/>"#,
        r#"<w:tblStylePr w:type="firstRow">"#,
        r#"<w:trPr><w:tblHeader/></w:trPr>"#,
        r#"</w:tblStylePr></w:style>"#,
        r#"<w:style w:type="table" w:styleId="Hdr">"#,
        r#"<w:name w:val="Hdr"/><w:basedOn w:val="HdrParent"/>"#,
        r#"<w:tblStylePr w:type="firstRow">"#,
        r#"<w:rPr><w:b/></w:rPr>"#,
        r#"</w:tblStylePr></w:style>"#,
    );
    let (table, styles) = open(&hdr_document(), parent_on);
    assert_eq!(
        styles
            .resolve_table(&table)
            .conditional
            .first_row
            .tbl_header,
        Some(true),
        "the parent's declared flag survives the child's trPr-less block"
    );

    let child_off = concat!(
        r#"<w:style w:type="table" w:styleId="HdrParent">"#,
        r#"<w:name w:val="Hp"/><w:basedOn w:val="Tabellanormale"/>"#,
        r#"<w:tblStylePr w:type="firstRow">"#,
        r#"<w:trPr><w:tblHeader/></w:trPr>"#,
        r#"</w:tblStylePr></w:style>"#,
        r#"<w:style w:type="table" w:styleId="Hdr">"#,
        r#"<w:name w:val="Hdr"/><w:basedOn w:val="HdrParent"/>"#,
        r#"<w:tblStylePr w:type="firstRow">"#,
        r#"<w:trPr><w:tblHeader w:val="0"/></w:trPr>"#,
        r#"</w:tblStylePr></w:style>"#,
    );
    let (table, styles) = open(&hdr_document(), child_off);
    assert_eq!(
        styles
            .resolve_table(&table)
            .conditional
            .first_row
            .tbl_header,
        Some(false),
        "the child's explicit value wins"
    );
}

#[test]
fn other_conditions_parse_their_trpr_uniformly() {
    // The `w:trPr` branch parses for every condition (the
    // uniform C5a dispatch); the engine reads firstRow only -
    // the lastRow flag is vocabulary, unmeasured on the golden.
    let style = concat!(
        r#"<w:style w:type="table" w:styleId="Hdr">"#,
        r#"<w:name w:val="Hdr"/><w:basedOn w:val="Tabellanormale"/>"#,
        r#"<w:tblStylePr w:type="lastRow">"#,
        r#"<w:trPr><w:tblHeader/></w:trPr>"#,
        r#"</w:tblStylePr></w:style>"#,
    );
    let (table, styles) = open(&hdr_document(), style);
    let resolution = styles.resolve_table(&table);
    assert_eq!(resolution.conditional.last_row.tbl_header, Some(true));
    assert_eq!(resolution.conditional.first_row.tbl_header, None);
}

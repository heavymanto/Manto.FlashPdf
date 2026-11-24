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

//! L1 tests of the direct-over-chain table resolution (task T28j,
//! DOCK-ADV series, I-03 amendment - ratifica differita alla
//! revisione di serie). The laws come from the T28j passo 0 probes
//! (`TMP\t28\t28j\passo0\verbale-passo0.md`), black-box on the
//! golden master:
//!
//! - law L1: a border side declared in the table's `w:tblPr` wins
//!   over the style chain, per side, `none` included (a declared
//!   `none` suppresses the chain side);
//! - law L5: a cell margin side declared directly wins over the
//!   chain side; the resolution always carries four sides (the
//!   ECMA-376 defaults 0/108/0/108 fill what nothing declares);
//! - the indent is wholesale: the direct declaration wins.
//!
//! RED stage: compile-time - `TableProps.indent`/`cell_margins` do
//! not exist yet and `TableResolution.cell_margins` is still an
//! `Option`.

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{Block, Border, BorderStyle, Document, Table};
use docx_styles::{CellMargins, Styles, TableResolution};
use mantoconvert_units::Twips;

/// The corpus styles of the T17b fixture (Tabellanormale default +
/// Grigliatabella) plus a `GrigliaVuota` all-`none` table style for
/// the none-chain law.
fn styles_xml() -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar>"#,
            r#"</w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Grigliatabella">"#,
            r#"<w:name w:val="Table Grid"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="GrigliaVuota">"#,
            r#"<w:name w:val="Empty Grid"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        common::W_NS
    )
}

/// Styles without any table style: the ECMA defaults law.
fn bare_styles_xml() -> String {
    format!(
        concat!(
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="200" w:line="276" w:lineRule="auto"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        common::W_NS
    )
}

/// A one-cell table with the raw `tblPr` content under test.
fn tbl_document(tbl_pr: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{}<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:p><w:r><w:t>Cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
            r#"<w:p><w:r><w:t>Body</w:t></w:r></w:p>"#,
        ),
        tbl_pr
    )
}

fn open(inner: &str, styles: &str) -> (Document, Styles) {
    let bytes = styled_docx_with(&wrap_body(inner), Some(styles), Some(THEME));
    let package = ooxml_pkg::Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    (document, styles)
}

fn table_of(document: &Document) -> &Table {
    document
        .sections
        .iter()
        .flat_map(|section| section.body.iter())
        .find_map(|block| match block {
            Block::Table(table) => Some(table),
            _ => None,
        })
        .expect("the fixture carries a table")
}

fn resolve(document: &Document, styles: &Styles) -> TableResolution {
    styles.resolve_table(table_of(document))
}

/// The single 0.5pt grid side of the corpus Grigliatabella.
fn grid_side() -> Border {
    Border {
        style: BorderStyle::Single,
        size_eighths: 4,
        color: None,
    }
}

fn nil_side() -> Border {
    Border {
        style: BorderStyle::Nil,
        size_eighths: 0,
        color: None,
    }
}

#[test]
fn direct_border_sides_win_over_the_chain() {
    // Law L1: top sz=12 and bottom sz=8 direct over the Grigliatabella
    // sz=4 chain - the declared sides override, the others keep the
    // chain (the pitchdisc probe).
    let (document, styles) = open(
        &tbl_document(concat!(
            r#"<w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="12" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="8" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders>"#,
        )),
        &styles_xml(),
    );
    let resolved = resolve(&document, &styles);
    assert_eq!(
        resolved.borders.top,
        Some(Border {
            style: BorderStyle::Single,
            size_eighths: 12,
            color: None,
        })
    );
    assert_eq!(
        resolved.borders.bottom,
        Some(Border {
            style: BorderStyle::Single,
            size_eighths: 8,
            color: None,
        })
    );
    assert_eq!(resolved.borders.left, Some(grid_side()));
    assert_eq!(resolved.borders.right, Some(grid_side()));
    assert_eq!(resolved.borders.inside_h, Some(grid_side()));
    assert_eq!(resolved.borders.inside_v, Some(grid_side()));
}

#[test]
fn direct_none_suppresses_the_chain_side() {
    // Law L1: a declared `none` is a value - it suppresses the
    // chain side (the dirnone probe, the ATT2 golden).
    let (document, styles) = open(
        &tbl_document(concat!(
            r#"<w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders>"#,
        )),
        &styles_xml(),
    );
    let resolved = resolve(&document, &styles);
    assert_eq!(resolved.borders.top, Some(nil_side()));
    assert_eq!(resolved.borders.bottom, Some(nil_side()));
    assert_eq!(resolved.borders.left, Some(nil_side()));
    assert_eq!(resolved.borders.right, Some(nil_side()));
    assert_eq!(resolved.borders.inside_h, Some(nil_side()));
    assert_eq!(resolved.borders.inside_v, Some(nil_side()));
}

#[test]
fn direct_single_wins_over_a_none_chain() {
    // Law L1 mirrored: the stylenone_dir6 probe - a direct `single`
    // over an all-`none` chain style renders.
    let (document, styles) = open(
        &tbl_document(concat!(
            r#"<w:tblStyle w:val="GrigliaVuota"/>"#,
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="6" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders>"#,
        )),
        &styles_xml(),
    );
    let resolved = resolve(&document, &styles);
    assert_eq!(
        resolved.borders.top,
        Some(Border {
            style: BorderStyle::Single,
            size_eighths: 6,
            color: None,
        })
    );
    assert_eq!(resolved.borders.left, Some(nil_side()));
}

#[test]
fn direct_cellmar_wins_per_side() {
    // Law L5: the declared margin sides override the chain sides
    // (Tabellanormale 0/108/0/108), the others survive - the REN3
    // shape (left 28, right 57).
    let (document, styles) = open(
        &tbl_document(concat!(
            r#"<w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblCellMar>"#,
            r#"<w:left w:w="28" w:type="dxa"/>"#,
            r#"<w:right w:w="57" w:type="dxa"/>"#,
            r#"</w:tblCellMar>"#,
        )),
        &styles_xml(),
    );
    let resolved = resolve(&document, &styles);
    assert_eq!(
        resolved.cell_margins,
        CellMargins {
            top: Twips::new(0),
            bottom: Twips::new(0),
            left: Twips::new(28),
            right: Twips::new(57),
        }
    );
}

#[test]
fn cellmar_resolves_the_ecma_defaults_without_declarations() {
    // Law L5/L8: with no table style and no direct margins the
    // resolution still carries four sides - the ECMA-376 defaults
    // (top 0, left 108, bottom 0, right 108). The `Option` gap of
    // T17b closes: the consumers read a full box.
    let (document, styles) = open(
        &tbl_document(r#""#),
        &bare_styles_xml(),
    );
    let resolved = resolve(&document, &styles);
    assert_eq!(
        resolved.cell_margins,
        CellMargins {
            top: Twips::new(0),
            bottom: Twips::new(0),
            left: Twips::new(108),
            right: Twips::new(108),
        }
    );
}

#[test]
fn direct_indent_wins_wholesale() {
    // Law L4: the direct indent replaces the chain value (the
    // ind170 probe: the edge reads `filo + ind - cellMar_left`).
    let (document, styles) = open(
        &tbl_document(concat!(
            r#"<w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblInd w:w="170" w:type="dxa"/>"#,
        )),
        &styles_xml(),
    );
    let resolved = resolve(&document, &styles);
    assert_eq!(resolved.indent, Some(Twips::new(170)));
}

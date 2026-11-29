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

//! L1 tests of the table style chain (task T17b, campaign "50
//! uguali", interface I-03 amendment - ratifica differita alla
//! revisione di campagna). The laws come from the T17 passo 0
//! probes (`TMP\t17\passo0\verbale-passo0.md`), black-box on the
//! golden master:
//!
//! - Table styles join the resolution closure: referenced through
//!   `w:tblStyle` or the default of the type (D2 mirrored), with
//!   the same wrong-type and unknown-reference notes as the other
//!   kinds.
//! - The `basedOn` chain merges the `w:tblPr` declarations:
//!   borders from the leaf (Grigliatabella), cell margins and
//!   table indent from the parent (Tabellanormale) - law L7.
//! - A cell paragraph resolves on top of the table style's `w:pPr`
//!   underlay (law L7): docDefaults -> table style chain ->
//!   paragraph style (or the default of the type) -> direct. The
//!   measured corpus carries no `w:pStyle` inside cells; the
//!   paragraph-style layer is the Word hierarchy order, pinned
//!   here, untested on the corpus (documented gap).
//! - `w:tblPr` children outside the measured vocabulary (band
//!   sizes, layouts) and border declarations the vocabulary
//!   cannot carry (`w:space` != 0, gap 6) are counted in the
//!   transparency report, never silent.

mod common;

use common::{THEME, styled_docx_with, wrap_body};
use docx_model::parse;
use docx_model::{
    Block, Border, BorderStyle, Document, LineSpacing, Paragraph, Table, TableBorders,
};
use docx_styles::{
    CellMargins, Property, StyleNote, StyleReport, StyleType, Styles, TableResolution,
};
use mantoconvert_units::Twips;

/// The corpus styles: docDefaults (after=200, line=276), an empty
/// default paragraph style, `CellPara` for the paragraph-style
/// overlay law, `Tabellanormale` (default table: tblInd=0, cell
/// margins 0/108/0/108) and `Grigliatabella` (borders from the
/// leaf, pPr after=0 line=240) exactly as the census dumped them
/// (`TMP\t17\passo0\census-table-styles.txt`). `extra` appends
/// more styles before `</w:styles>`.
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
            r#"<w:style w:type="paragraph" w:styleId="CellPara"><w:name w:val="Cell Para"/>"#,
            r#"<w:pPr><w:spacing w:after="50"/></w:pPr></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tblCellMar>"#,
            r#"</w:tblPr></w:style>"#,
            r#"<w:style w:type="table" w:styleId="Grigliatabella">"#,
            r#"<w:name w:val="Table Grid"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr></w:style>"#,
            r#"{}"#,
            r#"</w:styles>"#,
        ),
        common::W_NS,
        extra
    )
}

/// A plain cell paragraph.
const PLAIN_CELL: &str = r#"<w:p><w:r><w:t>Cell</w:t></w:r></w:p>"#;

/// One one-cell table (the `w:tblPr` style reference is optional)
/// followed by the body paragraph every L7 test uses as control.
fn table_document(tbl_style: &str, cell_paragraph: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{}<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc>{}</w:tc></w:tr></w:tbl>"#,
            r#"<w:p><w:r><w:t>Body</w:t></w:r></w:p>"#,
        ),
        tbl_style, cell_paragraph
    )
}

/// Parse one fixture against the corpus styles and open the
/// resolver on the same package.
fn open(inner: &str, extra_styles: &str) -> (Document, Styles) {
    let bytes = styled_docx_with(
        &wrap_body(inner),
        Some(&styles_xml(extra_styles)),
        Some(THEME),
    );
    let package = ooxml_pkg::Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    (document, styles)
}

/// The first table of the document body.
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

/// The body paragraph after the table (the L7 control).
fn body_paragraph(document: &Document) -> &Paragraph {
    document
        .sections
        .iter()
        .flat_map(|section| section.body.iter())
        .find_map(|block| match block {
            Block::Paragraph(paragraph) => Some(paragraph),
            _ => None,
        })
        .expect("the fixture carries a body paragraph")
}

/// The paragraph of the first cell.
fn cell_paragraph(table: &Table) -> &Paragraph {
    match &table.rows[0].cells[0].content[0] {
        Block::Paragraph(paragraph) => paragraph,
        _ => panic!("the fixture cell carries a paragraph"),
    }
}

/// The count of one dropped property in the report.
fn dropped(report: &StyleReport, property: &Property) -> usize {
    report
        .dropped
        .iter()
        .find(|entry| &entry.property == property)
        .map(|entry| entry.count)
        .unwrap_or(0)
}

/// The single 0.5pt grid side of the corpus Grigliatabella.
fn grid_side() -> Border {
    Border {
        style: BorderStyle::Single,
        size_eighths: 4,
        color: None,
    }
}

/// The Tabellanormale margins.
fn normal_margins() -> CellMargins {
    CellMargins {
        top: Twips::new(0),
        bottom: Twips::new(0),
        left: Twips::new(108),
        right: Twips::new(108),
    }
}

/// The chain merges the `w:tblPr` declarations leaf-wins: the six
/// border sides come from Grigliatabella, the cell margins and the
/// table indent survive from Tabellanormale (law L7).
#[test]
fn chain_borders_from_child_margins_and_indent_from_parent() {
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Grigliatabella"/>"#, PLAIN_CELL),
        "",
    );
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(resolution.borders.top, Some(grid_side()));
    assert_eq!(resolution.borders.left, Some(grid_side()));
    assert_eq!(resolution.borders.bottom, Some(grid_side()));
    assert_eq!(resolution.borders.right, Some(grid_side()));
    assert_eq!(resolution.borders.inside_h, Some(grid_side()));
    assert_eq!(resolution.borders.inside_v, Some(grid_side()));
    assert_eq!(resolution.cell_margins, normal_margins());
    assert_eq!(resolution.indent, Some(Twips::new(0)));
}

/// A table without `w:tblStyle` does not read the default table
/// style's `tblInd` (T28x-d, the letters' OGGETTO tables, measured
/// black-box with the clean-pair probe on the LO golden master: the
/// styleless table's text sits at margin + cellMar while the
/// tblStyle-referenced one sits at the margin - the implicit
/// default-style resolution carries the cell margins but NOT the
/// indent, whose absent value leaves the border edge AT the margin).
/// The cell margins still resolve through the default style; an
/// explicit `w:tblStyle` - even toward the default style itself -
/// restores the chain indent.
#[test]
fn styleless_table_ignores_the_default_style_indent() {
    let (document, styles) = open(&table_document("", PLAIN_CELL), "");
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(
        resolution.indent, None,
        "the default style's tblInd is inert without a tblStyle reference"
    );
    assert_eq!(
        resolution.cell_margins,
        normal_margins(),
        "the default style's cell margins still apply"
    );
    assert_eq!(resolution.borders, TableBorders::default());

    // The explicit reference restores the chain indent - even when
    // it points at the default style itself.
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Tabellanormale"/>"#, PLAIN_CELL),
        "",
    );
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(resolution.indent, Some(Twips::new(0)));
    assert_eq!(resolution.cell_margins, normal_margins());
}

/// An unknown `w:tblStyle` notes and resolves as if absent: the
/// default table style applies (D2 mirrored on the table kind).
#[test]
fn unknown_table_style_notes_and_uses_the_default() {
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Missing"/>"#, PLAIN_CELL),
        "",
    );
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(resolution.cell_margins, normal_margins());
    assert!(styles.report().notes.contains(&StyleNote::UnknownStyleRef {
        style_id: "Missing".to_owned()
    }));
}

/// T31q-A1 (the arXiv figure tables, A/B on the real 06399: removing
/// the dangling `FigureTable` reference moves LibreOffice's image by
/// 0.00pt): a `w:tblStyle` that does not resolve is EQUIVALENT TO NO
/// REFERENCE for the indent - the border edge sits at the margin,
/// the default style's chain `tblInd` does not apply. The cell
/// margins keep the default-style fallback (the T28x-d law); an
/// explicit reference toward a style that EXISTS keeps the chain
/// indent (the T28x-d pin above).
#[test]
fn dangling_table_style_reference_ignores_the_chain_indent() {
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="FigureTable"/>"#, PLAIN_CELL),
        "",
    );
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(
        resolution.indent, None,
        "a dangling tblStyle reference reads no chain tblInd"
    );
    assert_eq!(
        resolution.cell_margins,
        normal_margins(),
        "the default style's cell margins still apply"
    );
}

/// A `w:tblStyle` toward a non-table style notes the wrong type
/// (R-01 par. 5 mirrored) and falls back to the default table.
#[test]
fn table_style_reference_of_wrong_type_notes() {
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Normal"/>"#, PLAIN_CELL),
        "",
    );
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(resolution.cell_margins, normal_margins());
    assert!(styles.report().notes.contains(&StyleNote::WrongStyleType {
        style_id: "Normal".to_owned()
    }));
}

/// Law L7: a cell paragraph without `w:pStyle` resolves on the
/// table style's pPr underlay - the after=0 line=240 of
/// Grigliatabella wins over the docDefaults 200/276 (the measured
/// 13.40pt row pitch), while the body paragraph keeps the
/// docDefaults (the 14.80pt control).
#[test]
fn cell_paragraph_takes_the_table_style_base() {
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Grigliatabella"/>"#, PLAIN_CELL),
        "",
    );
    let table = table_of(&document);
    let props = styles.resolve_cell_paragraph(table, cell_paragraph(table));
    assert_eq!(props.spacing_after, Some(Twips::new(0)));
    assert_eq!(props.line_spacing, Some(LineSpacing::Multiple(1.0)));
    let body = styles.resolve_paragraph(body_paragraph(&document));
    assert_eq!(body.spacing_after, Some(Twips::new(200)));
    assert_eq!(body.line_spacing, Some(LineSpacing::Multiple(1.15)));
}

/// The direct properties of the cell paragraph win over the table
/// style underlay.
#[test]
fn cell_paragraph_direct_properties_win() {
    let cell = r#"<w:p><w:pPr><w:spacing w:after="100"/></w:pPr><w:r><w:t>Cell</w:t></w:r></w:p>"#;
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Grigliatabella"/>"#, cell),
        "",
    );
    let table = table_of(&document);
    let props = styles.resolve_cell_paragraph(table, cell_paragraph(table));
    assert_eq!(props.spacing_after, Some(Twips::new(100)));
    assert_eq!(props.line_spacing, Some(LineSpacing::Multiple(1.0)));
}

/// Word hierarchy order: the paragraph style overlays the table
/// style underlay (its after=50 wins, the table line survives
/// because CellPara declares none).
#[test]
fn cell_paragraph_style_overlays_the_table_base() {
    let cell =
        r#"<w:p><w:pPr><w:pStyle w:val="CellPara"/></w:pPr><w:r><w:t>Cell</w:t></w:r></w:p>"#;
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Grigliatabella"/>"#, cell),
        "",
    );
    let table = table_of(&document);
    let props = styles.resolve_cell_paragraph(table, cell_paragraph(table));
    assert_eq!(props.spacing_after, Some(Twips::new(50)));
    assert_eq!(props.line_spacing, Some(LineSpacing::Multiple(1.0)));
}

/// `w:tblPr` children outside the measured vocabulary (the band
/// sizes of the banded styles) are counted, never silent; the
/// in-vocabulary declarations of the same style still resolve.
#[test]
fn out_of_vocabulary_tblpr_children_are_counted() {
    let bands = concat!(
        r#"<w:style w:type="table" w:styleId="Bands"><w:name w:val="Bands"/>"#,
        r#"<w:basedOn w:val="Tabellanormale"/>"#,
        r#"<w:tblPr><w:tblStyleRowBandSize w:val="1"/>"#,
        r#"<w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tblBorders>"#,
        r#"</w:tblPr></w:style>"#,
    );
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Bands"/>"#, PLAIN_CELL),
        bands,
    );
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(resolution.borders.top, Some(grid_side()));
    assert_eq!(
        dropped(styles.report(), &Property::Other("w:tblPr".to_owned())),
        1
    );
}

/// A border side with `w:space` != 0 is outside the vocabulary
/// (gap 6: always 0 in the corpus): the side stays - the size and
/// color are real - and the unrepresentable offset is counted.
#[test]
fn border_side_with_nonzero_space_is_counted() {
    let spaced = concat!(
        r#"<w:style w:type="table" w:styleId="Spaced"><w:name w:val="Spaced"/>"#,
        r#"<w:basedOn w:val="Tabellanormale"/>"#,
        r#"<w:tblPr><w:tblBorders>"#,
        r#"<w:top w:val="single" w:sz="4" w:space="4" w:color="auto"/>"#,
        r#"</w:tblBorders></w:tblPr></w:style>"#,
    );
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Spaced"/>"#, PLAIN_CELL),
        spaced,
    );
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(resolution.borders.top, Some(grid_side()));
    assert_eq!(
        dropped(styles.report(), &Property::Other("w:tblBorders".to_owned())),
        1
    );
}

/// A missing `w:basedOn` parent ends the chain (D3): the style's
/// own declarations resolve, the parent's margins and indent do
/// not arrive, the anomaly is noted.
#[test]
fn missing_table_style_parent_ends_the_chain() {
    let orphan = concat!(
        r#"<w:style w:type="table" w:styleId="Orfana"><w:name w:val="Orphan"/>"#,
        r#"<w:basedOn w:val="Ghost"/>"#,
        r#"<w:tblPr><w:tblBorders>"#,
        r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
        r#"</w:tblBorders></w:tblPr></w:style>"#,
    );
    let (document, styles) = open(
        &table_document(r#"<w:tblStyle w:val="Orfana"/>"#, PLAIN_CELL),
        orphan,
    );
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(resolution.borders.top, Some(grid_side()));
    // T28j law L5/L8: the chain declares no margins, so the ECMA
    // defaults fill the four sides (the values Tabellanormale
    // carries too - the old `None` gap closed).
    assert_eq!(resolution.cell_margins, normal_margins());
    assert_eq!(resolution.indent, None);
    assert!(styles.report().notes.contains(&StyleNote::BasedOnMissing {
        style_id: "Orfana".to_owned(),
        parent: "Ghost".to_owned()
    }));
}

/// Two default table styles: the first in document order wins
/// (D3), the duplicate notes.
#[test]
fn duplicate_table_default_notes_first_wins() {
    let duplicate = concat!(
        r#"<w:style w:type="table" w:default="1" w:styleId="Altrodefault">"#,
        r#"<w:name w:val="Other Default"/>"#,
        r#"<w:tblPr><w:tblCellMar>"#,
        r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="200" w:type="dxa"/>"#,
        r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="200" w:type="dxa"/>"#,
        r#"</w:tblCellMar></w:tblPr></w:style>"#,
    );
    let (document, styles) = open(&table_document("", PLAIN_CELL), duplicate);
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(resolution.cell_margins, normal_margins());
    assert!(
        styles
            .report()
            .notes
            .contains(&StyleNote::DuplicateDefault {
                style_type: StyleType::Table
            })
    );
}

/// The resolution of a package without table styles carries no
/// chain formatting: the honest empty result (T28j: "empty" now
/// includes the ECMA-376 default margins), never an error.
#[test]
fn package_without_table_styles_resolves_empty() {
    let bytes = styled_docx_with(
        &wrap_body(&table_document(
            r#"<w:tblStyle w:val="Grigliatabella"/>"#,
            PLAIN_CELL,
        )),
        None,
        Some(THEME),
    );
    let package = ooxml_pkg::Package::from_bytes(&bytes).expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let styles = Styles::from_package(&package).expect("styles open");
    let resolution = styles.resolve_table(table_of(&document));
    assert_eq!(resolution, TableResolution::default());
    // A cell paragraph still resolves: no styles part means no
    // docDefaults either (I-03: direct properties only), so the
    // honest answer is the empty one - never an error.
    let table = table_of(&document);
    let props = styles.resolve_cell_paragraph(table, cell_paragraph(table));
    assert_eq!(props.spacing_after, None);
    assert_eq!(props.line_spacing, None);
}

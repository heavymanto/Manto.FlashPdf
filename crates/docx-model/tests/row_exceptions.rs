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

//! L-ROWEXCEPT (R-19): the table properties a row redefines
//! (`w:tblPrEx`) land on its cells. LibreOffice probes
//! `TMP\\confronto\\sonde\\sonda607.py` and `sonda608.py`.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, BorderStyle, Document, Feature, TableRow, parse};
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

/// Two rows of two cells: the first has the exceptions, its first cell
/// the properties of its own.
fn parsed(exceptions: &str, own: &str) -> Document {
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="0" w:type="auto"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4675"/><w:gridCol w:w="4675"/></w:tblGrid>"#,
            r#"<w:tr><w:tblPrEx>{}</w:tblPrEx><w:tc><w:tcPr>{}</w:tcPr><w:p/></w:tc>"#,
            r#"<w:tc><w:p/></w:tc></w:tr>"#,
            r#"<w:tr><w:tc><w:p/></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
        ),
        exceptions, own
    );
    let package = Package::from_bytes(&docx_bytes(&wrap_body(&body))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn rows(document: &Document) -> &[TableRow] {
    let Block::Table(table) = &document.sections[0].body[0] else {
        panic!("the first body block is not a table");
    };
    &table.rows
}

/// The sizes of the top, left, bottom and right borders of a cell.
fn sizes(row: &TableRow, cell: usize) -> [Option<u32>; 4] {
    let borders = &row.cells[cell].borders;
    [&borders.top, &borders.left, &borders.bottom, &borders.right]
        .map(|side| side.as_ref().map(|side| side.size_eighths))
}

const BORDERS: &str = concat!(
    r#"<w:tblBorders><w:top w:val="single" w:sz="8"/><w:left w:val="single" w:sz="12"/>"#,
    r#"<w:bottom w:val="none" w:sz="0"/><w:right w:val="single" w:sz="20"/>"#,
    r#"<w:insideH w:val="single" w:sz="24"/><w:insideV w:val="single" w:sz="28"/></w:tblBorders>"#
);

#[test]
fn the_outer_borders_go_to_every_cell_of_the_row() {
    let document = parsed(BORDERS, "");
    let rows = rows(&document);
    for cell in 0..2 {
        let all = [Some(8), Some(12), Some(0), Some(20)];
        assert_eq!(sizes(&rows[0], cell), all, "cell {cell}");
        let bottom = rows[0].cells[cell].borders.bottom.as_ref();
        assert_eq!(bottom.map(|side| &side.style), Some(&BorderStyle::Nil));
        assert_eq!(sizes(&rows[1], cell), [None; 4], "the next row");
    }
    assert!(document.unsupported_features().is_empty());
}

#[test]
fn a_border_of_the_cell_wins() {
    let own = r#"<w:tcBorders><w:left w:val="single" w:sz="36"/></w:tcBorders>"#;
    let document = parsed(BORDERS, own);
    let row = &rows(&document)[0];
    assert_eq!(sizes(row, 0), [Some(8), Some(36), Some(0), Some(20)]);
    assert_eq!(sizes(row, 1), [Some(8), Some(12), Some(0), Some(20)]);
}

#[test]
fn the_margins_go_to_every_cell_of_the_row() {
    let margins = concat!(
        r#"<w:tblCellMar><w:top w:w="100" w:type="dxa"/><w:left w:w="300" w:type="dxa"/>"#,
        r#"</w:tblCellMar>"#
    );
    let own = r#"<w:tcMar><w:left w:w="600" w:type="dxa"/></w:tcMar>"#;
    let document = parsed(margins, own);
    let rows = rows(&document);
    let of = |row: usize, cell: usize| {
        let margins = &rows[row].cells[cell].cell_margins;
        (margins.top, margins.left, margins.bottom)
    };
    let twips = |value| Some(Twips::new(value));
    assert_eq!(of(0, 0), (twips(100), twips(600), None));
    assert_eq!(of(0, 1), (twips(100), twips(300), None));
    assert_eq!(of(1, 0), (None, None, None));
}

#[test]
fn what_libreoffice_ignores_is_no_loss_and_the_rest_is_told() {
    let ignored = r#"<w:tblW w:w="0" w:type="auto"/><w:jc w:val="center"/><w:tblInd w:w="700" w:type="dxa"/>"#;
    assert!(parsed(ignored, "").unsupported_features().is_empty());
    let spacing = r#"<w:tblCellSpacing w:w="20" w:type="dxa"/>"#;
    let document = parsed(spacing, "");
    let told = document.unsupported_features();
    assert_eq!(told.len(), 1);
    assert_eq!(told[0].feature, Feature::Table);
}

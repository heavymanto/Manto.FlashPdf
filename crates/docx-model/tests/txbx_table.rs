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

//! L1 test of the parser half of the law L-TXBX-TBL (G3, verbale
//! `TMP/g3/diag-tbl/verbale.md` sezione B3): a `w:tbl` inside a
//! `w:txbxContent` parses with the body's table walker and lands in
//! the textbox's `blocks` composition view (the
//! `HeaderFooterPart::blocks` precedent) - today it is silently
//! skipped and the L5-211 CO2 table loses its 87 words.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::{Block, Feature, RunContent};
use ooxml_pkg::Package;

/// One table cell: `w` dxa wide, one run of text.
fn cell(width: &str, text: &str) -> String {
    format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr><w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p></w:tc>"#
    )
}

/// A `v:shape` textbox whose `w:txbxContent` carries a 2x2 table.
fn table_pict() -> String {
    let row1 = format!("{}{}", cell("2000", "alfa"), cell("2000", "beta"));
    let row2 = format!("{}{}", cell("2000", "gamma"), cell("2000", "delta"));
    format!(
        concat!(
            r##"<w:p><w:r><w:pict>"##,
            r##"<v:shape id="mrpTextBox1" style="position:absolute;margin-left:0;margin-top:0;width:200pt;height:66pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"##,
            r#"<v:textbox inset="5.85pt,3.9pt,5.85pt,3.9pt">"#,
            r#"<w:txbxContent><w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>"#,
            r#"<w:tr>{row1}</w:tr><w:tr>{row2}</w:tr></w:tbl></w:txbxContent>"#,
            r#"</v:textbox></v:shape></w:pict></w:r></w:p>"#
        ),
        row1 = row1,
        row2 = row2,
    )
}

#[test]
fn a_table_inside_a_textbox_parses_into_the_blocks_view() {
    let package =
        Package::from_bytes(&docx_bytes(&wrap_body(&table_pict()))).expect("package opens");
    let document = docx_model::parse(&package).expect("parse succeeds");

    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("block 0 is a paragraph");
    };
    let Some(RunContent::Textbox(textbox)) = paragraph.runs[0].content.first() else {
        panic!("the pict run carries a Textbox");
    };

    // The composition view: the table parses with the body's table
    // walker (the `HeaderFooterPart::blocks` precedent).
    assert_eq!(textbox.blocks.len(), 1, "the table is one block");
    let Block::Table(table) = &textbox.blocks[0] else {
        panic!("the block is a table, got {:?}", textbox.blocks[0]);
    };
    assert_eq!(table.rows.len(), 2, "two rows");
    assert_eq!(table.rows[0].cells.len(), 2, "two cells in row 0");
    assert_eq!(table.grid.len(), 2, "the declared grid");
    let cell_text = |row: usize, col: usize| -> String {
        let run = table.rows[row].cells[col]
            .content
            .first()
            .and_then(|block| match block {
                Block::Paragraph(paragraph) => paragraph.runs.first(),
                _ => None,
            })
            .and_then(|run| run.content.first());
        match run {
            Some(docx_model::RunContent::Text(text)) => text.clone(),
            other => panic!("cell ({row},{col}) carries text, got {other:?}"),
        }
    };
    assert_eq!(cell_text(0, 0), "alfa");
    assert_eq!(cell_text(0, 1), "beta");
    assert_eq!(cell_text(1, 0), "gamma");
    assert_eq!(cell_text(1, 1), "delta");

    // The report view stays the top-level paragraphs only.
    assert!(
        textbox.paragraphs.is_empty(),
        "the report view carries no table paragraph"
    );

    // The modeled table is no `w:pict` fallback reason.
    assert!(
        !document
            .unsupported_features()
            .iter()
            .any(|found| matches!(found.feature, Feature::Other(ref name) if name == "w:pict")),
        "the textbox table must not land in the unsupported list"
    );
}

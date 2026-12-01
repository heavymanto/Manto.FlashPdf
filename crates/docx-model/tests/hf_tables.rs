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

//! L1 tests of the tables and sdt wrappers inside the header/footer
//! parts (DOCX-NEW campaign, causa 3b HF-TAB stage A - law L-SDT and
//! the `blocks` view of I-02): a `w:tbl` inside a part parses with
//! the same table vocabulary as the body (`HeaderFooterPart::blocks`,
//! the composition view; `paragraphs` stays the report view), and a
//! `w:sdt` wrapper is TRANSPARENT everywhere it appears - around a
//! table cell in a row, around runs inside a paragraph, around a
//! whole body paragraph. The sdt census: zero instances in every
//! certified corpus, 229 body + 44 part instances over 15 DOCX-NEW
//! documents (`TMP\docx-new\census_sdt.py`).
//!
//! RED stage: compile-time on `blocks` (the field does not exist)
//! and runtime on the sdt transparency (today the wrapper drops
//! with an honest `Other(w:sdt)` and its content disappears).

mod common;

use common::{W_NS, docx_with_parts, wrap_body};
use docx_model::{Block, Document, Feature, RunContent, parse};
use ooxml_pkg::Package;

/// One document-part rels XML with the given relationships.
fn rels(entries: &[(&str, &str, &str)]) -> String {
    let body: String = entries
        .iter()
        .map(|(id, kind, target)| {
            format!(
                r#"<Relationship Id="{id}" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}" Target="{target}"/>"#
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{body}</Relationships>"#
    )
}

/// A `w:hdr` part wrapping the given inner XML.
fn hdr(inner: &str) -> String {
    format!(r#"<?xml version="1.0"?><w:hdr xmlns:w="{W_NS}">{inner}</w:hdr>"#)
}

/// One fixed-layout table row cell with the given text and width.
fn tc(width: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p></w:tc>"#,
        ),
        width, text,
    )
}

/// One fixed-layout 1-row 2-cell table, 3000 + 5000 tw grid.
fn part_table() -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="5000"/></w:tblGrid>"#,
            r#"<w:tr>{}{}</w:tr></w:tbl>"#,
        ),
        tc(3000, "sinistra"),
        tc(5000, "destra"),
    )
}

/// The sdt wrapper around the given content (the Word date/Title
/// shape of the L3-27 header, reduced to the shell).
fn sdt(content: &str) -> String {
    format!(
        concat!(
            r#"<w:sdt><w:sdtPr><w:alias w:val="Guscio"/>"#,
            r#"<w:id w:val="77625188"/></w:sdtPr>"#,
            r#"<w:sdtContent>{}</w:sdtContent></w:sdt>"#,
        ),
        content,
    )
}

fn parse_parts(body: &str, rels: &str, parts: &[(&str, &str)]) -> Document {
    let package = Package::from_bytes(&docx_with_parts(&wrap_body(body), rels, parts))
        .expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn header_body() -> &'static str {
    r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p><w:sectPr><w:headerReference w:type="default" r:id="rId7"/><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#
}

fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

/// The visible text of one paragraph, flattened from its runs.
fn para_text(paragraph: &docx_model::Paragraph) -> String {
    paragraph
        .runs
        .iter()
        .flat_map(|run| {
            run.content.iter().filter_map(|content| match content {
                RunContent::Text(text) => Some(text.as_str()),
                _ => None,
            })
        })
        .collect()
}

#[test]
fn part_table_lives_in_blocks() {
    // The composition view: a `w:tbl` inside a part parses with the
    // table vocabulary - same walker as the body - and lands in
    // `blocks`; the honest `Other(w:tbl)` at the part location
    // discharges.
    let document = parse_parts(
        header_body(),
        &rels(&[("rId7", "header", "header1.xml")]),
        &[("word/header1.xml", &hdr(&part_table()))],
    );
    let part = document
        .header_footer_parts
        .get("word/header1.xml")
        .expect("the referenced header part is parsed");
    assert_eq!(part.blocks.len(), 1, "the table is the only block");
    let Block::Table(table) = &part.blocks[0] else {
        panic!("the block is a table");
    };
    assert_eq!(table.grid.len(), 2);
    assert_eq!(table.rows.len(), 1);
    assert_eq!(table.rows[0].cells.len(), 2);
    let Block::Paragraph(cell_para) = &table.rows[0].cells[1].content[0] else {
        panic!("the cell carries a paragraph");
    };
    assert_eq!(para_text(cell_para), "destra");
    assert!(
        !features(&document).contains(&&Feature::Other("w:tbl".to_owned())),
        "the part table no longer reports the generic reason, got {:?}",
        features(&document)
    );
}

#[test]
fn sdt_around_a_cell_is_transparent() {
    // The L3-27 shape: the first cell of the row is wrapped in an
    // sdt (the date control). The wrapper is a shell - the cell
    // lives, both cells compose.
    let table = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="5000"/></w:tblGrid>"#,
            r#"<w:tr>{}{}</w:tr></w:tbl>"#,
        ),
        sdt(&tc(3000, "sinistra")),
        tc(5000, "destra"),
    );
    let document = parse_parts(
        header_body(),
        &rels(&[("rId7", "header", "header1.xml")]),
        &[("word/header1.xml", &hdr(&table))],
    );
    let part = document
        .header_footer_parts
        .get("word/header1.xml")
        .expect("the referenced header part is parsed");
    let Block::Table(table) = &part.blocks[0] else {
        panic!("the block is a table");
    };
    assert_eq!(
        table.rows[0].cells.len(),
        2,
        "the sdt-wrapped cell lives in the row"
    );
    let Block::Paragraph(first) = &table.rows[0].cells[0].content[0] else {
        panic!("the wrapped cell carries a paragraph");
    };
    assert_eq!(para_text(first), "sinistra");
    assert!(
        !features(&document).contains(&&Feature::Other("w:sdt".to_owned())),
        "the sdt wrapper is transparent, got {:?}",
        features(&document)
    );
}

#[test]
fn sdt_around_part_runs_is_transparent() {
    // The L3-27 shape: an sdt wraps the TITLE runs inside a part
    // paragraph - the runs flow like any other content.
    let paragraph = format!(
        concat!(
            r#"<w:p><w:r><w:t xml:space="preserve">alfa </w:t></w:r>"#,
            r#"{}"#,
            r#"</w:p>"#,
        ),
        sdt(r#"<w:r><w:t xml:space="preserve">beta</w:t></w:r>"#),
    );
    let document = parse_parts(
        header_body(),
        &rels(&[("rId7", "header", "header1.xml")]),
        &[("word/header1.xml", &hdr(&paragraph))],
    );
    let part = document
        .header_footer_parts
        .get("word/header1.xml")
        .expect("the referenced header part is parsed");
    assert_eq!(para_text(&part.paragraphs[0]), "alfa beta");
    assert!(
        !features(&document).contains(&&Feature::Other("w:sdt".to_owned())),
        "the sdt wrapper is transparent, got {:?}",
        features(&document)
    );
}

#[test]
fn sdt_around_a_body_paragraph_is_transparent() {
    // The body twin (15 DOCX-NEW documents carry it): an sdt
    // wrapping a whole body paragraph - the paragraph lives in the
    // section body, the honest `Other(w:sdt)` discharges.
    let body = format!(
        concat!(r#"{}<w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,),
        sdt(r#"<w:p><w:r><w:t xml:space="preserve">dentro</w:t></w:r></w:p>"#),
    );
    let document = parse_parts(&body, &rels(&[]), &[]);
    assert_eq!(document.sections[0].body.len(), 1);
    let Block::Paragraph(paragraph) = &document.sections[0].body[0] else {
        panic!("the sdt content is a body paragraph");
    };
    assert_eq!(para_text(paragraph), "dentro");
    assert!(
        !features(&document).contains(&&Feature::Other("w:sdt".to_owned())),
        "the sdt wrapper is transparent, got {:?}",
        features(&document)
    );
}

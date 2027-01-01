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
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 tests of the part `w:fldSimple` law (DOCX-NEW campaign, causa
//! 16 HF-PAGE-TBL): a `w:fldSimple` whose instruction is PAGE or
//! NUMPAGES - the two `FieldValues` channels - becomes the per-page
//! PLACEHOLDER (`RunContent::Field`) inside a header/footer part:
//! the cached runs do not flow (the golden evaluates per page, the
//! stale cache is never rendered), no honest reason stands, and the
//! engine's per-page machinery resolves the value (the part composes
//! through `HfSlot::PerPage`, `part_carries_fields` seeing the
//! placeholder even inside a table cell).
//!
//! The old T20b frontier killed the WHOLE part for any fldSimple
//! (`parse_fld_simple` reported `Feature::Field` unconditionally and
//! `compose_hf_lines` returns empty for a part carrying the reason at
//! its name) - measured on L3-27: the golden's even footer renders
//! its "Page 2" table bar and the paragraph below it, we rendered
//! NOTHING (recall 86.4, class D for the missing rows).

mod common;

use common::{W_NS, docx_bytes, docx_with_parts, wrap_body};
use docx_model::{RunContent, parse};
use ooxml_pkg::Package;

fn parse_footer(inner: &str) -> docx_model::Document {
    let body = concat!(
        r#"<w:p><w:r><w:t>testo</w:t></w:r></w:p>"#,
        r#"<w:sectPr><w:footerReference w:type="default" r:id="rId7"/>"#,
        r#"<w:pgSz w:w="11906" w:h="16838"/></w:sectPr>"#,
    );
    let rels = r#"<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId7" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer" Target="footer1.xml"/></Relationships>"#;
    let footer = format!(r#"<?xml version="1.0"?><w:ftr xmlns:w="{W_NS}">{inner}</w:ftr>"#);
    let package = Package::from_bytes(&docx_with_parts(
        &wrap_body(body),
        rels,
        &[("word/footer1.xml", &footer)],
    ))
    .expect("package opens");
    parse(&package).expect("parse succeeds")
}

fn field_reasons(document: &docx_model::Document) -> Vec<&str> {
    document
        .unsupported_features()
        .iter()
        .filter(|found| matches!(found.feature, docx_model::Feature::Field))
        .map(|found| found.location.as_str())
        .collect()
}

fn block_field_instructions(blocks: &[docx_model::Block], found: &mut Vec<String>) {
    for block in blocks {
        match block {
            docx_model::Block::Paragraph(paragraph) => {
                for run in &paragraph.runs {
                    for content in &run.content {
                        if let RunContent::Field(field) = content {
                            found.push(field.instruction.clone());
                        }
                    }
                }
            }
            docx_model::Block::Table(table) => {
                for row in &table.rows {
                    for cell in &row.cells {
                        block_field_instructions(&cell.content, found);
                    }
                }
            }
            // `Block` is non-exhaustive: anything else carries no
            // runs.
            _ => {}
        }
    }
}

fn part_field_instructions(document: &docx_model::Document) -> Vec<String> {
    let part = document
        .header_footer_parts
        .get("word/footer1.xml")
        .expect("the footer part is parsed");
    // The blocks carry every paragraph and table of the part (the
    // flat `paragraphs` list is the legacy duplicate view).
    let mut found = Vec::new();
    block_field_instructions(&part.blocks, &mut found);
    found
}

#[test]
fn page_fldsimple_in_a_part_becomes_the_per_page_placeholder() {
    // Law L-PARTFLDSIMPLE: PAGE in a part = the placeholder, no
    // honest reason, the cached runs never flow.
    let document = parse_footer(
        r#"<w:p><w:r><w:t xml:space="preserve">Pag. </w:t></w:r><w:fldSimple w:instr=" PAGE "><w:r><w:t>1</w:t></w:r></w:fldSimple></w:p>"#,
    );
    assert_eq!(field_reasons(&document), Vec::<&str>::new());
    assert_eq!(
        part_field_instructions(&document),
        vec![" PAGE ".to_string()]
    );
}

#[test]
fn numpages_fldsimple_in_a_part_becomes_the_placeholder() {
    let document = parse_footer(
        r#"<w:p><w:fldSimple w:instr=" NUMPAGES "><w:r><w:t>9</w:t></w:r></w:fldSimple></w:p>"#,
    );
    assert_eq!(field_reasons(&document), Vec::<&str>::new());
    assert_eq!(
        part_field_instructions(&document),
        vec![" NUMPAGES ".to_string()]
    );
}

#[test]
fn other_fldsimple_in_a_part_flows_its_saved_result() {
    // L-PARTCACHE (R-13): like the same field written with its
    // `w:fldChar` marks, and like the body.
    let document = parse_footer(
        r#"<w:p><w:fldSimple w:instr=" TITLE "><w:r><w:t>capitolo</w:t></w:r></w:fldSimple></w:p>"#,
    );
    assert_eq!(field_reasons(&document), Vec::<&str>::new());
    assert!(part_field_instructions(&document).is_empty());
    let part = &document.header_footer_parts["word/footer1.xml"];
    assert_eq!(
        part.paragraphs[0].runs[0].content,
        vec![RunContent::Text("capitolo".to_string())]
    );
    // Without one nothing shows, and the reason says so.
    let document = parse_footer(r#"<w:p><w:fldSimple w:instr=" TITLE "/></w:p>"#);
    assert_eq!(field_reasons(&document), vec!["word/footer1.xml"]);
}

#[test]
fn a_repeated_title_becomes_the_placeholder() {
    // L-STYLEREF (R-13): the page tells which title, so the saved one
    // never shows.
    let document = parse_footer(
        r#"<w:p><w:fldSimple w:instr=" STYLEREF &quot;Heading 1&quot; "><w:r><w:t>capitolo</w:t></w:r></w:fldSimple></w:p>"#,
    );
    assert_eq!(
        part_field_instructions(&document),
        vec![" STYLEREF \"Heading 1\" ".to_string()]
    );
    assert_eq!(field_reasons(&document), Vec::<&str>::new());
}

#[test]
fn page_fldsimple_inside_a_part_table_becomes_the_placeholder() {
    // The L3-27 shape: the field lives in a TABLE CELL of the part -
    // the placeholder must attach there (the engine's
    // `part_carries_fields` walks the blocks).
    let document = parse_footer(concat!(
        r#"<w:tbl><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
        r#"<w:tr><w:tc><w:p>"#,
        r#"<w:fldSimple w:instr=" PAGE "><w:r><w:t>2</w:t></w:r></w:fldSimple>"#,
        r#"</w:p></w:tc></w:tr></w:tbl>"#,
    ));
    assert_eq!(field_reasons(&document), Vec::<&str>::new());
    assert_eq!(
        part_field_instructions(&document),
        vec![" PAGE ".to_string()]
    );
}

#[test]
fn tblppr_without_horzanchor_floats_the_body_table() {
    // Law L-TBLPPR-NOHORZ (the BODY half - probe v14: the in-flow
    // border renders at the filo): a body `w:tblpPr` without
    // `w:horzAnchor` leaves the table IN FLOW - no honest
    // `Feature::Table`, the declared floating stays `None`. The PART
    // half is the causa-16 errata L-PARTTBLFLOAT (a footer/header
    // table with `vertAnchor="text"` floats with the anchor-text
    // base - pinned in `part_tblfloat.rs`).
    let package = Package::from_bytes(&docx_bytes(&wrap_body(concat!(
        r#"<w:tbl><w:tblPr>"#,
        r#"<w:tblpPr w:leftFromText="187" w:rightFromText="187" w:vertAnchor="text" w:tblpY="1"/>"#,
        r#"</w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
        r#"<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
    ))))
    .expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let table_reasons: Vec<&str> = document
        .unsupported_features()
        .iter()
        .filter(|found| matches!(found.feature, docx_model::Feature::Table))
        .map(|found| found.location.as_str())
        .collect();
    assert_eq!(table_reasons, Vec::<&str>::new());
    let docx_model::Block::Table(table) = &document.sections[0].body[0] else {
        panic!("the first body block is the table");
    };
    // Errata L-FIX-173-C (scoped): a body `vertAnchor="text"` table
    // with no `horzAnchor` floats at the margin only when `tblpY` is
    // negative (L5-173 title bar). With `tblpY >= 0` it anchors to the
    // column (law L-FLOATBESIDE): the engine keeps it in flow only when
    // the text has no room beside it.
    let floating = table.props.floating.as_ref().expect("the placement");
    assert_eq!(floating.horz_anchor, docx_model::HorzAnchor::AnchorText);
}

#[test]
fn tblppr_without_horzanchor_and_negative_tbl_py_floats_the_body_table() {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(concat!(
        r#"<w:tbl><w:tblPr>"#,
        r#"<w:tblpPr w:leftFromText="187" w:rightFromText="187" w:vertAnchor="text" w:tblpY="-449"/>"#,
        r#"</w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>"#,
        r#"<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
    ))))
    .expect("package opens");
    let document = parse(&package).expect("parse succeeds");
    let docx_model::Block::Table(table) = &document.sections[0].body[0] else {
        panic!("the first body block is the table");
    };
    assert!(
        table.props.floating.is_some(),
        "a body text-anchored tblpPr with negative tblpY and no horzAnchor floats at the margin"
    );
}

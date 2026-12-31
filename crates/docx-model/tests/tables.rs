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

//! L1 tests of the table parser (task T17a, interface I-02
//! amendment, campaign "50 uguali"): `w:tbl` enters the model as a
//! typed structure - grid, rows, cells with span/vMerge/shd/tcW,
//! cell paragraphs reusing the paragraph model. The vocabulary gate
//! keeps `Feature::Table` for everything outside the measured
//! subset (T17 passo 0 census: 98 tables, `tblLayout=fixed` always,
//! no direct tblInd/tblCellMar/tblBorders/trHeight/...): the
//! fallback stays honest while rendering arrives with T17e.
//!
//! RED stage: compile-time - the `Table.style_id` and the
//! `TableCell.shd`/`TableCell.width` fields do not exist yet.

mod common;

use common::{docx_bytes, wrap_body};
use docx_model::parse;
use docx_model::{Block, Color, Document, Feature, TableAlignment, TableLook, TableWidth, VMerge};
use mantoconvert_units::Twips;
use ooxml_pkg::Package;

/// Parse a body fragment wrapped into a full single-section
/// document.
fn parse_body(inner: &str) -> Document {
    let package = Package::from_bytes(&docx_bytes(&wrap_body(inner))).expect("package opens");
    parse(&package).expect("parse succeeds")
}

/// The unsupported features, for assertions.
fn features(document: &Document) -> Vec<&Feature> {
    document
        .unsupported_features()
        .iter()
        .map(|found| &found.feature)
        .collect()
}

/// The first body block as a table, or panic.
fn first_table(document: &Document) -> &docx_model::Table {
    let Block::Table(table) = &document.sections[0].body[0] else {
        panic!("the first body block is not a table");
    };
    table
}

/// The measured vocabulary table prologue: style, auto width, fixed
/// layout and the (inert for this vocabulary) conditional-format
/// hints.
const TABLE_PR: &str = r#"<w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr>"#;

/// A two-column grid, as the laundered corpus writes it.
const TABLE_GRID: &str = r#"<w:tblGrid><w:gridCol w:w="4675"/><w:gridCol w:w="4675"/></w:tblGrid>"#;

#[test]
fn in_vocabulary_table_parses_into_the_model() {
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:tcPr><w:tcW w:w="4675" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>Cella uno</w:t></w:r></w:p></w:tc><w:tc><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="F2DCDB"/></w:tcPr><w:p><w:r><w:t>Cella due</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
    ));

    let table = first_table(&document);
    assert_eq!(
        table.grid,
        vec![Twips::new(4675), Twips::new(4675)],
        "the grid is honored verbatim (law L1)"
    );
    assert_eq!(
        table.style_id.as_deref(),
        Some("Grigliatabella"),
        "the table style reference travels to the style stage (T17b)"
    );
    assert_eq!(table.props.width, TableWidth::Auto);
    assert_eq!(table.rows.len(), 1);

    let cells = &table.rows[0].cells;
    assert_eq!(cells.len(), 2);
    // First cell: dxa width, no merge, no shading, one paragraph.
    assert_eq!(cells[0].grid_span, 1);
    assert_eq!(cells[0].v_merge, VMerge::None);
    assert_eq!(cells[0].width, TableWidth::Fixed(Twips::new(4675)));
    assert_eq!(cells[0].shd, None);
    assert_eq!(cells[0].content.len(), 1);
    let Block::Paragraph(paragraph) = &cells[0].content[0] else {
        panic!("cell content is the paragraph model");
    };
    assert_eq!(paragraph.runs.len(), 1);
    // Second cell: no tcW declared, clear shading with a hex fill.
    assert_eq!(cells[1].width, TableWidth::Auto);
    assert_eq!(
        cells[1].shd,
        Some(Color {
            r: 0xF2,
            g: 0xDC,
            b: 0xDB
        }),
        "shd clear + hex fill is the cell background color (law L6)"
    );

    assert!(
        !features(&document).contains(&&Feature::Table),
        "the measured vocabulary is inside the perimeter, got {:?}",
        features(&document)
    );
}

#[test]
fn table_cell_text_stays_out_of_the_paragraph_flow() {
    // I-02 decision 2 stands: the R-13 flow carries body paragraphs
    // only; the cell text lives in the model, not in the extract.
    let document = parse_body(&format!(
        r#"<w:p><w:r><w:t>prima</w:t></w:r></w:p><w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:p><w:r><w:t>dentro la tabella</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p><w:r><w:t>dopo</w:t></w:r></w:p>"#
    ));
    let texts: Vec<String> = document
        .text_paragraphs()
        .into_iter()
        .map(|paragraph| paragraph.text)
        .collect();
    assert_eq!(texts, ["prima", "dopo"]);
    assert_eq!(document.sections[0].body.len(), 3);
    assert!(matches!(&document.sections[0].body[1], Block::Table(_)));
}

#[test]
fn vmerge_restart_and_bare_continue() {
    // ECMA-376: `w:vMerge` without `w:val` continues the merge of
    // the cell above; `restart` opens the region.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:tcPr><w:vMerge w:val="restart"/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge/></w:tcPr><w:p/></w:tc></w:tr><w:tr><w:tc><w:tcPr><w:vMerge w:val="continue"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    let table = first_table(&document);
    assert_eq!(table.rows[0].cells[0].v_merge, VMerge::Restart);
    assert_eq!(table.rows[1].cells[0].v_merge, VMerge::Continue);
    assert_eq!(table.rows[2].cells[0].v_merge, VMerge::Continue);
}

#[test]
fn gridspan_is_carried_verbatim() {
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>caption</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
    ));
    let table = first_table(&document);
    assert_eq!(table.rows[0].cells.len(), 1);
    assert_eq!(table.rows[0].cells[0].grid_span, 2);
    // No inner vertical border through a span (law L5): pure
    // rendering consequence, the model carries the span only.
    assert!(
        !features(&document).contains(&&Feature::Table),
        "gridSpan is in the measured vocabulary, got {:?}",
        features(&document)
    );
}

#[test]
fn shd_without_fill_or_with_auto_is_no_shading() {
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:tcPr><w:shd w:val="clear" w:color="auto" w:fill="auto"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:shd w:val="clear"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    let table = first_table(&document);
    assert_eq!(table.rows[0].cells[0].shd, None);
    assert_eq!(table.rows[0].cells[1].shd, None);
    assert!(
        !features(&document).contains(&&Feature::Table),
        "auto or missing fill is no shading, got {:?}",
        features(&document)
    );
}

#[test]
fn shd_with_a_non_clear_val_keeps_the_feature() {
    // Only `clear` + hex fill is measured (18 cells, F2DCDB);
    // anything else is out of the subset and stays honest. G3
    // (law L-SOLIDSHD) re-pin: `solid` is now a modeled value (the
    // w:color band) - the honest reason belongs to the OTHER
    // non-clear values, `gradient` here.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:tcPr><w:shd w:val="gradient" w:fill="F2DCDB"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&document).contains(&&Feature::Table));
    // The structure is still parsed: the note marks the fallback,
    // it never drops content.
    assert!(matches!(&document.sections[0].body[0], Block::Table(_)));
}

#[test]
fn autofit_with_a_declared_grid_renders_on_the_grid() {
    // DOCX-NEW causa 11 (law L-AUTOFIT-GRID), re-pin of the old
    // "autofit keeps the feature" law: a table without
    // tblLayout=fixed - the element missing OR explicitly autofit -
    // WITH a declared grid renders ON the grid (measured on the
    // L2-23 golden: the cell marker sits exactly at the declared
    // boundary, cumsum 4398tw + margin = 292.10pt). The honest
    // `Feature::Table` discharges; an empty grid keeps it (the
    // content-driven autofit algorithm stays out of the perimeter,
    // declared lacuna). The explicit-autofit flavor follows the
    // same gate (unmeasured alone, zero solo carriers).
    let autofit = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblLayout w:type="autofit"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&autofit).contains(&&Feature::Table),
        "an autofit table with a declared grid renders on the grid"
    );

    let bare = parse_body(&format!(
        r#"<w:tbl>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&bare).contains(&&Feature::Table),
        "a table without tblLayout and with a grid renders on the grid"
    );
    // Both still parse: the grid is there in both.
    assert_eq!(first_table(&autofit).grid.len(), 2);
    assert_eq!(first_table(&bare).grid.len(), 2);
}

#[test]
fn missing_grid_keeps_the_feature() {
    // The geometry is the grid cumsum (law L1): without a declared
    // grid there is nothing to lay out - honest fallback, structure
    // still parsed.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}<w:tr><w:tc><w:p><w:r><w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&document).contains(&&Feature::Table));
    let table = first_table(&document);
    assert!(table.grid.is_empty());
    assert_eq!(table.rows.len(), 1);
}

#[test]
fn gridcol_without_width_keeps_the_feature() {
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}<w:tblGrid><w:gridCol/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&document).contains(&&Feature::Table));
}

/// Law L-ROWJC (R-19): the alignment of the last row that declares one is
/// the alignment of a table that declares none.
#[test]
fn the_last_row_alignment_aligns_the_table() {
    let aligned = |table: &str, rows: &[&str]| {
        let rows: String = rows
            .iter()
            .map(|jc| match *jc {
                "" => r#"<w:tr><w:tc><w:p/></w:tc></w:tr>"#.to_string(),
                jc => format!(
                    r#"<w:tr><w:trPr><w:jc w:val="{jc}"/></w:trPr><w:tc><w:p/></w:tc></w:tr>"#
                ),
            })
            .collect();
        let document = parse_body(&format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="2000" w:type="dxa"/>{table}</w:tblPr>{TABLE_GRID}{rows}</w:tbl>"#
        ));
        assert!(!features(&document).contains(&&Feature::Table));
        first_table(&document).props.alignment
    };
    assert_eq!(aligned("", &["", ""]), None);
    assert_eq!(
        aligned("", &["", "center", ""]),
        Some(TableAlignment::Center)
    );
    assert_eq!(
        aligned("", &["center", "", "end"]),
        Some(TableAlignment::Right)
    );
    assert_eq!(aligned("", &["center", "left"]), Some(TableAlignment::Left));
    assert_eq!(
        aligned(r#"<w:jc w:val="left"/>"#, &["center", "center"]),
        Some(TableAlignment::Left),
        "the table's own alignment wins"
    );
}

#[test]
fn row_jc_and_cell_marks_are_benign() {
    // DOCX-NEW causa 12 (law L-TBLJC-BENIGN), measured with the
    // surgical A/B probe on the L4-92 carrier (the only large
    // carrier): removing ONLY the trPr/w:jc (23) or ONLY the
    // noWrap+hideMark cell marks (25) changes NOTHING in the LO
    // rendering (161/161 words identical) - both are inert there,
    // so they count as skipped transparency and never keep the
    // honest reason. L-ROWJC: the table of the carrier declares an
    // alignment of its own, and only that leaves the row's inert.
    let document = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblW w:w="2000" w:type="dxa"/><w:jc w:val="center"/></w:tblPr>{TABLE_GRID}<w:tr><w:trPr><w:jc w:val="center"/></w:trPr><w:tc><w:tcPr><w:noWrap/><w:hideMark/><w:tcW w:w="2000" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "the inert row alignment and cell marks never keep the reason"
    );
    let skipped = document.skipped_elements();
    assert!(
        skipped.iter().any(|s| s.element == "w:trPr/w:jc"),
        "the row alignment counts as skipped transparency"
    );
    assert!(
        skipped.iter().any(|s| s.element == "w:noWrap"),
        "noWrap counts as skipped transparency"
    );
    assert!(
        skipped.iter().any(|s| s.element == "w:hideMark"),
        "hideMark counts as skipped transparency"
    );
}

#[test]
fn tblpr_jc_parses_into_the_alignment_field() {
    // DOCX-NEW causa 12 (law L-TBLJC), measured on the L2-18
    // golden (the dedicated alignment document): left/start keep
    // the border at the box left, center shifts it by
    // (box - table)/2, right/end align the right edges; start
    // renders as LEFT and end as RIGHT (golden: start at 77.75
    // like left, end at 241.35 like right). An unknown value keeps
    // the honest `Feature::Table` reason.
    let document = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:jc w:val="center"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert_eq!(
        first_table(&document).props.alignment,
        Some(TableAlignment::Center),
        "a declared center parses into the alignment field"
    );
    assert!(
        !features(&document).contains(&&Feature::Table),
        "a known jc value discharges the honest reason"
    );

    let start = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:jc w:val="start"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert_eq!(
        first_table(&start).props.alignment,
        Some(TableAlignment::Left),
        "start maps to left (measured on the golden)"
    );

    let end = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:jc w:val="end"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert_eq!(
        first_table(&end).props.alignment,
        Some(TableAlignment::Right),
        "end maps to right (measured on the golden)"
    );

    let unknown = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:jc w:val="distribute"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        features(&unknown).contains(&&Feature::Table),
        "an unknown jc value keeps the honest reason"
    );
}

#[test]
fn row_properties_out_of_vocabulary_keep_the_feature() {
    // ERRATA (L-ATSPLIT, G3 verbale `TMP\g3\diag-tbl\verbale.md`
    // section A, probe m4cantsp): this pin used `w:cantSplit` as the
    // out-of-vocabulary example. cantSplit entered the measured
    // vocabulary as the law's atomicity co-requirement; `w:hidden`
    // takes its place (the trpr.rs suite pins the no-reason side of
    // the measured children).
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:trPr><w:trHeight w:val="400"/><w:hidden/><w:tblHeader/></w:trPr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&document).contains(&&Feature::Table));
    assert_eq!(first_table(&document).rows.len(), 1);
}

#[test]
fn cell_properties_out_of_vocabulary_keep_the_feature() {
    // T28k flip: the direct `w:tcBorders` of the DOCK-ADV cells
    // are inside the vocabulary now (the I-02 amendment) - no
    // reason stands for them. T28f flip: `w:vAlign` moved in too
    // (its own suite is `tvalign.rs`). The honest gate stays for
    // what the vocabulary still cannot carry: a percentage `tcW`
    // and the diagonal/inside sides of tcBorders.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:tcPr><w:tcW w:w="5000" w:type="pct"/></w:tcPr><w:p/></w:tc><w:tc><w:tcPr><w:tcBorders><w:tl2br w:val="single" w:sz="4"/></w:tcBorders></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&document).contains(&&Feature::Table));
    assert_eq!(first_table(&document).rows[0].cells.len(), 2);

    let borders = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:tcPr><w:tcBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/></w:tcBorders></w:tcPr><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&borders).contains(&&Feature::Table),
        "a direct tcBorders set is inside the vocabulary, got {:?}",
        features(&borders)
    );
}

#[test]
fn table_properties_out_of_vocabulary_keep_the_feature() {
    // T28j flip: the direct `tblInd`, `tblCellMar` and `tblBorders`
    // of the DOCK-ADV documents are inside the vocabulary now (the
    // I-02 amendment) - no reason stands for them. The honest gate
    // stays for what the vocabulary still cannot carry: here a
    // percentage `tblInd` and a `w:tblCellSpacing`.
    let document = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblLayout w:type="fixed"/><w:tblInd w:w="200" w:type="dxa"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "a direct dxa tblInd is inside the vocabulary, got {:?}",
        features(&document)
    );

    let cellmar = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblLayout w:type="fixed"/><w:tblCellMar><w:left w:w="200" w:type="dxa"/></w:tblCellMar></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&cellmar).contains(&&Feature::Table),
        "a direct tblCellMar is inside the vocabulary, got {:?}",
        features(&cellmar)
    );

    let borders = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblLayout w:type="fixed"/><w:tblBorders><w:top w:val="single" w:sz="4"/></w:tblBorders></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&borders).contains(&&Feature::Table),
        "a direct tblBorders set is inside the vocabulary, got {:?}",
        features(&borders)
    );

    let pct_ind = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblLayout w:type="fixed"/><w:tblInd w:w="10" w:type="pct"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&pct_ind).contains(&&Feature::Table));

    let spacing = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblLayout w:type="fixed"/><w:tblCellSpacing w:w="20" w:type="dxa"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&spacing).contains(&&Feature::Table));
}

#[test]
fn nested_table_parses_with_no_feature_note() {
    // T22b: nesting enters the vocabulary - the structure is
    // parsed (I-02 decision 3) and the blanket nesting note is
    // gone; the honest reasons stay with the out-of-vocabulary
    // shapes (`missing_grid` below).
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:p><w:r><w:t>esterna</w:t></w:r></w:p><w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:p><w:r><w:t>interna</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "a well-formed nested table is inside the perimeter, got {:?}",
        features(&document)
    );
    let table = first_table(&document);
    let Block::Table(nested) = &table.rows[0].cells[0].content[1] else {
        panic!("the nested table lives in the cell content");
    };
    assert_eq!(nested.grid.len(), 2, "the nested grid is parsed");
}

#[test]
fn nested_table_without_a_grid_keeps_the_feature() {
    // The honest reason stays for the out-of-vocabulary shapes:
    // `parse_table`'s own grid check fires for a nested table too
    // (a pin - this holds before and after T22b).
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:p><w:r><w:t>esterna</w:t></w:r></w:p><w:tbl>{TABLE_PR}<w:tr><w:tc><w:p><w:r><w:t>interna</w:t></w:r></w:p></w:tc></w:tr></w:tbl></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&document).contains(&&Feature::Table));
    let table = first_table(&document);
    let Block::Table(nested) = &table.rows[0].cells[0].content[1] else {
        panic!("the nested table lives in the cell content");
    };
    assert!(nested.grid.is_empty());
}

#[test]
fn tbl_look_parses_into_the_flags() {
    // C5a re-pin (DOCX-NEW2 causa C5a, laws L-BAND1..3): the
    // conditional-format hints LEFT the benign allowlist - they
    // parse into `TableProps.look` (the `w:tblStylePr` fills they
    // select render since C5a). Never a fallback reason, never
    // counted as skipped. The `w:val="04A0"` bitmask is redundant
    // with the attributes - the explicit flags win.
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "tblLook is not a fallback reason, got {:?}",
        features(&document)
    );
    assert!(
        !document
            .skipped_elements()
            .iter()
            .any(|skipped| skipped.element == "w:tblLook"),
        "tblLook is parsed, not skipped"
    );
    let table = first_table(&document);
    assert_eq!(
        table.props.look,
        TableLook {
            first_row: true,
            last_row: false,
            first_col: true,
            last_col: false,
            no_h_band: false,
            no_v_band: true,
        },
        "the look flags parse verbatim"
    );
}

#[test]
fn missing_tbl_look_reads_the_word_default() {
    // G3 (law L-SHD-SET, matrix T4 of
    // `TMP\g3\shdset\verbale-passo0.md`): a `w:tblPr` WITHOUT a
    // `w:tblLook` element reads as Word's documented default
    // `04A0` - firstRow and firstColumn selected, the v-band off,
    // the H band ON - not as "nothing selected, no banding" (LO
    // measured: the default look paints the firstRow fill and the
    // horz bands exactly like an explicit 04A0). Census: zero
    // tables without tblLook reference a style with conditional
    // formats in the whole measured park (128 certified + 244 G3 +
    // 148 DOCX-NEW) - the change is inert on frozen ink.
    let document = parse_body(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#,
    );
    let table = first_table(&document);
    assert_eq!(
        table.props.look,
        TableLook {
            first_row: true,
            last_row: false,
            first_col: true,
            last_col: false,
            no_h_band: false,
            no_v_band: true,
        },
        "a missing tblLook reads as the Word default 04A0 (matrix T4)"
    );
}

#[test]
fn sectpr_inside_a_cell_keeps_the_feature() {
    // A section break inside a cell paragraph is legal OOXML and
    // outside the subset: noted, and the section it would close is
    // not closed (the body section survives).
    let document = parse_body(&format!(
        r#"<w:tbl>{TABLE_PR}{TABLE_GRID}<w:tr><w:tc><w:p><w:pPr><w:sectPr><w:pgSz w:w="11906" w:h="16838"/></w:sectPr></w:pPr></w:p></w:tc></w:tr></w:tbl>"#
    ));
    assert!(features(&document).contains(&&Feature::Table));
    assert_eq!(
        document.sections.len(),
        1,
        "a cell sectPr must not close the body section"
    );
}

#[test]
fn table_overlap_never_is_benign_not_a_fallback_reason() {
    // DOCX-G3 L4-104 (verbatim, black-box): every floating table of the
    // form carries `w:tblOverlap w:val="never"` next to its `w:tblpPr`.
    // The value is the ECMA default for a floating table (the table
    // never overlaps its neighbours) and LibreOffice reads it as a
    // no-op. Before this law the element fell into the unknown-property
    // arm and dragged the whole document to the honest `Feature::Table`
    // fallback (the L4-104 SSIM 0,86 `Table@body` reason). `overlap` is
    // not measured and stays honest.
    let document = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblOverlap w:val="never"/><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        !features(&document).contains(&&Feature::Table),
        "tblOverlap never is not a fallback reason, got {:?}",
        features(&document)
    );
    let document = parse_body(&format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="TableGrid"/><w:tblOverlap w:val="overlap"/><w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>{TABLE_GRID}<w:tr><w:tc><w:p/></w:tc></w:tr></w:tbl>"#
    ));
    assert!(
        features(&document).contains(&&Feature::Table),
        "tblOverlap overlap stays honest, got {:?}",
        features(&document)
    );
}

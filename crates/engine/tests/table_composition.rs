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

//! L1 tests of the table cell composition (task T17c, campaign "50
//! uguali", interface I-08 amendment - ratifica differita alla
//! revisione di campagna, pattern batch T12). The laws come from the
//! T17 passo 0 probes (`TMP\t17\passo0\verbale-passo0.md`, black-box
//! on the golden master) and the T17c pre-RED census
//! (`TMP\t17\t17c\vmerge-restart-census.txt`: all 42 vMerge restart
//! cells of the campaign are single-line, zero continue cells carry
//! text):
//!
//! - **L1**: a cell paragraph shapes in the box `column - 216` tw
//!   wide (108 tw margin each side), at `column start + 108` from
//!   the table's left border - the grid is honored verbatim, a
//!   `gridSpan` cell at the spanned width.
//! - **L2**: the row height is the max across the row's cells of
//!   the cell content height - `ascent(first) + steps + descent
//!   (last)` with the same R-02/R-04 arithmetic the paginator
//!   places body text with (a single-line Calibri probe row: 176 +
//!   44 = 220 tw = the measured 13.40 pt pitch at 11 pt). An empty
//!   cell counts one pilcrow line; a `vMerge` continue cell
//!   composes nothing (law L5: the continued region belongs to its
//!   restart row); a restart cell contributes to its own row.
//! - **L7**: the cell paragraphs resolve on the table style's pPr
//!   underlay (`resolve_cell_paragraph`, T17b): the Grigliatabella
//!   `after=0 line=240` wins over the docDefaults.
//! - **Isolation ended at T17e**: the cell composition shaped on its
//!   own font table so the PDF bytes could not move while the render
//!   was missing; the render now merges the two tables (dedup by
//!   bytes + face index) and the cell text lands in the page lines -
//!   the `Feature::Table` fallback reason of the walk is discharged
//!   (an in-vocabulary table converts).
//!
//! Probe face at 11 pt: A = 176 tw, D = 44 tw, auto-240 step = 220
//! tw; a letter advances 5.5 pt, a space 2.75 pt. Column 4000 tw
//! boxes at 3784 tw = 189.2 pt: the 8-word fixture text (195.25 pt)
//! wraps to 2 lines, the 7-word one (170.5 pt) fits; column 2000 tw
//! boxes at 1784 tw = 88.2 pt: the 7-word text wraps to 3 lines.

mod support;

use docx_model::{Border, BorderStyle, Color, HeightRule, TrHeight, VMerge};
use docx_styles::CellMargins;
use engine::compose::{ComposedTable, ComposedTableCell};
use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use layout::CellBlock;
use mantoconvert_units::Twips;
use pdf_out::{RenderLine, RenderTableStroke, RenderTableVertical};
use shaping::LineRule;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles: docDefaults (Probe 11 pt, after=200,
/// line=276), an empty default paragraph style and the table chain
/// `Grigliatabella` -> `Tabellanormale` exactly as the campaign
/// census dumped it (`TMP\t17\passo0\census-table-styles.txt`).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="200" w:line="276" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>"#,
            r#"<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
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
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One probe run at 11 pt.
fn run(text: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r>"#,
        ),
        text
    )
}

/// One cell paragraph with the probe run.
fn para(text: &str) -> String {
    format!("<w:p>{}</w:p>", run(text))
}

/// One empty cell paragraph (the pilcrow case).
fn empty_para() -> String {
    "<w:p></w:p>".to_string()
}

/// One cell: `w:tcW` and raw `w:tcPr` properties (vMerge, gridSpan,
/// shd) around its paragraph content.
fn cell(width: u32, props: &str, paragraphs: &str) -> String {
    format!(
        concat!(r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/>{}</w:tcPr>{}</w:tc>"#,),
        width, props, paragraphs
    )
}

/// One row of cells.
fn row(cells: &str) -> String {
    format!("<w:tr>{cells}</w:tr>")
}

/// One Grigliatabella table with a fixed layout and the given grid.
fn table(grid: &[i32], rows: &str) -> String {
    let cols: String = grid
        .iter()
        .map(|w| format!(r#"<w:gridCol w:w="{w}"/>"#))
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid>{}</w:tblGrid>{}</w:tbl>"#,
        ),
        cols, rows
    )
}

/// The 8-word fixture text: 195.25 pt - two lines in a 4000 tw
/// column (189.2 pt), one line in a span of two such columns.
fn wide_text() -> String {
    "aaaa bbbb cccc dddd eeee ffff gggg hhhh".to_string()
}

/// The 7-word fixture text: 170.5 pt - one line at 189.2 pt, three
/// lines at 88.2 pt (a 2000 tw column).
fn mid_text() -> String {
    "aaaa bbbb cccc dddd eeee ffff gggg".to_string()
}

/// Composes a document whose body carries one paragraph ("Body
/// text", body[0]) and the raw `body` XML (body[1] on) against the
/// corpus styles.
fn fixture(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(body)
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The single composed table of a fixture.
fn the_table(composed: &Composed) -> &ComposedTable {
    assert_eq!(composed.tables.len(), 1, "one table in the fixture");
    &composed.tables[0]
}

/// One cell of a fixture table.
fn the_cell(composed: &Composed, row: usize, column: usize) -> &ComposedTableCell {
    &the_table(composed).rows[row].cells[column]
}

/// The host cell of a nested-table fixture: the outer table
/// interned AFTER the nested one (`tables[1]`), row 0, cell 0.
fn the_host_cell(composed: &Composed) -> &ComposedTableCell {
    assert_eq!(composed.tables.len(), 2, "nested fixture: two tables");
    &composed.tables[1].rows[0].cells[0]
}

#[test]
fn cell_shapes_at_the_column_minus_216_box() {
    // Law L1: the cell text boxes at column start + 108 from the
    // table's left border, 216 tw narrower than the column. The
    // 8-word text (195.25 pt) wraps to two lines in the 4000 tw
    // column (189.2 pt) and would fit in the raw column - the box
    // is what breaks. The boundary stands on 3999: 5714 ten-thousandths
    // of 7000 (R-41, the same table measured in LibreOffice, sonda113).
    let dir = TempDir::new("cell-box");
    let body = table(
        &[4000, 3000],
        &row(&(cell(4000, "", &para(&wide_text())) + &cell(3000, "", &para("beta")))),
    );
    let composed = fixture(&dir, &body);
    let cell = the_cell(&composed, 0, 0);
    assert_eq!(cell.paragraphs.len(), 1);
    let paragraph = &cell.paragraphs[0];
    assert_eq!(paragraph.flow_lines.len(), 2);
    assert_eq!(paragraph.lines.len(), 2);
    assert!(!paragraph.lines[0].glyphs.is_empty(), "the text shaped");
    for line in &paragraph.flow_lines {
        assert_eq!(line.box_left_tw, 108);
        assert_eq!(line.box_width_tw, 3783);
    }
    let second = &the_cell(&composed, 0, 1).paragraphs[0];
    assert_eq!(second.flow_lines.len(), 1);
    assert_eq!(second.flow_lines[0].box_left_tw, 4107);
    assert_eq!(second.flow_lines[0].box_width_tw, 2785);
}

#[test]
fn row_height_is_the_max_across_cells() {
    // Law L2: A(176) + step(220) + D(44) = 440 for the two-line
    // cell, 220 for the single-line one - the row takes the max.
    let dir = TempDir::new("row-max");
    let body = table(
        &[4000, 3000],
        &row(&(cell(4000, "", &para(&wide_text())) + &cell(3000, "", &para("beta")))),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(the_table(&composed).rows[0].height_tw, 440);
}

#[test]
fn empty_cell_counts_one_pilcrow_line() {
    // Law L2: an empty cell is one empty paragraph - one pilcrow
    // line, no glyphs, the full 220 tw step (the measured 13.40 pt
    // rows of empty cells).
    let dir = TempDir::new("empty-cell");
    let body = table(
        &[4000, 3000],
        &row(&(cell(4000, "", &empty_para()) + &cell(3000, "", &empty_para()))),
    );
    let composed = fixture(&dir, &body);
    let cell = the_cell(&composed, 0, 0);
    assert_eq!(cell.paragraphs.len(), 1);
    assert_eq!(cell.paragraphs[0].flow_lines.len(), 1);
    assert_eq!(cell.paragraphs[0].lines[0].glyphs.len(), 0);
    assert_eq!(the_table(&composed).rows[0].height_tw, 220);
}

#[test]
fn continue_cells_compose_nothing() {
    // Law L5: the continued region belongs to its restart row - a
    // vMerge continue cell carries no text and no height; the
    // restart cell composes and contributes to its own row.
    let dir = TempDir::new("vmerge-continue");
    let restart = cell(4000, r#"<w:vMerge w:val="restart"/>"#, &para("alpha"));
    let normal = cell(3000, "", &para("beta"));
    let cont = cell(4000, r#"<w:vMerge w:val="continue"/>"#, &para("dropped"));
    let after = cell(3000, "", &para("gamma"));
    let body = table(
        &[4000, 3000],
        &(row(&(restart + &normal)) + &row(&(cont + &after))),
    );
    let composed = fixture(&dir, &body);
    let table = the_table(&composed);
    assert_eq!(table.rows[0].height_tw, 220);
    assert_eq!(table.rows[0].cells[0].v_merge, VMerge::Restart);
    assert_eq!(table.rows[0].cells[0].paragraphs.len(), 1);
    assert_eq!(table.rows[1].height_tw, 220);
    assert_eq!(table.rows[1].cells[0].v_merge, VMerge::Continue);
    assert!(
        table.rows[1].cells[0].paragraphs.is_empty(),
        "a continue cell composes nothing"
    );
}

#[test]
fn gridspan_cell_shapes_at_the_spanned_width() {
    // Law L1: a gridSpan cell boxes at the spanned width (4000 tw
    // of two 2000 tw columns) - the 7-word text (170.5 pt) fits
    // there in one line and wraps to three in the single column.
    // The shd fill travels to the composed cell (law L6, render at
    // T17e).
    let dir = TempDir::new("gridspan");
    let spanned = cell(
        4000,
        concat!(
            r#"<w:gridSpan w:val="2"/>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="F2DCDB"/>"#,
        ),
        &para(&mid_text()),
    );
    let narrow = cell(
        2000,
        r#"<w:shd w:val="clear" w:color="auto" w:fill="F2DCDB"/>"#,
        &para(&mid_text()),
    );
    let plain = cell(2000, "", &para("zz"));
    let body = table(&[2000, 2000], &(row(&spanned) + &row(&(narrow + &plain))));
    let composed = fixture(&dir, &body);
    let table = the_table(&composed);
    assert_eq!(table.rows[0].cells[0].span, 2);
    let spanned = &table.rows[0].cells[0].paragraphs[0];
    assert_eq!(spanned.flow_lines.len(), 1);
    assert_eq!(spanned.flow_lines[0].box_left_tw, 108);
    assert_eq!(spanned.flow_lines[0].box_width_tw, 3784);
    assert_eq!(table.rows[0].height_tw, 220);
    assert_eq!(
        table.rows[0].cells[0].shd,
        Some(Color {
            r: 0xF2,
            g: 0xDC,
            b: 0xDB
        })
    );
    let narrow = &table.rows[1].cells[0].paragraphs[0];
    assert_eq!(narrow.flow_lines.len(), 3);
    assert_eq!(narrow.flow_lines[0].box_width_tw, 1784);
    // A(176) + two steps (440) + D(44) = 660: the row takes the max.
    assert_eq!(table.rows[1].height_tw, 660);
}

#[test]
fn the_table_style_resolution_travels() {
    // T17b consumed end to end: the composed table carries the
    // resolved chain - the six single 0.5 pt sides from
    // Grigliatabella, the 0/108/0/108 margins and the 0 indent from
    // Tabellanormale.
    let dir = TempDir::new("resolution");
    let body = table(&[4000], &row(&cell(4000, "", &para("alpha"))));
    let composed = fixture(&dir, &body);
    let resolution = &the_table(&composed).resolution;
    let side = Border {
        style: BorderStyle::Single,
        size_eighths: 4,
        color: None,
    };
    assert_eq!(resolution.borders.top, Some(side.clone()));
    assert_eq!(resolution.borders.bottom, Some(side.clone()));
    assert_eq!(resolution.borders.left, Some(side.clone()));
    assert_eq!(resolution.borders.right, Some(side.clone()));
    assert_eq!(resolution.borders.inside_h, Some(side.clone()));
    assert_eq!(resolution.borders.inside_v, Some(side));
    // T28j law L5: the margins always resolve - the chain-declared
    // set lands as the four sides (the old `Option` gap closed).
    assert_eq!(
        resolution.cell_margins,
        CellMargins {
            top: Twips::new(0),
            bottom: Twips::new(0),
            left: Twips::new(108),
            right: Twips::new(108),
        }
    );
    assert_eq!(resolution.indent, Some(Twips::new(0)));
    assert_eq!(the_table(&composed).grid, vec![Twips::new(4000)]);
    assert_eq!(the_table(&composed).section, 0);
}

#[test]
fn cell_paragraphs_resolve_on_the_table_style() {
    // Law L7 through the engine: the Grigliatabella pPr underlay
    // wins over the docDefaults (after=0, single spacing); a direct
    // w:spacing still wins over the style.
    let dir = TempDir::new("cell-resolution");
    let plain = para("alpha");
    let direct = format!(
        concat!(r#"<w:p><w:pPr><w:spacing w:after="100"/></w:pPr>{}</w:p>"#,),
        run("beta")
    );
    let body = table(
        &[4000, 3000],
        &row(&(cell(4000, "", &plain) + &cell(3000, "", &direct))),
    );
    let composed = fixture(&dir, &body);
    let plain = &the_cell(&composed, 0, 0).paragraphs[0];
    assert_eq!(plain.spacing_after_tw, 0);
    assert_eq!(plain.spacing_before_tw, 0);
    assert!(matches!(plain.line_rule, LineRule::Auto { line: 240 }));
    let direct = &the_cell(&composed, 0, 1).paragraphs[0];
    assert_eq!(direct.spacing_after_tw, 100);
}

#[test]
fn two_cell_paragraphs_step_the_boundary() {
    // Two single-line paragraphs in one cell: the R-04 boundary
    // (220 tw at after=0) sits between them - the same 440 tw as a
    // wrapped two-line cell.
    let dir = TempDir::new("cell-boundary");
    let two = para("alpha") + &para("beta");
    let body = table(&[4000], &row(&cell(4000, "", &two)));
    let composed = fixture(&dir, &body);
    let cell = the_cell(&composed, 0, 0);
    assert_eq!(cell.paragraphs.len(), 2);
    assert_eq!(cell.paragraphs[0].flow_lines.len(), 1);
    assert_eq!(cell.paragraphs[1].flow_lines.len(), 1);
    assert_eq!(the_table(&composed).rows[0].height_tw, 440);
}

#[test]
fn the_table_reason_is_discharged_by_the_render() {
    // Composing, paginating and rendering is converting: the walk no
    // longer owns the honest Feature::Table reason for an
    // in-vocabulary table (T17e). The parser's reasons stay for the
    // out-of-vocabulary shapes (no grid, nesting).
    let dir = TempDir::new("reason-discharged");
    let body = table(&[4000], &row(&cell(4000, "", &para("alpha"))));
    let composed = fixture(&dir, &body);
    assert_eq!(composed.decision, FallbackDecision::Convert);
}

#[test]
fn cell_text_reaches_the_page_lines() {
    // The render consumes the tables (T17e): the paginated document
    // carries the body paragraph and the cell lines together, sorted
    // by baseline (the wide text wraps to two lines at 1359/1579).
    let dir = TempDir::new("render-unchanged");
    let body = table(&[4000], &row(&cell(4000, "", &para(&wide_text()))));
    let composed = fixture(&dir, &body);
    assert_eq!(composed.document.pages.len(), 1);
    assert_eq!(composed.document.pages[0].lines.len(), 3);
    let baselines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    assert_eq!(baselines, vec![896, 1359, 1579]);
}

#[test]
fn cell_fonts_merge_into_the_render_fonts() {
    // The isolation law ended at T17e: a face only used inside cells
    // (ProbeTwo) enters the render fonts through the merge (dedup by
    // bytes + face index, first-write-wins maps), and the cell runs
    // reference it through the remap.
    let dir = TempDir::new("font-isolation");
    let probe_two = FaceSpec {
        family: "ProbeTwo".to_string(),
        ..FaceSpec::probe()
    };
    dir.write("ProbeTwo.ttf", &ttf(&probe_two));
    let other_run = concat!(
        r#"<w:r><w:rPr><w:rFonts w:ascii="ProbeTwo" w:hAnsi="ProbeTwo"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
        r#"<w:t xml:space="preserve">alpha</w:t></w:r>"#,
    );
    let cell_xml = format!("<w:p>{other_run}</w:p>");
    let body = table(&[4000], &row(&cell(4000, "", &cell_xml)));
    let composed = fixture(&dir, &body);
    assert_eq!(composed.document.fonts.len(), 2);
    // L-PSNAME: the name is the fixture's nameID 6 (the builder
    // convention writes family-subfamily; the plain construction used
    // to drop the Regular suffix).
    assert_eq!(composed.document.fonts[0].name, "Probe-Regular");
    assert_eq!(composed.document.fonts[1].name, "ProbeTwo-Regular");
    assert_eq!(composed.document.pages[0].lines[1].runs[0].font, 1);
    assert!(
        !the_cell(&composed, 0, 0).paragraphs[0].lines[0]
            .glyphs
            .is_empty()
    );
}

#[test]
fn a_nested_table_composes_and_interns_before_its_host() {
    // T22b: the nested table composes (law LN1: the declared grid
    // verbatim, the left border at the host cell's content-box
    // left) and interns into the walk's table vector BEFORE its
    // host - the host reserves its own index only after the
    // composition returns, so the cell block references the lower
    // index. The trailing empty paragraph collapses (law LN4: the
    // discriminator is "follows a table"), and no reason stands
    // for an in-vocabulary nesting: the composition converts.
    let dir = TempDir::new("nested-compose");
    let nested = table(
        &[1500, 1500],
        &row(&(cell(1500, "", &para("in")) + &cell(1500, "", &para("xx")))),
    );
    let outer = para("outer") + &nested + &empty_para();
    let body = table(&[4000], &row(&cell(4000, "", &outer)));
    let composed = fixture(&dir, &body);
    assert_eq!(composed.tables.len(), 2, "the nested table composes");
    assert_eq!(
        composed.tables[0].grid,
        vec![Twips::new(1500), Twips::new(1500)],
        "tables[0] is the nested one"
    );
    assert_eq!(composed.tables[1].grid, vec![Twips::new(4000)]);
    let cell = the_host_cell(&composed);
    assert_eq!(
        cell.paragraphs.len(),
        1,
        "the trailing empty paragraph collapses (LN4)"
    );
    assert_eq!(
        cell.blocks,
        vec![CellBlock::Paragraph(0), CellBlock::Table(0)]
    );
    // Law LN3: the host row height includes the nested footprint -
    // the paragraph (220) plus (rows+1)·bt + content
    // (2·10 + 220 = 240) = 460.
    assert_eq!(composed.tables[1].rows[0].height_tw, 460);
    assert_eq!(composed.decision, FallbackDecision::Convert);
}

#[test]
fn a_non_empty_trailing_paragraph_after_the_nested_table_is_kept() {
    // LN4 discriminates on emptiness: a paragraph with text after
    // the nested table stays and anchors at the footprint end
    // (220 + 240 + 220 = 680).
    let dir = TempDir::new("nested-kept");
    let nested = table(&[1500], &row(&cell(1500, "", &para("in"))));
    let outer = para("outer") + &nested + &para("tail");
    let body = table(&[4000], &row(&cell(4000, "", &outer)));
    let composed = fixture(&dir, &body);
    let cell = the_host_cell(&composed);
    assert_eq!(cell.paragraphs.len(), 2);
    assert_eq!(
        cell.blocks,
        vec![
            CellBlock::Paragraph(0),
            CellBlock::Table(0),
            CellBlock::Paragraph(1)
        ]
    );
    assert_eq!(composed.tables[1].rows[0].height_tw, 680);
}

#[test]
fn nested_cell_text_reaches_the_page_lines() {
    // The nested rows place through the same T17e render path:
    // the body, the host cell and the nested cell lines share the
    // page, sorted by baseline. LN1's anchor is visible in the
    // pen: the nested column-1 text sits one cell margin (108 tw) and
    // half its own sz-4 border (law L-HALFPEN) right of the host
    // cell's text.
    let dir = TempDir::new("nested-lines");
    let nested = table(
        &[1500, 1500],
        &row(&(cell(1500, "", &para("in")) + &cell(1500, "", &para("xx")))),
    );
    let outer = para("outer") + &nested + &empty_para();
    let body = table(&[4000], &row(&cell(4000, "", &outer)));
    let composed = fixture(&dir, &body);
    let page = &composed.document.pages[0];
    assert_eq!(composed.document.pages.len(), 1);
    assert_eq!(page.lines.len(), 4, "body, outer, in, xx - no pilcrow");
    let x_of = |line: &RenderLine| line.runs[0].x_tw.get();
    let outer_x = x_of(&page.lines[1]);
    let in_x = x_of(&page.lines[2]);
    assert_eq!(in_x - outer_x, 113, "LN1: the nested cell pen");
}

#[test]
fn nested_content_beyond_the_host_cell_is_clipped() {
    // LN2: the declared grid survives even beyond the host cell -
    // the render clips at the host cell's right border edge. The
    // col-3 text (starting beyond the clip) is dropped, the
    // straddling col-2 text stays whole (declared lacuna), and the
    // nested strokes end at the clip: the deepest horizontal end
    // on the page is the clip itself.
    let dir = TempDir::new("nested-clip");
    let nested = table(
        &[2000, 2500, 4000],
        &row(&(cell(2000, "", &para("aa"))
            + &cell(2500, "", &para("bb"))
            + &cell(4000, "", &para("cc")))),
    );
    let outer = para("outer") + &nested + &empty_para();
    let body = table(&[4000], &row(&cell(4000, "", &outer)));
    let composed = fixture(&dir, &body);
    let page = &composed.document.pages[0];
    assert_eq!(
        page.lines.len(),
        4,
        "body, outer, aa, bb - the cc line starts beyond the clip"
    );
    // The clip from the host geometry: the host's top exterior
    // stroke ends at right + hb (the highest stroke on the page);
    // the clip is one half-border further right.
    let strokes: Vec<&RenderTableStroke> = page
        .tables
        .iter()
        .flat_map(|table| &table.horizontals)
        .collect();
    let host_top = strokes
        .iter()
        .min_by_key(|stroke| stroke.top_tw.get())
        .expect("the host table strokes exist");
    let clip = host_top.x1_tw.get() + 5;
    assert_eq!(
        strokes.iter().map(|stroke| stroke.x1_tw.get()).max(),
        Some(clip),
        "the nested strokes are cut at the clip"
    );
    let verticals: Vec<&RenderTableVertical> = page
        .tables
        .iter()
        .flat_map(|table| &table.verticals)
        .collect();
    assert!(
        verticals.iter().all(|vertical| vertical.x_tw.get() < clip),
        "no vertical stroke beyond the clip"
    );
}

#[test]
fn a_table_without_a_grid_is_not_composed() {
    // A table the parser left without a grid (out of the measured
    // vocabulary) composes nothing: the walk keeps the honest
    // reason and the composition stays empty.
    let dir = TempDir::new("no-grid");
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tr>{}</w:tr></w:tbl>"#,
        ),
        cell(4000, "", &para("alpha"))
    );
    let composed = fixture(&dir, &body);
    assert!(composed.tables.is_empty());
    assert!(matches!(composed.decision, FallbackDecision::Fallback(_)));
}

#[test]
fn compose_feeds_the_row_height_declaration() {
    // T28c: the parser's `w:trHeight`/`w:tblHeader` travel through
    // the composition into the paginator's input; the natural
    // `height_tw` stays content-only (the declared height inflates
    // the layout, not the T17c composition).
    let dir = TempDir::new("trheight-feed");
    let body = table(
        &[4000],
        &format!(
            concat!(
                r#"<w:tr><w:trPr><w:trHeight w:val="284" w:hRule="exact"/>"#,
                r#"<w:tblHeader/></w:trPr>{}</w:tr><w:tr>{}</w:tr>"#,
            ),
            cell(4000, "", &para("alpha")),
            cell(4000, "", &para("beta")),
        ),
    );
    let composed = fixture(&dir, &body);
    let rows = &the_table(&composed).rows;
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0].tr_height,
        Some(TrHeight {
            val: Twips::new(284),
            rule: HeightRule::Exact,
        })
    );
    assert!(rows[0].tbl_header, "the header flag travels");
    assert_eq!(rows[1].tr_height, None);
    assert!(!rows[1].tbl_header);
    assert_eq!(rows[0].height_tw, 220, "the natural height is content-only");
}

#[test]
fn declared_row_height_reaches_the_page_strokes() {
    // T28c law L3, end to end: `exact 284` makes the row-0/row-1
    // boundary sit 284 tw below the table top (the natural row is
    // 220 + the 10 tw border stroke band reads the layout boundary);
    // row 1 keeps its natural height.
    let dir = TempDir::new("trheight-strokes");
    let body = table(
        &[4000],
        &format!(
            concat!(
                r#"<w:tr><w:trPr><w:trHeight w:val="284" w:hRule="exact"/>"#,
                r#"<w:tblHeader/></w:trPr>{}</w:tr><w:tr>{}</w:tr>"#,
            ),
            cell(4000, "", &para("alpha")),
            cell(4000, "", &para("beta")),
        ),
    );
    let composed = fixture(&dir, &body);
    assert_eq!(composed.document.pages.len(), 1);
    let strokes: Vec<i32> = composed.document.pages[0]
        .tables
        .iter()
        .flat_map(|table| &table.horizontals)
        .map(|stroke| stroke.top_tw.get())
        .collect();
    assert_eq!(strokes.len(), 3, "top, row boundary, bottom");
    assert_eq!(strokes[1] - strokes[0], 284, "law L3: the box is exactly H");
    assert_eq!(
        strokes[2] - strokes[1],
        230,
        "the undeclared row keeps the natural 220 + 10 border geometry"
    );
}

/// The baselines of the page lines, in reading order.
fn baselines(composed: &Composed) -> Vec<i32> {
    let mut out: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .collect();
    out.sort_unstable();
    out
}

/// A nested table of two rows with these `w:trPr` and cell properties.
fn two_rows(height: &str, props: &str) -> String {
    let row = |text| {
        let cell = cell(1500, props, &para(text));
        format!("<w:tr><w:trPr>{height}</w:trPr>{cell}</w:tr>")
    };
    table(&[1500], &(row("one") + &row("two")))
}

#[test]
fn only_the_empty_paragraph_that_closes_the_cell_collapses() {
    // L-NESTTAIL (L4-92, `sonda526.py`).
    let kept = |after: &str| {
        let dir = TempDir::new("nested-tail");
        let nested = table(&[1500], &row(&cell(1500, "", &para("in"))));
        let body = table(&[4000], &row(&cell(4000, "", &(nested + after))));
        the_host_cell(&fixture(&dir, &body)).paragraphs.len()
    };
    assert_eq!(kept(&empty_para()), 0);
    assert_eq!(kept(&(empty_para() + &empty_para())), 2);
    assert_eq!(kept(&(empty_para() + &para("tail"))), 2);
    // A tab or a line break is content.
    assert_eq!(kept("<w:p><w:r><w:tab/></w:r></w:p>"), 1);
    assert_eq!(kept("<w:p><w:r><w:br/></w:r></w:p>"), 1);
}

#[test]
fn the_rows_of_a_nested_table_take_their_declared_height() {
    // L-NESTHEIGHT (L4-92, `sonda526.py`): the steps between the two rows
    // and from the last one to the text after the host.
    let lines = |height: &str, props: &str| {
        let dir = TempDir::new("nested-height");
        let host = cell(4000, "", &(two_rows(height, props) + &empty_para()));
        let body = table(&[4000], &row(&host)) + &para("after");
        baselines(&fixture(&dir, &body))
    };
    let steps = |height: &str, props: &str| {
        let lines = lines(height, props);
        assert_eq!(lines.len(), 4);
        (lines[2] - lines[1], lines[3] - lines[2])
    };
    let (row, exit) = steps("", "");
    assert_eq!(row, 230, "a line and its border");
    // A minimum stands on the border above it; an exact height holds it.
    let least = r#"<w:trHeight w:val="570"/>"#;
    assert_eq!(steps(least, ""), (580, exit + 350));
    let exact = r#"<w:trHeight w:val="570" w:hRule="exact"/>"#;
    assert_eq!(steps(exact, ""), (570, exit + 340));
    // Below the text it changes nothing.
    assert_eq!(steps(r#"<w:trHeight w:val="100"/>"#, ""), (row, exit));
    // The text aligns in the declared box.
    let natural = lines("", "")[1];
    let centered = lines(least, r#"<w:vAlign w:val="center"/>"#);
    assert_eq!(centered[1] - natural, 175);
    let bottom = lines(least, r#"<w:vAlign w:val="bottom"/>"#);
    assert_eq!(bottom[1] - natural, 350);
}

#[test]
fn a_nested_table_above_text_leaves_no_border_below_the_host() {
    // L-NESTEXIT (`sonda526.py`): the border of the nested table adds to the
    // exit of the host only when the table closes the cell.
    let dir = TempDir::new("nested-exit");
    let host = cell(4000, "", &(two_rows("", "") + &para("tail")));
    let body = table(&[4000], &row(&host)) + &para("after");
    let lines = baselines(&fixture(&dir, &body));
    assert_eq!(lines.len(), 5);
    assert_eq!(lines[4] - lines[3], 230);
}

#[test]
fn an_exact_height_grows_by_the_bottom_margin_of_the_cells() {
    // L-EXACTMARGIN (L4-100, `sonda528.py`): the same in the body and in a
    // nested table; the top margin stays inside the height.
    let exact = r#"<w:trHeight w:val="900" w:hRule="exact"/>"#;
    let margins = |top: i32, bottom: i32| {
        format!(
            concat!(
                r#"<w:tcMar><w:top w:w="{}" w:type="dxa"/>"#,
                r#"<w:bottom w:w="{}" w:type="dxa"/></w:tcMar>"#
            ),
            top, bottom
        )
    };
    for nested in [false, true] {
        let step = |props: &str| {
            let dir = TempDir::new("exact-margin");
            let inner = two_rows(exact, props);
            let body = if nested {
                table(&[4000], &row(&cell(4000, "", &(inner + &empty_para()))))
            } else {
                inner
            };
            let lines = baselines(&fixture(&dir, &(body + &para("after"))));
            (lines[2] - lines[1], lines[3] - lines[2])
        };
        let (row, exit) = step("");
        assert_eq!(row, 900, "nested: {nested}");
        assert_eq!(step(&margins(0, 400)), (1300, exit + 400));
        assert_eq!(step(&margins(300, 0)), (900, exit - 300));
    }
}

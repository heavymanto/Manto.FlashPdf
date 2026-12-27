// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-EMPTYCELL-BOX, `TMP\g3\emptycell\verbale-passo0.md`):
//! a cell whose content is ONLY the paragraph mark reads the FULL
//! proportional box - `single(mark) + trunc((N - 240) x S(mark) / 240)`,
//! S being the standard line at the size of the mark, for
//! `line=auto N > 240` - with the exact-box 80/20 split and ZERO
//! rule extra, on EVERY row, the table's LAST included.
//!
//! The measured matrix (LibreOffice headless, the dedicated profile,
//! border-gap channel): a mark-only cell at TNR 12pt (single 276)
//! reads 276/414/552/690/828 at N 240/360/480/600/720 on interior
//! rows AND on the last row (docL: the empty-cell last row keeps
//! the full 552 while a text cell reads single+S = 528 there); the
//! box scales with the MARK's single (24pt mark -> 1104) and is
//! invariant on the document default (docD), the opposite of the
//! exit lead's S. Text lines keep `single + S` - the exitbis law,
//! untouched. The mark-only row at N = 240 degenerates to the
//! single (the existing laws are already right there - the
//! transform never fires).
//!
//! The defect this law closes: our engine read the mark-only cell
//! on the LAST row at `single + exit_lead` (the S formula), short
//! of the full box by `full - S` (the probe: -23 tw at N = 480,
//! -44 at N = 720 with S = 253; docD's doubled default read +460).
//! The interior rows and every multi-paragraph redistribution were
//! already right - the box merely re-distributes the ascent,
//! descent and extra internally (height-neutral, measured docM).
//!
//! Probe face: A = 176 tw, D = 44 tw, single 220 tw; the document
//! default 11 pt gives the exit single S = 253.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
);

/// A mark-only cell paragraph: the pPr carries the spacing and the
/// mark's rPr, no run follows - the L2-047 real shape.
fn mark_para(line: u32) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="auto"/>"#,
            r#"{}"#,
            r#"</w:pPr></w:p>"#,
        ),
        line, RPR,
    )
}

/// A text cell paragraph at the same rule.
fn text_para(line: u32, marker: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr>"#,
            r#"<w:spacing w:before="0" w:after="0" w:line="{}" w:lineRule="auto"/>"#,
            r#"{}"#,
            r#"</w:pPr><w:r>{}"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        line, RPR, RPR, marker,
    )
}

fn borders() -> String {
    concat!(
        r#"<w:tcBorders>"#,
        r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
        r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
        r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
        r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
        r#"</w:tcBorders>"#,
    )
    .to_string()
}

fn row(cells: &[String]) -> String {
    let tcs: String = cells
        .iter()
        .map(|p| {
            format!(
                concat!(
                    r#"<w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/>"#,
                    r#"{}{}</w:tcPr>{}</w:tc>"#,
                ),
                borders(),
                "",
                p
            )
        })
        .collect();
    format!("<w:tr>{}</w:tr>", tcs)
}

fn table(rows: &[Vec<String>]) -> String {
    let cols = rows.first().map(Vec::len).unwrap_or(1);
    let grid: String = (0..cols)
        .map(|_| r#"<w:gridCol w:w="4500"/>"#)
        .collect::<String>();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid>{}</w:tblGrid>"#,
            r#"{}<w:p><w:r><w:t>FINE</w:t></w:r></w:p></w:tbl>"#,
        ),
        grid,
        rows.iter().map(|cells| row(cells)).collect::<String>(),
    )
}

fn compose_body(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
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

/// The sorted, deduplicated horizontal filetto positions of one
/// rendered table (the emptyrow_height channel).
fn grid_ys(table: &pdf_out::RenderTable) -> Vec<i32> {
    let mut ys: Vec<i32> = table
        .horizontals
        .iter()
        .map(|stroke| stroke.top_tw.get())
        .collect();
    ys.sort_unstable();
    ys.dedup();
    ys
}

fn grid_deltas(composed: &engine::Composed, index: usize) -> Vec<i32> {
    let grid = grid_ys(&composed.document.pages[0].tables[index]);
    grid.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn mark_only_rows_read_the_full_proportional_box() {
    // The matrix: mark-only rows at auto N, the LAST row included.
    // The box is the mark's own single, 220, plus the multiple's share
    // of the STANDARD line at the mark's size (`sonda271.py`: Calibri
    // cells grow as Times New Roman ones do): 253 at 11 pt. The founding
    // matrix used Times New Roman alone, where the two are the same.
    let dir = TempDir::new("emptycell-box-matrix");
    let composed = compose_body(
        &dir,
        &table(&[
            vec![mark_para(240)],
            vec![mark_para(480)],
            vec![mark_para(720)],
        ]),
    );
    let deltas = grid_deltas(&composed, 0);
    assert_eq!(
        deltas,
        vec![230, 483, 736],
        "the mark-only rows read the full proportional box on every \
          row, the last included: got {:?}",
        deltas
    );

    // The mixed LAST row: a small text cell (single 220) beside a
    // mark-only cell at N = 480 - the mark cell drives the row at
    // its box, 220 + 253.
    let dir = TempDir::new("emptycell-box-mixed-last");
    let composed = compose_body(&dir, &table(&[vec![text_para(240, "tx"), mark_para(480)]]));
    let deltas = grid_deltas(&composed, 0);
    assert_eq!(
        deltas,
        vec![483],
        "a mark-only cell drives the LAST row at its full box: got {:?}",
        deltas
    );
}

#[test]
fn text_rows_keep_the_exit_lead_and_the_empty_degenerate() {
    // The pin: a TEXT cell keeps the exitbis law - EVERY row at
    // single + S = 220 + 253 = 473 (483 with bt), interior and
    // last alike (G3 L-TBLROW-STACK: the row-height seat joins
    // the exit's S lead; the pre-law interior rows carried the
    // full cell extra, 450). The empty-cell law never touches a
    // text line.
    // REPIN 483 -> 482: the lead was computed, LibreOffice draws 252 of
    // it at 11 pt (L-CELLTAIL, R-02, `sonda409.py`).
    let dir = TempDir::new("emptycell-box-text-pin");
    let composed = compose_body(
        &dir,
        &table(&[
            vec![text_para(480, "uno")],
            vec![text_para(480, "due")],
            vec![text_para(480, "tre")],
        ]),
    );
    let deltas = grid_deltas(&composed, 0);
    assert_eq!(
        deltas,
        vec![482, 482, 482],
        "the text rows keep the exitbis trailing lead: got {:?}",
        deltas
    );

    // The degenerate: a mark-only cell at N = 240 reads the single
    // (220 + bt) - where the existing laws are already right, the
    // transform never fires.
    let dir = TempDir::new("emptycell-box-degenerate");
    let composed = compose_body(&dir, &table(&[vec![mark_para(240)]]));
    let deltas = grid_deltas(&composed, 0);
    assert_eq!(
        deltas,
        vec![230],
        "the mark-only row at N=240 degenerates to the single: got {:?}",
        deltas
    );
}

#[test]
fn only_the_last_empty_paragraph_grows_by_the_standard_line() {
    // `sonda275.py`: the ones above grow by their own line, 440 at
    // N = 480; the last is 220 + 253. The border adds 10.
    let dir = TempDir::new("emptycell-box-stack");
    let marks = mark_para(480).repeat(3);
    let composed = compose_body(&dir, &table(&[vec![marks]]));
    assert_eq!(grid_deltas(&composed, 0), vec![440 + 440 + 473 + 10]);
}

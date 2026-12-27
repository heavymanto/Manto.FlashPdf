// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! LARGE (DOCX-NEW2, law L-SPLIT-THRESHOLD, verbale-large par. 19):
//! the FIT of a table's last row on a page requires the row's
//! bottom PLUS its trailing cell `w:spacing w:after` (the
//! L-TBLEXIT term that lives below the table) to fit within the
//! area bottom - measured on the LO golden with a 20-tw sweep.
//! ERRATA (law L-SPLIT-CONT, verbale-large par. 23): the after
//! gates the SPLIT decision, not the LINE placement - a row whose
//! lines fit while its full box does not SPLITS (the lines stay,
//! the continuation opens the next page as an empty slot), it
//! does not move whole. The old whole-move reading was the
//! full-box threshold mistaken for the line gate.
//!
//! The corpus cells carry `after 0` by style (Grigliatabella) -
//! both readings coincide there, the fix is byte-immune by
//! construction.
//!
//! Probe face: A = 176 tw, D = 44, step = 220, the document-start
//! anchor at 896. A4 area bottom = 15398 tw. 63 filler lines + a
//! 3-row table put row 3's baseline at 15216: bottom 15260 (fits
//! bare... recalibrated: bottom 15260) - the trailing 200-tw
//! after pushes it to 15460 (over). [The exact ladder: baseline_k
//! = 896 + k*220.]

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
            r#"<w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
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

fn fillers(n: usize) -> String {
    (0..n)
        .map(|i| format!("<w:p><w:r><w:t>riga{i}</w:t></w:r></w:p>"))
        .collect()
}

/// A 3-row table whose cells carry the caller's `w:after`; the
/// THIRD row's paragraph carries `w:before3` (the calibration
/// that puts its line inside the window where the line fits but
/// the full box does not). With `bottom_border` the table
/// carries a direct `tblBorders/bottom single sz8` (the 20-tw
/// band).
fn table(after: i32, before3: i32, bottom_border: bool) -> String {
    let ppr = format!(r#"<w:pPr><w:spacing w:after="{after}"/></w:pPr>"#);
    let ppr3 = format!(r#"<w:pPr><w:spacing w:before="{before3}" w:after="{after}"/></w:pPr>"#);
    let borders = if bottom_border {
        r#"<w:tblBorders><w:bottom w:val="single" w:sz="8" w:space="0" w:color="000000"/></w:tblBorders>"#
    } else {
        ""
    };
    let row = |txt: &str, p: &str| {
        format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/>"#,
                r#"<w:shd w:val="clear" w:color="auto" w:fill="FFF000"/></w:tcPr>"#,
                r#"<w:p>{}<w:r><w:t>{}</w:t></w:r></w:p></w:tc></w:tr>"#,
            ),
            p, txt
        )
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/>{}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>"#,
            r#"{}{}{}"#,
            r#"</w:tbl><w:p><w:r><w:t>FINE</w:t></w:r></w:p>"#,
        ),
        borders,
        row("uno", &ppr),
        row("due", &ppr),
        row("tre", &ppr3)
    )
}

/// A 4-row table (the split row is a MIDDLE row - the real 4.5
/// shape): every cell paragraph carries the caller's `w:after`
/// and NO before (the slot re-anchors bare, L-BEFORE 5 - the
/// before-in-slot case is unmeasured, declared lacuna). The cells
/// carry a direct `w:shd` so the EMPTY continuation slot's band is
/// observable in the page fills.
fn table4(after: i32) -> String {
    let ppr = format!(r#"<w:pPr><w:spacing w:after="{after}"/></w:pPr>"#);
    let row = |txt: &str| {
        format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/>"#,
                r#"<w:shd w:val="clear" w:color="auto" w:fill="FFF000"/></w:tcPr>"#,
                r#"<w:p>{}<w:r><w:t>{}</w:t></w:r></w:p></w:tc></w:tr>"#,
            ),
            ppr, txt
        )
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>"#,
            r#"{}{}{}{}"#,
            r#"</w:tbl><w:p><w:r><w:t>FINE</w:t></w:r></w:p>"#,
        ),
        row("uno"),
        row("due"),
        row("tre"),
        row("quattro")
    )
}

fn compose_table(dir: &TempDir, body: &str) -> engine::Composed {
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

/// Whether the THIRD row's line is on page 0 (the window above
/// 15800 isolates it at `before 870`: row 3's baseline is 16066,
/// row 2's is 14976).
fn row3_on_page0(dir: &TempDir, after: i32, before3: i32, bottom_border: bool) -> bool {
    compose_table(dir, &(fillers(63) + &table(after, before3, bottom_border)))
        .document
        .pages[0]
        .lines
        .iter()
        .any(|l| l.baseline_tw.get() > 15800)
}

#[test]
fn the_last_row_trailing_after_splits_with_an_empty_slot() {
    // LARGE (law L-SPLIT-CONT, verbale-large par. 23; the errata of
    // L-SPLIT-THRESHOLD): the trailing `w:after` does NOT gate the
    // row's LINE placement - it gates the SPLIT decision. Row 3's
    // line bottom (16020) fits the bare area (16118) but its full
    // box (16220) does not: with `after 200` the LINE
    // STAYS on page 0 as a split fragment, the row's continuation
    // opens page 1 as an EMPTY slot (one full row height, the
    // shaded band) and FINE anchors below it - measured on the LO
    // golden (the truncated-4.5 sweep: the engines' full-box
    // thresholds coincide, LO's line threshold sits exactly one
    // after above).
    //
    // The after-0 control: the row fits fully (baseline 15576,
    // bottom 15620) and FINE follows on the same page - ONE page.
    let plain = compose_table(
        &TempDir::new("cont-last-after0"),
        &(fillers(63) + &table(0, 380, false)),
    );
    assert_eq!(
        plain.document.pages.len(),
        1,
        "with after 0 the table and FINE fit one page"
    );
    assert!(
        plain.document.pages[0]
            .lines
            .iter()
            .any(|l| l.baseline_tw.get() == 15576),
        "with after 0 the row fits the bare bottom"
    );

    let split = compose_table(
        &TempDir::new("cont-last-after200"),
        &(fillers(63) + &table(200, 380, false)),
    );
    assert_eq!(
        split.document.pages.len(),
        2,
        "with after 200 the table splits: the slot and FINE open page 1"
    );
    assert!(
        split.document.pages[0]
            .lines
            .iter()
            .any(|l| l.baseline_tw.get() == 15976),
        "with after 200 the row's LINE stays on page 0 (the split)"
    );
    // The slot: page 1 opens with the EMPTY continuation band -
    // the shaded fill from the row's own cells, no lines inside
    // it - and FINE anchors BELOW the slot (the slot's stack of
    // line 220 + after 200 below the page-top anchor 720, then
    // the exit rhythm 220 + the after reserved below the table).
    let page1 = &split.document.pages[1];
    let fine = page1
        .lines
        .iter()
        .map(|l| l.baseline_tw.get())
        .max()
        .expect("FINE lands on page 1");
    assert_eq!(
        fine,
        720 + 176 + 220 + 200,
        "FINE anchors below the empty slot (the page-top line + the exit rhythm + the after)"
    );
    let slot_fill = page1
        .tables
        .iter()
        .flat_map(|t| t.fills.iter())
        .find(|f| f.color.g > 0.9)
        .expect("the empty slot renders its shaded band");
    assert_eq!(slot_fill.y0_tw.get(), 720, "the slot opens at the page top");
    assert_eq!(
        slot_fill.y1_tw.get(),
        1140,
        "the slot is one full row height"
    );
}

/// A 4-row TWO-COLUMN table (the empty-cell law probe): row 3's
/// SECOND cell is empty when `empty` (a mark with the same spacing), or
/// filled with text otherwise. Everything else matches `table4`.
fn table4e(after: i32, empty: bool) -> String {
    let ppr = format!(r#"<w:pPr><w:spacing w:after="{after}"/></w:pPr>"#);
    let p_empty = format!("<w:p>{ppr}</w:p>");
    let row = |c2: &str| {
        format!(
            concat!(
                r#"<w:tr>"#,
                r#"<w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/></w:tcPr>"#,
                r#"<w:p>{}<w:r><w:t>uno</w:t></w:r></w:p></w:tc>"#,
                r#"<w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/></w:tcPr>"#,
                r#"<w:p>{}<w:r><w:t>{}</w:t></w:r></w:p></w:tc>"#,
                r#"</w:tr>"#,
            ),
            ppr, ppr, c2
        )
    };
    let row3 = if empty {
        format!(
            concat!(
                r#"<w:tr>"#,
                r#"<w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/></w:tcPr>"#,
                r#"<w:p>{}<w:r><w:t>tre</w:t></w:r></w:p></w:tc>"#,
                r#"<w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/></w:tcPr>"#,
                r#"{}</w:tc>"#,
                r#"</w:tr>"#,
            ),
            ppr, p_empty
        )
    } else {
        row("treb")
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4500"/><w:gridCol w:w="4500"/></w:tblGrid>"#,
            r#"{}{}{}{}"#,
            r#"</w:tbl><w:p><w:r><w:t>FINE</w:t></w:r></w:p>"#,
        ),
        row("unob"),
        row("dueb"),
        row3,
        row("quattrob")
    )
}

#[test]
fn an_empty_cell_blocks_the_split_the_row_moves_whole() {
    // LARGE (law L-SPLIT-CONT, the empty-cell exception - measured
    // with the A/B bisect on the LO golden: filling the 4.3's empty
    // cell makes LibreOffice split the row, emptying one of the
    // 4.5's cells makes it move whole; an empty cell in ANY column
    // blocks, a text paragraph followed by an empty one does not):
    // a row containing a cell with no text does NOT split - it
    // moves whole to the next page. The 4.3's DDR5 row (empty
    // fourth cell) is the real instance.
    //
    // The control (the cell filled): the row splits as usual -
    // row 3's line stays on page 0.
    let split = compose_table(
        &TempDir::new("cont-empty-filled"),
        &(fillers(65) + &table4e(200, false)),
    );
    assert!(
        split.document.pages[0]
            .lines
            .iter()
            .any(|l| l.baseline_tw.get() == 16036),
        "with the cell filled the row splits (the line stays on page 0)"
    );

    let whole = compose_table(
        &TempDir::new("cont-empty-empty"),
        &(fillers(65) + &table4e(200, true)),
    );
    let pages = &whole.document.pages;
    assert_eq!(
        pages.len(),
        2,
        "the row moves: the table continues on page 1"
    );
    assert!(
        !pages[0].lines.iter().any(|l| l.baseline_tw.get() == 16036),
        "with an empty cell the row does NOT split - the line moves"
    );
    assert!(
        pages[1].lines.iter().any(|l| l.baseline_tw.get() == 896),
        "row 3's line lands whole at the page-1 top anchor"
    );
    let row4 = pages[1]
        .lines
        .iter()
        .map(|l| l.baseline_tw.get())
        .filter(|b| *b > 900)
        .min()
        .expect("row 4 follows on page 1");
    assert_eq!(
        row4,
        896 + 44 + 200 + 176,
        "row 4 anchors below the moved row (its baseline + descent + after)"
    );
}

#[test]
fn the_trailing_after_splits_a_middle_row_with_an_empty_slot() {
    // The real 4.5 shape (the split row is a MIDDLE row, rows
    // follow it on the continuation page). With `after 200` row
    // 3's line (baseline 16036, bottom 16080) fits the bare area
    // (16118) while its full box (16280) does not: the line stays
    // on page 0, page 1 opens with the EMPTY slot and row 4
    // anchors BELOW the slot (the page-top anchor 720 plus the
    // slot's 220 + 200 stack, then row 4's own 176 ascent). With
    // `after 0` every row and FINE fit on one page.
    // The after-0 control: every ROW fits (rows 3 and 4 both on
    // page 0) - only FINE's own line (bottom 16120) exceeds the
    // area, so FINE alone moves, at the bare page top, no slot.
    let plain = compose_table(
        &TempDir::new("cont-mid-after0"),
        &(fillers(65) + &table4(0)),
    );
    assert_eq!(
        plain.document.pages.len(),
        2,
        "with after 0 only FINE moves (its own line, not a split)"
    );
    let p0 = &plain.document.pages[0];
    assert!(
        p0.lines.iter().any(|l| l.baseline_tw.get() == 15636),
        "with after 0 row 3 fits the page"
    );
    assert!(
        p0.lines.iter().any(|l| l.baseline_tw.get() == 15856),
        "with after 0 row 4 fits the page too (no split)"
    );
    let fine_plain = plain.document.pages[1]
        .lines
        .iter()
        .map(|l| l.baseline_tw.get())
        .max()
        .expect("FINE lands on page 1");
    assert_eq!(fine_plain, 896, "FINE anchors at the bare page top");
    assert!(
        plain.document.pages[1]
            .tables
            .iter()
            .all(|t| t.fills.is_empty()),
        "no slot: the table carries nothing to page 1"
    );

    let split = compose_table(
        &TempDir::new("cont-mid-after200"),
        &(fillers(65) + &table4(200)),
    );
    let pages = &split.document.pages;
    assert_eq!(
        pages.len(),
        2,
        "with after 200 the row splits and the table continues on page 1"
    );
    assert!(
        pages[0].lines.iter().any(|l| l.baseline_tw.get() == 16036),
        "row 3's LINE stays on page 0 (the split keeps the fitting lines)"
    );
    // Row 4 anchors below the slot: the slot reserves the row's
    // line advance plus the trailing after (220 + 200) below the
    // page-top anchor, so row 4's baseline is 720 + 420 + 176.
    let row4 = pages[1]
        .lines
        .iter()
        .map(|l| l.baseline_tw.get())
        .min()
        .expect("row 4 lands on page 1");
    assert_eq!(
        row4,
        720 + 220 + 200 + 176,
        "row 4 anchors below the empty slot (the page-top anchor plus the slot's stack)"
    );
    // The slot's shaded band opens the page - no lines inside it.
    let slot_fill = pages[1]
        .tables
        .iter()
        .flat_map(|t| t.fills.iter())
        .find(|f| f.color.g > 0.9)
        .expect("the empty slot renders its shaded band");
    assert_eq!(slot_fill.y0_tw.get(), 720, "the slot opens at the page top");
    assert_eq!(
        slot_fill.y1_tw.get(),
        720 + 220 + 200,
        "the slot is one full row height (the line advance plus the after)"
    );
}

#[test]
fn the_last_row_fit_counts_the_table_bottom_band() {
    // L-SPLIT-BAND (the final term, measured with a 2-tw sweep on
    // the LO golden: the engines' flips sit exactly 20 tw apart -
    // the `bottom single sz8` band of the real table): the last
    // row's fit includes the table's BOTTOM BORDER band - the
    // filetto the exit draws below the table. With before 870 row
    // 3's bottom lands at 16110: it fits the bare area (16118)
    // but not with the 20-tw band (the fit bottom 16098) - the
    // row moves.
    assert!(
        row3_on_page0(&TempDir::new("fit-band-plain"), 0, 870, false),
        "without the border the row (bottom 15960) fits"
    );
    assert!(
        !row3_on_page0(&TempDir::new("fit-band-sz8"), 0, 870, true),
        "with the sz8 bottom band the row's bottom + 20 tw exceeds the area - the row moves"
    );
}

/// One row at the page bottom: a two-line cell next to a one-line
/// cell, both with `after 200`. The two lines end at 16020, inside
/// the area (16118); the after does not fit.
fn two_line_row(min_height: i32) -> String {
    let cell = |text: &str| {
        format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="4500" w:type="dxa"/></w:tcPr>"#,
                r#"<w:p><w:pPr><w:spacing w:after="200"/></w:pPr>"#,
                r#"<w:r>{}</w:r></w:p></w:tc>"#,
            ),
            text
        )
    };
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:line="1000" w:lineRule="exact"/></w:pPr></w:p>"#,
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="9000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4500"/><w:gridCol w:w="4500"/></w:tblGrid>"#,
            r#"<w:tr><w:trPr><w:trHeight w:val="{}"/></w:trPr>{}{}</w:tr></w:tbl>"#,
            r#"<w:p><w:r><w:t>FINE</w:t></w:r></w:p>"#,
        ),
        min_height,
        cell("<w:t>uno</w:t><w:br/><w:t>due</w:t>"),
        cell("<w:t>solo</w:t>")
    )
}

fn baselines(composed: &engine::Composed, page: usize) -> Vec<i32> {
    composed.document.pages[page]
        .lines
        .iter()
        .map(|l| l.baseline_tw.get())
        .collect()
}

#[test]
fn the_last_line_of_a_taller_cell_moves_with_its_after() {
    // L-SPLITLAST (R-32, `sonda173.py`): the after that does not fit
    // takes the last line of its cell along when another line stays.
    let composed = compose_table(
        &TempDir::new("split-last-line"),
        &(fillers(63) + &two_line_row(300)),
    );
    assert_eq!(composed.document.pages.len(), 2);
    let first = baselines(&composed, 0);
    assert!(first.contains(&15756), "the first line stays: {first:?}");
    assert!(!first.contains(&15976), "the last line moves: {first:?}");
    // The moved line opens the next page; its after follows.
    assert_eq!(baselines(&composed, 1), [896, 720 + 220 + 200 + 176]);
}

#[test]
fn a_row_of_a_single_cell_keeps_its_last_line() {
    // The reference of L4-163, page 1.
    let body = two_line_row(300);
    let second = body.rfind("<w:tc>").expect("the second cell");
    let end = body.rfind("</w:tc>").expect("its end") + "</w:tc>".len();
    let body = format!("{}{}", &body[..second], &body[end..]);
    let composed = compose_table(&TempDir::new("split-one-cell"), &(fillers(63) + &body));
    assert!(baselines(&composed, 0).contains(&15976));
}

/// `two_line_row` with a second cell of the caller's.
fn beside(second: &str) -> String {
    let body = two_line_row(0);
    let from = body
        .rfind("<w:p><w:pPr><w:spacing w:after=\"200\"/>")
        .expect("the second cell");
    let to = body.rfind("</w:tc>").expect("its end");
    format!("{}{}{}", &body[..from], second, &body[to..])
}

#[test]
fn an_empty_cell_holds_the_row_only_with_its_own_spacing() {
    // L-EMPTYSPLIT (R-32, `sonda298.py`): the row moves whole while the
    // mark of the empty cell and its own after do not fit; otherwise it
    // splits like any row. The page has 538 twips left for the row.
    let first = |tag: &str, after: i32| {
        let mark = format!(r#"<w:p><w:pPr><w:spacing w:after="{after}"/></w:pPr></w:p>"#);
        let composed = compose_table(&TempDir::new(tag), &(fillers(63) + &beside(&mark)));
        let lines = baselines(&composed, 0);
        (lines.contains(&15756), lines.contains(&15976))
    };
    assert_eq!(first("empty-own-0", 0), (true, false));
    assert_eq!(first("empty-own-200", 200), (true, false));
    assert_eq!(first("empty-own-400", 400), (false, false));
}

#[test]
fn a_covered_cell_is_not_an_empty_one() {
    // L-EMPTYSPLIT (`sonda296.py`): the cell a vertical merge covers
    // holds nothing back; a row of single lines splits beside it.
    let body = beside(r#"<w:p/>"#).replace("<w:t>uno</w:t><w:br/><w:t>due</w:t>", "<w:t>uno</w:t>");
    let cells = body.rfind("<w:tcPr>").expect("the second cell") + "<w:tcPr>".len();
    let width = r#"<w:tcW w:w="4500" w:type="dxa"/>"#;
    let row = |merge: &str| {
        let start = body.find("<w:tr>").expect("the row");
        let end = body.find("</w:tr>").expect("its end") + "</w:tr>".len();
        let at = cells - start + width.len();
        let row = &body[start..end];
        format!("{}{}{}", &row[..at], merge, &row[at..])
    };
    let start = body.find("<w:tr>").expect("the row");
    let end = body.find("</w:tr>").expect("its end") + "</w:tr>".len();
    let body = format!(
        "{}{}{}{}",
        &body[..start],
        row(r#"<w:vMerge w:val="restart"/>"#),
        row("<w:vMerge/>"),
        &body[end..]
    );
    // Rows of 420 twips: the line of the second one ends on the page,
    // its after does not.
    let composed = compose_table(&TempDir::new("covered-cell"), &(fillers(62) + &body));
    let lines = baselines(&composed, 0);
    assert!(lines.contains(&15956), "the covered row stays: {lines:?}");
}

#[test]
fn an_empty_paragraph_does_not_stay_alone_at_the_top_of_a_cell() {
    // L-EMPTYHEAD (R-32, `sonda337.py`): the row moves whole while the
    // mark that opens a cell, with its after, does not fit; a minimum
    // height over the page bottom splits it anyway.
    let first = |tag: &str, after: i32, min_height: i32| {
        let cell = format!(
            r#"<w:p><w:pPr><w:spacing w:after="{after}"/></w:pPr></w:p><w:p><w:r><w:t>solo</w:t></w:r></w:p>"#
        );
        let row = beside(&cell).replace(
            r#"<w:trHeight w:val="0"/>"#,
            &format!(r#"<w:trHeight w:val="{min_height}"/>"#),
        );
        let composed = compose_table(&TempDir::new(tag), &(fillers(63) + &row));
        baselines(&composed, 0).contains(&15756)
    };
    assert!(first("empty-head-fits", 200, 0));
    assert!(!first("empty-head-moves", 400, 0));
    assert!(!first("empty-head-low", 400, 330));
    assert!(first("empty-head-tall", 400, 600));
}

#[test]
fn a_merged_text_goes_on_beside_the_after_left_behind() {
    // L-MERGEDSLOT (R-32, `sonda333.py`): the after that does not fit
    // opens the next page even when a merged cell goes on beside it, and
    // the merged text resumes there, not one row below.
    let row = |left: &str, right: &str| {
        let width = r#"<w:tcW w:w="4500" w:type="dxa"/>"#;
        format!(
            r#"<w:tr><w:tc><w:tcPr>{width}</w:tcPr>{left}</w:tc><w:tc><w:tcPr>{width}{right}</w:tc></w:tr>"#
        )
    };
    let text = |after: i32, text: &str| {
        format!(
            r#"<w:p><w:pPr><w:spacing w:after="{after}"/></w:pPr><w:r><w:t>{text}</w:t></w:r></w:p>"#
        )
    };
    let merged = "<w:p><w:r><w:t>uno</w:t><w:br/><w:t>due</w:t><w:br/><w:t>tre</w:t></w:r></w:p>";
    let model = two_line_row(0);
    let start = model.find("<w:tr>").expect("the row");
    let end = model.find("</w:tr>").expect("its end") + "</w:tr>".len();
    let body = [
        fillers(63),
        model[..start].to_string(),
        row(
            &text(400, "solo"),
            &format!(r#"<w:vMerge w:val="restart"/></w:tcPr>{merged}"#),
        ),
        row(&text(0, "sotto"), "<w:vMerge/></w:tcPr><w:p/>"),
        model[end..].to_string(),
    ]
    .concat();
    // 538 twips are left: the piece ends with the line of the row's own
    // text, and the merged text is cut there (`sonda339.py`).
    let composed = compose_table(&TempDir::new("merged-slot"), &body);
    let first = baselines(&composed, 0);
    assert!(
        first.contains(&15756) && !first.contains(&15976),
        "{first:?}"
    );
    let next = baselines(&composed, 1);
    assert_eq!(next[..3], [896, 1116, 720 + 220 + 400 + 176]);
}

#[test]
fn a_paragraph_takes_its_room_again_when_its_after_does_not_fit() {
    // L-AFTERROOM (R-32, `sonda337.py`): the line stays on the page, and
    // the next one shows its room, empty, above the rest of the cell. A
    // minimum height that fits drops it.
    let next = |tag: &str, min_height: &str| {
        let cell = concat!(
            r#"<w:p><w:pPr><w:spacing w:after="400"/></w:pPr><w:r><w:t>solo</w:t></w:r></w:p>"#,
            r#"<w:p><w:r><w:t>sotto</w:t></w:r></w:p>"#
        );
        let row = beside(cell)
            .replace("<w:t>uno</w:t><w:br/><w:t>due</w:t>", "<w:t>uno</w:t>")
            .replace(r#"<w:trPr><w:trHeight w:val="0"/></w:trPr>"#, min_height);
        let composed = compose_table(&TempDir::new(tag), &(fillers(63) + &row));
        assert!(baselines(&composed, 0).contains(&15756));
        baselines(&composed, 1)[0]
    };
    assert_eq!(next("after-room", ""), 720 + 220 + 400 + 176);
    let low = r#"<w:trPr><w:trHeight w:val="330"/></w:trPr>"#;
    assert_eq!(next("after-room-low", low), 896);
}

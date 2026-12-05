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
//! area bottom - measured on the LO golden with a 20-tw sweep:
//! with cells at `after 200` LibreOffice accepts the row while
//! its bottom sits at 710.2 pt and refuses it at 711.2 (the area
//! bottom 720 minus the 10-pt after); the real p9 flip is exactly
//! there (GB 674.4 accepted, 675.4 refused; the document's row at
//! 676.0). With `after 0` the same row fits to the bare bottom.
//! Our fit stops at the line bottom today - one row too many.
//!
//! The corpus cells carry `after 0` by style (Grigliatabella) -
//! the fix is byte-immune by construction.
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
/// THIRD row's paragraph carries `w:before 700` (the calibration
/// that puts its bottom inside the 200-tw window below the bare
/// fit). With `bottom_border` the table carries a direct
/// `tblBorders/bottom single sz8` (the 20-tw band) and the third
/// row's before grows to 850 (the bottom lands inside the 20-tw
/// window instead).
fn table(after: i32, bottom_border: bool) -> String {
    let ppr = format!(r#"<w:pPr><w:spacing w:after="{after}"/></w:pPr>"#);
    let before3 = if bottom_border { 870 } else { 700 };
    let ppr3 = format!(r#"<w:pPr><w:spacing w:before="{before3}" w:after="{after}"/></w:pPr>"#);
    let borders = if bottom_border {
        r#"<w:tblBorders><w:bottom w:val="single" w:sz="8" w:space="0" w:color="000000"/></w:tblBorders>"#
    } else {
        ""
    };
    let row = |txt: &str, p: &str| {
        format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/></w:tcPr>"#,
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

/// Whether the THIRD row's line is on page 0 (the window above
/// 15800 isolates it: row 3's baseline is 15916 with before 700,
/// 16066 with before 850; row 2's is 14996).
fn row3_on_page0(dir: &TempDir, after: i32, bottom_border: bool) -> bool {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&(fillers(63) + &table(after, bottom_border)))
                .with_styles(&styles()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.document.pages[0]
        .lines
        .iter()
        .any(|l| l.baseline_tw.get() > 15800)
}

#[test]
fn the_last_row_fit_counts_its_trailing_after() {
    // L-SPLIT-THRESHOLD: row 3's bottom (15960) fits the bare
    // area (16118) but not with its trailing 200-tw after
    // (16160) - the after the exit reserves below the table. The
    // row moves to page 2 with `after 200`, stays with `after 0`.
    assert!(
        row3_on_page0(&TempDir::new("fit-after0"), 0, false),
        "with after 0 the row fits the bare bottom"
    );
    assert!(
        !row3_on_page0(&TempDir::new("fit-after200"), 200, false),
        "with after 200 the row's bottom + after exceeds the area - the row moves"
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
        row3_on_page0(&TempDir::new("fit-band-plain"), 0, false),
        "without the border the row (bottom 15960) fits"
    );
    assert!(
        !row3_on_page0(&TempDir::new("fit-band-sz8"), 0, true),
        "with the sz8 bottom band the row's bottom + 20 tw exceeds the area - the row moves"
    );
}

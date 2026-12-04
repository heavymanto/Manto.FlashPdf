// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C5a (DOCX-NEW2 causa C5, laws L-BAND1..3/5 of
//! `TMP\docx-new2\verbale-c5.md`): the table-style CONDITIONAL
//! formats - `w:tblStylePr` blocks selected by `w:tblLook` - fill
//! the cell backgrounds LibreOffice draws and we dropped (the
//! p1 ink loss of table-document, tile-SSIM 0.12-0.6 over the
//! table area with aligned text).
//!
//! Laws measured on the golden (`c5_banding_law.py`,
//! `c5_banding_variants.py`):
//! - L-BAND1: with `firstRow=1 noHBand=0`, row 0 takes the
//!   firstRow conditions (its `w:shd`, when the style declares
//!   one), rows 1+ alternate band1Horz/band2Horz starting from
//!   band1 at row 1.
//! - L-BAND2: without firstRow the band count starts at row 0
//!   (row 0 = band1).
//! - L-BAND3: `noHBand=1` disables the bands (firstRow stays).
//! - L-BAND4: LibreOffice ignores `w:tblStyleRowBandSize` - the
//!   band is always one row (v4 measured).
//! - L-BAND5: vMerge continuation rows count in the band index.
//! - The direct `w:shd` of the cell wins over the conditional.
//!
//! RED stage: runtime - `w:tblLook` sits in the benign allowlist
//! and `w:tblStylePr` is skipped by the style parser, so every
//! conditional fill is absent today.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const HEADER_FILL: docx_model::Color = docx_model::Color {
    r: 0x4F,
    g: 0x81,
    b: 0xBD,
};
const BAND_FILL: docx_model::Color = docx_model::Color {
    r: 0xD3,
    g: 0xDF,
    b: 0xEE,
};
const DIRECT_FILL: docx_model::Color = docx_model::Color {
    r: 0xFF,
    g: 0x00,
    b: 0x00,
};

/// The corpus styles of table_composition.rs plus a banded table
/// style: firstRow carries the dark header fill, band1Horz the
/// light band fill, band2Horz nothing (L-BAND1).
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
            r#"<w:style w:type="table" w:styleId="Bande">"#,
            r#"<w:name w:val="Bande"/><w:basedOn w:val="Tabellanormale"/>"#,
            r#"<w:tblPr><w:tblStyleRowBandSize w:val="1"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr>"#,
            r#"<w:tblStylePr w:type="firstRow"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="4F81BD"/>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band1Horz"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="D3DFEE"/>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band2Horz"><w:tcPr>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"</w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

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

fn cell(text: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p>{}</w:p></w:tc>"#,
        ),
        run(text)
    )
}

/// A cell with a DIRECT shading (the precedence probe).
fn cell_direct_shd(text: &str, fill: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="{}"/>"#,
            r#"</w:tcPr><w:p>{}</w:p></w:tc>"#,
        ),
        fill,
        run(text)
    )
}

/// The table with a caller-chosen `w:tblLook` (the conditional
/// selection flags).
fn table(rows: &[&str], look: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Bande"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/>{}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid>{}</w:tbl>"#,
        ),
        look,
        rows.iter()
            .map(|r| format!("<w:tr>{}</w:tr>", r))
            .collect::<String>()
    )
}

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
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

/// The look of the real table-document tables (firstRow on,
/// firstColumn on, banding on, vertical banding off).
const LOOK_ON: &str = concat!(
    r#"<w:tblLook w:firstColumn="1" w:firstRow="1" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="0" w:noVBand="1" w:val="04A0"/>"#,
);

const LOOK_NO_FIRST: &str = concat!(
    r#"<w:tblLook w:firstColumn="0" w:firstRow="0" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="0" w:noVBand="1" w:val="0420"/>"#,
);

const LOOK_NO_BAND: &str = concat!(
    r#"<w:tblLook w:firstColumn="0" w:firstRow="1" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="1" w:noVBand="1" w:val="06A0"/>"#,
);

#[test]
fn first_row_and_bands_fill_the_cells() {
    // L-BAND1: row 0 = the firstRow fill, rows 1+ alternate
    // band1/band2 starting from band1 at row 1 (measured on the
    // golden: 4F81BD / D3DFEE / white / D3DFEE).
    let dir = TempDir::new("band-on");
    let rows = vec![cell("head"), cell("r1"), cell("r2"), cell("r3")];
    let refs: Vec<&str> = rows.iter().map(|s| s.as_str()).collect();
    let composed = compose(&dir, &table(&refs, LOOK_ON));
    assert_eq!(composed.tables.len(), 1);
    let cells: Vec<_> = composed.tables[0]
        .rows
        .iter()
        .map(|r| r.cells[0].shd)
        .collect();
    assert_eq!(
        cells,
        vec![
            Some(HEADER_FILL),
            Some(BAND_FILL),
            None,
            Some(BAND_FILL),
        ],
        "row 0 = firstRow fill, then band1/none/band1 (L-BAND1)"
    );
}

#[test]
fn without_first_row_the_bands_start_at_row_zero() {
    // L-BAND2: with firstRow=0 the band count starts at row 0
    // (row 0 = band1 fill, row 1 = none, row 2 = band1).
    let dir = TempDir::new("band-nofirst");
    let rows = vec![cell("r0"), cell("r1"), cell("r2")];
    let refs: Vec<&str> = rows.iter().map(|s| s.as_str()).collect();
    let composed = compose(&dir, &table(&refs, LOOK_NO_FIRST));
    let cells: Vec<_> = composed.tables[0]
        .rows
        .iter()
        .map(|r| r.cells[0].shd)
        .collect();
    assert_eq!(
        cells,
        vec![Some(BAND_FILL), None, Some(BAND_FILL)],
        "no firstRow: row 0 = band1 (L-BAND2)"
    );
}

#[test]
fn no_h_band_disables_the_bands() {
    // L-BAND3: noHBand=1 keeps the firstRow fill and drops every
    // band.
    let dir = TempDir::new("band-off");
    let rows = vec![cell("head"), cell("r1"), cell("r2")];
    let refs: Vec<&str> = rows.iter().map(|s| s.as_str()).collect();
    let composed = compose(&dir, &table(&refs, LOOK_NO_BAND));
    let cells: Vec<_> = composed.tables[0]
        .rows
        .iter()
        .map(|r| r.cells[0].shd)
        .collect();
    assert_eq!(
        cells,
        vec![Some(HEADER_FILL), None, None],
        "noHBand keeps firstRow, drops the bands (L-BAND3)"
    );
}

#[test]
fn direct_cell_shd_wins_over_the_band() {
    // The precedence: the cell's own `w:shd` (law L6) survives the
    // conditional fills (row 2 = band2 = none, but the direct
    // fill renders; row 1 = band1 but the direct fill wins).
    let dir = TempDir::new("band-direct");
    let rows = vec![
        cell_direct_shd("head", "FF0000"),
        cell_direct_shd("r1", "FF0000"),
        cell("r2"),
    ];
    let refs: Vec<&str> = rows.iter().map(|s| s.as_str()).collect();
    let composed = compose(&dir, &table(&refs, LOOK_ON));
    let cells: Vec<_> = composed.tables[0]
        .rows
        .iter()
        .map(|r| r.cells[0].shd)
        .collect();
    assert_eq!(
        cells,
        vec![Some(DIRECT_FILL), Some(DIRECT_FILL), None],
        "the direct shd wins on rows 0 and 1"
    );
}

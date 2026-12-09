// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-SHD-SET, `TMP\g3\shdset\verbale-passo0.md`): the
//! criterion that lights a cell-shading rect - the 20-variant
//! tblLook x shd matrix measured on the LO golden headless
//! (`matrix\matrix-summary5.txt`). Four divergences of the current
//! engine, each pinned here:
//!
//! - **The vertical phase** (T2/T6/T10/T13/T17/T20): with the
//!   v-band enabled (`w:noVBand="0"`) LO paints the VERTICAL bands
//!   only - the horz bands never render - with the vert index
//!   counting the columns no declared column condition owns
//!   (band1Vert on the first such column).
//! - **The column conditions** (T13/T14/T16/T17): the firstCol and
//!   lastCol conditional FILLS own their column in EVERY phase (bands
//!   on or off), in place of the band; the row conditions
//!   (firstRow/lastRow) keep owning their rows above them.
//! - **The explicit auto shd** (T18, the L7-244 carrier): a cell
//!   carrying an explicit `w:shd` - even `clear`/`fill="auto"` -
//!   declares its own background and suppresses EVERY conditional
//!   fill, firstRow included; the direct fill itself still wins
//!   (law L6, re-pinned below).
//! - (The fourth divergence - the missing-`w:tblLook` default - is
//!   pinned in `docx-model`.)
//!
//! Parity confirmations the matrix also pins indirectly: LO paints
//! every fill twice (an emission artifact, ink-idempotent) and the
//! `w:themeFill` next to a `w:fill` in a `w:tblStylePr` changes
//! nothing (T19) - neither is a defect.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const FIRST_ROW_FILL: docx_model::Color = docx_model::Color {
    r: 0x4F,
    g: 0x81,
    b: 0xBD,
};
const BAND_H_FILL: docx_model::Color = docx_model::Color {
    r: 0xD3,
    g: 0xDF,
    b: 0xEE,
};
const BAND_V_FILL: docx_model::Color = docx_model::Color {
    r: 0xE4,
    g: 0xE0,
    b: 0xC0,
};
const FIRST_COL_FILL: docx_model::Color = docx_model::Color {
    r: 0xAA,
    g: 0xAA,
    b: 0xFF,
};
const LAST_COL_FILL: docx_model::Color = docx_model::Color {
    r: 0xFF,
    g: 0xAA,
    b: 0xFF,
};
const LAST_ROW_FILL: docx_model::Color = docx_model::Color {
    r: 0xAA,
    g: 0xFF,
    b: 0xAA,
};
const DIRECT_FILL: docx_model::Color = docx_model::Color {
    r: 0xBF,
    g: 0xBF,
    b: 0xBF,
};

/// The banded style with BOTH band families plus the row and column
/// conditions (the matrix Bands2 shape).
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
            r#"<w:tblStylePr w:type="firstRow"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="4F81BD"/>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastRow"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="AAFFAA"/>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="firstCol"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="AAAAFF"/>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="lastCol"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="FFAAFF"/>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band1Horz"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="D3DFEE"/>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band2Horz"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="D3DFEE"/>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band1Vert"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="E4E0C0"/>"#,
            r#"</w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band2Vert"><w:tcPr>"#,
            r#"<w:shd w:val="clear" w:color="auto" w:fill="C8C090"/>"#,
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

/// One cell: `shd = None` (no shd element), `Some("#hex")` (a direct
/// fill) or `Some("auto")` (an explicit clear/auto declaration - the
/// T18 form).
fn cell(text: &str, shd: Option<&str>) -> String {
    let shd_xml = match shd {
        Some(fill) => format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#),
        None => String::new(),
    };
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/>{}</w:tcPr>"#,
            r#"<w:p>{}</w:p></w:tc>"#,
        ),
        shd_xml,
        run(text)
    )
}

/// The table with a caller-chosen `w:tblLook`, three columns.
fn table(rows: &[Vec<String>], look: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Bande"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/>{}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/>"#,
            r#"<w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>{}</w:tbl>"#,
        ),
        look,
        rows.iter()
            .map(|r| format!("<w:tr>{}</w:tr>", r.join("")))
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

fn grid(rows: usize, shd: Option<&str>) -> Vec<Vec<String>> {
    (0..rows)
        .map(|r| (0..3).map(|c| cell(&format!("r{r}c{c}"), shd)).collect())
        .collect()
}

fn shd_grid(composed: &engine::Composed) -> Vec<Vec<Option<docx_model::Color>>> {
    composed.tables[0]
        .rows
        .iter()
        .map(|r| r.cells.iter().map(|c| c.shd).collect())
        .collect()
}

/// Both bands on (the look 01E0 shape: every flag set, noHBand=0,
/// noVBand=0).
const LOOK_BOTH: &str = concat!(
    r#"<w:tblLook w:firstColumn="1" w:firstRow="1" w:lastColumn="1""#,
    r#" w:lastRow="1" w:noHBand="0" w:noVBand="0" w:val="01E0"/>"#,
);

/// The h-band look (04A0 shape: firstRow+firstColumn, v-band off).
const LOOK_H: &str = concat!(
    r#"<w:tblLook w:firstColumn="1" w:firstRow="1" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="0" w:noVBand="1" w:val="04A0"/>"#,
);

/// Both bands off (0620 shape).
const LOOK_NO_BANDS: &str = concat!(
    r#"<w:tblLook w:firstColumn="1" w:firstRow="1" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="1" w:noVBand="1" w:val="0620"/>"#,
);

#[test]
fn both_bands_paint_the_vertical_bands_only() {
    // T2/T13/T17 of the matrix: with the v-band enabled LO paints
    // the VERT bands only - the horz bands never render. Row 0 keeps
    // the firstRow fill, the last row the lastRow fill; the declared
    // column conditions own their columns (firstCol column 0, lastCol
    // the last), and the vert band indexes the remaining columns
    // (band1Vert on the first unowned one).
    let dir = TempDir::new("shdset-both");
    let composed = compose(&dir, &table(&grid(4, None), LOOK_BOTH));
    let cells = shd_grid(&composed);
    assert_eq!(
        cells[0],
        vec![Some(FIRST_ROW_FILL); 3],
        "row 0 = the firstRow fill on every column (the row condition owns the row)"
    );
    assert_eq!(
        cells[1],
        vec![Some(FIRST_COL_FILL), Some(BAND_V_FILL), Some(LAST_COL_FILL)],
        "row 1: firstCol owns column 0, the vert band indexes the unowned \
         columns (band1Vert first), lastCol owns the last column"
    );
    assert_eq!(
        cells[2],
        vec![Some(FIRST_COL_FILL), Some(BAND_V_FILL), Some(LAST_COL_FILL)],
        "the vert band is per column - row 2 repeats row 1 (no horz band)"
    );
    assert_eq!(
        cells[3],
        vec![Some(LAST_ROW_FILL); 3],
        "the last row = the lastRow fill (the row condition owns it)"
    );
}

#[test]
fn col_conditions_own_their_columns_in_the_horz_phase() {
    // T14 of the matrix: with the v-band off, the column conditions
    // still own their columns - the horz bands paint the remaining
    // columns only.
    let dir = TempDir::new("shdset-colh");
    let composed = compose(&dir, &table(&grid(4, None), LOOK_H));
    let cells = shd_grid(&composed);
    assert_eq!(
        cells[0],
        vec![Some(FIRST_ROW_FILL); 3],
        "row 0 = the firstRow fill"
    );
    assert_eq!(
        cells[1],
        vec![Some(FIRST_COL_FILL), Some(BAND_H_FILL), Some(BAND_H_FILL)],
        "row 1: firstCol owns column 0, the horz band paints the rest"
    );
    assert_eq!(
        cells[2],
        vec![Some(FIRST_COL_FILL), Some(BAND_H_FILL), Some(BAND_H_FILL)],
        "row 2 (band2Horz of this fixture also fills) - the column stays owned"
    );
}

#[test]
fn col_conditions_survive_the_disabled_bands() {
    // T16 of the matrix: both bands off - the column conditions
    // still fill their columns; the firstRow fill stays.
    let dir = TempDir::new("shdset-nobands");
    let composed = compose(&dir, &table(&grid(3, None), LOOK_NO_BANDS));
    let cells = shd_grid(&composed);
    assert_eq!(
        cells[0],
        vec![Some(FIRST_ROW_FILL); 3],
        "row 0 = the firstRow fill"
    );
    assert_eq!(
        cells[1],
        vec![Some(FIRST_COL_FILL), None, None],
        "bands off: only the selected column conditions fill (T16 - the \
         look selects firstColumn, not lastColumn)"
    );
    assert_eq!(
        cells[2],
        vec![Some(FIRST_COL_FILL), None, None],
        "the last row keeps the same reading (lastRow is not selected)"
    );
}

#[test]
fn explicit_auto_shd_suppresses_the_conditionals() {
    // T18 of the matrix (the L7-244 carrier): a cell carrying an
    // explicit `w:shd` - even `clear`/`fill="auto"` - declares its
    // own background and suppresses EVERY conditional fill, firstRow
    // included.
    let dir = TempDir::new("shdset-auto");
    let composed = compose(&dir, &table(&grid(4, Some("auto")), LOOK_H));
    let cells = shd_grid(&composed);
    assert!(
        cells.iter().all(|row| row.iter().all(|c| c.is_none())),
        "the explicit auto shd suppresses every conditional fill, got {cells:?}"
    );
}

#[test]
fn an_undeclared_vert_band_falls_back_to_the_horz_band() {
    // T20 of the matrix: in the vert phase a column whose vert band
    // block the style does NOT declare falls back to the HORZ band
    // of its row - the vert block owns the column only when it
    // exists. The T20 shape: no column conditions (nothing exempts
    // column 0), band1Vert + band1Horz declared, band2Vert absent -
    // LO paints col0/col2 with band1Vert and col1 with band1Horz on
    // the band1 rows.
    let dir = TempDir::new("shdset-vfallback");
    // Strip the column conditions and band2Vert from the suite
    // style: firstCol/lastCol (they would exempt their columns) and
    // band2Vert (the undeclared block under test).
    let style = styles()
        .replace(
            concat!(
                r#"<w:tblStylePr w:type="lastRow"><w:tcPr>"#,
                r#"<w:shd w:val="clear" w:color="auto" w:fill="AAFFAA"/>"#,
                r#"</w:tcPr></w:tblStylePr>"#,
            ),
            "",
        )
        .replace(
            concat!(
                r#"<w:tblStylePr w:type="firstCol"><w:tcPr>"#,
                r#"<w:shd w:val="clear" w:color="auto" w:fill="AAAAFF"/>"#,
                r#"</w:tcPr></w:tblStylePr>"#,
            ),
            "",
        )
        .replace(
            concat!(
                r#"<w:tblStylePr w:type="lastCol"><w:tcPr>"#,
                r#"<w:shd w:val="clear" w:color="auto" w:fill="FFAAFF"/>"#,
                r#"</w:tcPr></w:tblStylePr>"#,
            ),
            "",
        )
        .replace(
            concat!(
                r#"<w:tblStylePr w:type="band2Vert"><w:tcPr>"#,
                r#"<w:shd w:val="clear" w:color="auto" w:fill="C8C090"/>"#,
                r#"</w:tcPr></w:tblStylePr>"#,
            ),
            "",
        );
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(&table(&grid(3, None), LOOK_BOTH))
                .with_styles(&style),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let cells = shd_grid(&composed);
    assert_eq!(
        cells[0],
        vec![Some(FIRST_ROW_FILL); 3],
        "row 0 = the firstRow fill"
    );
    assert_eq!(
        cells[1],
        vec![Some(BAND_V_FILL), Some(BAND_H_FILL), Some(BAND_V_FILL)],
        "row 1: col0/col2 take band1Vert (declared), the undeclared \
         band2Vert column falls back to band1Horz"
    );
    assert_eq!(
        cells[2],
        vec![Some(BAND_V_FILL), Some(BAND_H_FILL), Some(BAND_V_FILL)],
        "row 2: the fallback repeats with band2Horz (same fill in \
         this fixture) - the column never goes empty"
    );
}

#[test]
fn explicit_auto_shd_keeps_the_direct_fill() {
    let dir = TempDir::new("shdset-direct");
    let rows = vec![
        vec![
            cell("r0c0", Some("BFBFBF")),
            cell("r0c1", Some("auto")),
            cell("r0c2", None),
        ],
        vec![
            cell("r1c0", Some("auto")),
            cell("r1c1", None),
            cell("r1c2", Some("BFBFBF")),
        ],
    ];
    let composed = compose(&dir, &table(&rows, LOOK_H));
    let cells = shd_grid(&composed);
    assert_eq!(
        cells,
        vec![
            vec![Some(DIRECT_FILL), None, Some(FIRST_ROW_FILL)],
            vec![None, Some(BAND_H_FILL), Some(DIRECT_FILL)],
        ],
        "the direct fill wins everywhere it is declared; the auto cell \
         suppresses the conditionals; the bare cell keeps them"
    );
}

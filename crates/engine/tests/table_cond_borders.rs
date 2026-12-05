// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! C5c (DOCX-NEW2 causa C5, law L-BT-SUPPRESS of
//! `TMP\docx-new2\verbale-c5.md` par. 16): the row's effective
//! insideH filetto comes from the CONDITION the `w:tblLook`
//! selects (the `w:tcBorders` of its `w:tblStylePr`) or from the
//! style-level `w:tcPr`, a declared `nil` suppressing it - the
//! row's `border_top_tw` and the drawn filetti follow the
//! EFFECTIVE value. The corpus parity (com-05: the bt charges,
//! both engines, `sz/8` per row) pins the unsuppressed base.
//!
//! Measured on the golden: MediumShading1-Accent1 declares
//! `insideH nil` in firstRow, band1Horz and band2Horz - with the
//! look's conditions active every row is exempt, and LibreOffice
//! renders NO inner filetto and charges NO bt (the pitch is the
//! bare content); LightGrid-Accent1 carries the same suppression
//! at its style-level `w:tcPr`.
//!
//! RED stage: runtime - the conditional tcBorders and the
//! style-level tcPr are not parsed, so every conditioned row
//! charges the tblPr's insideH.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const LOOK_ON: &str = concat!(
    r#"<w:tblLook w:firstColumn="1" w:firstRow="1" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="0" w:noVBand="1" w:val="04A0"/>"#,
);

const LOOK_NO_BAND: &str = concat!(
    r#"<w:tblLook w:firstColumn="0" w:firstRow="0" w:lastColumn="0""#,
    r#" w:lastRow="0" w:noHBand="1" w:noVBand="1" w:val="0620"/>"#,
);

/// The banded style: a full border set with insideH sz=8 (the
/// bt charges 20 tw), firstRow/band conditions declaring
/// `insideH nil` (the MediumShading1 shape).
fn styles(with_cond_suppression: bool, with_style_tcpr: bool) -> String {
    let conditions = if with_cond_suppression {
        concat!(
            r#"<w:tblStylePr w:type="firstRow"><w:tcPr><w:tcBorders>"#,
            r#"<w:insideH w:val="nil"/></w:tcBorders></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band1Horz"><w:tcPr><w:tcBorders>"#,
            r#"<w:insideH w:val="nil"/></w:tcBorders></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band2Horz"><w:tcPr><w:tcBorders>"#,
            r#"<w:insideH w:val="nil"/></w:tcBorders></w:tcPr></w:tblStylePr>"#,
        )
    } else {
        ""
    };
    let style_tcpr = if with_style_tcpr {
        r#"<w:tcPr><w:tcBorders><w:insideH w:val="nil"/></w:tcBorders></w:tcPr>"#
    } else {
        ""
    };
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
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"<w:insideH w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"</w:tblBorders></w:tblPr>"#,
            r#"{}{}"#,
            r#"</w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS,
        style_tcpr,
        conditions,
    )
}

fn cell(txt: &str) -> String {
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:t>{}</w:t></w:r></w:p></w:tc>"#,
        ),
        txt
    )
}

fn table(look: &str) -> String {
    let rows: String = (0..4)
        .map(|i| {
            format!(
                "<w:tr>{}{}</w:tr>",
                cell(&format!("r{i}a")),
                cell(&format!("r{i}b"))
            )
        })
        .collect();
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Bande"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/>{}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>{}</w:tbl>"#,
        ),
        look, rows
    )
}

fn compose(dir: &TempDir, body: &str, styles: String) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(body)
                .with_styles(&styles),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn the_conditions_suppress_the_row_filetto() {
    // L-BT-SUPPRESS: with the look's conditions active (firstRow +
    // bands, every row conditioned) and `insideH nil` declared in
    // each condition, the rows below the first charge NO top
    // filetto - the bt is zero (the MediumShading pitch law).
    let dir = TempDir::new("cond-nil");
    let composed = compose(&dir, &table(LOOK_ON), styles(true, false));
    let bts: Vec<i32> = composed.tables[0]
        .rows
        .iter()
        .map(|r| r.border_top_tw)
        .collect();
    assert_eq!(
        bts,
        vec![20, 0, 0, 0],
        "row 0 keeps the table top (sz8=20tw), the conditioned rows charge nothing"
    );
}

#[test]
fn without_conditions_the_filetto_charges() {
    // The com-05 parity pin: with no condition selected
    // (`noHBand=1`, `firstRow=0`) the tblPr's insideH charges on
    // every row below the first - both engines, measured.
    let dir = TempDir::new("cond-charge");
    let composed = compose(&dir, &table(LOOK_NO_BAND), styles(true, false));
    let bts: Vec<i32> = composed.tables[0]
        .rows
        .iter()
        .map(|r| r.border_top_tw)
        .collect();
    assert_eq!(
        bts,
        vec![20, 20, 20, 20],
        "no conditions: every row charges the insideH (com-05 parity)"
    );
}

#[test]
fn the_style_level_tcpr_suppresses_the_filetto() {
    // The LightGrid path: a style-level `w:tcPr` with `insideH
    // nil` suppresses the inner filetto for EVERY row, conditions
    // or not.
    let dir = TempDir::new("cond-style-tcpr");
    let composed = compose(&dir, &table(LOOK_NO_BAND), styles(false, true));
    let bts: Vec<i32> = composed.tables[0]
        .rows
        .iter()
        .map(|r| r.border_top_tw)
        .collect();
    assert_eq!(
        bts,
        vec![20, 0, 0, 0],
        "the style-level tcPr nil suppresses every inner filetto (row 0 keeps the table top)"
    );
}

/// The firstRow condition declaring its OWN bottom filetto (the
/// MediumShading1 shape: `bottom single sz8` + `insideH nil`) -
/// the boundary law of C5c-bis.
fn styles_firstrow_bottom() -> String {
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
            r#"<w:tblPr><w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"<w:insideH w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"</w:tblBorders></w:tblPr>"#,
            r#"<w:tblStylePr w:type="firstRow"><w:tcPr><w:tcBorders>"#,
            r#"<w:bottom w:val="single" w:sz="8" w:space="0" w:color="000000"/>"#,
            r#"<w:insideH w:val="nil"/>"#,
            r#"</w:tcBorders></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band1Horz"><w:tcPr><w:tcBorders>"#,
            r#"<w:insideH w:val="nil"/></w:tcBorders></w:tcPr></w:tblStylePr>"#,
            r#"<w:tblStylePr w:type="band2Horz"><w:tcPr><w:tcBorders>"#,
            r#"<w:insideH w:val="nil"/></w:tcBorders></w:tcPr></w:tblStylePr>"#,
            r#"</w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

#[test]
fn the_first_row_bottom_lives_at_the_boundary() {
    // C5c-bis (measured on the personnel replica: LO's first step
    // is 14.45 = the content plus the firstRow's own `bottom
    // single sz8`): the boundary between the first row and the
    // first banded row carries the DEPARTING row's conditional
    // bottom - the row below charges it as its top filetto, and
    // the render draws it. The boundaries inside the bands stay
    // suppressed (their conditions declare `insideH nil` only).
    let dir = TempDir::new("cond-firstrow-bottom");
    let composed = compose(&dir, &table(LOOK_ON), styles_firstrow_bottom());
    let bts: Vec<i32> = composed.tables[0]
        .rows
        .iter()
        .map(|r| r.border_top_tw)
        .collect();
    assert_eq!(
        bts,
        vec![20, 20, 0, 0],
        "row 0 keeps the table top; the boundary to the first band carries the firstRow bottom; the in-band boundaries stay nil"
    );
    assert_eq!(
        composed.tables[0].rows[0].border_bottom_tw, 20,
        "the firstRow own bottom band carries its declared filetto"
    );
}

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
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-TBLIND-DIRECT, verbale `TMP\g3\tblind-direct\
//! verbale-passo0.md` - the falsification of the diag-c5 par. 4.2
//! reading and the two laws the L2-022 carrier really carries).
//!
//! The diag-c5 hypothesis ("we drop the direct `tblInd` of a styleless
//! table") is FALSE: our border already sits at `filo + ind` (pinned
//! below). The uniform -5.65 pt channel of L2-022 decomposes into:
//!
//! **Law L-IND-PERSIDE** (mode-independent, the -103 tw term): the
//! direct `w:ind` merges with the style chain PER SIDE - a declared
//! slot wins, an undeclared slot SURVIVES from the chain. A
//! right-only direct `w:ind` does not switch the chain `left` off
//! (herm3: rows with and without the direct right ind render at the
//! same twip in LibreOffice, both modes; style ind 103 -> 500 moves
//! the text by exactly 397 tw). Our cascade was wholesale
//! (`direct.indent.or(chain)`), losing the chain left whenever any
//! direct `w:ind` exists.
//!
//! **Law L-FILETTO-INSET** (mode >= 15, the -10 tw term): the IN-FLOW
//! cell text pads from the border box by `P = max(f, f/2 + cm_left)`
//! where `f` is the cell's resolved LEFT filetto width (the 7-point
//! herm4 matrix, exact to the twip on every row; the f/2 + cm branch
//! is the +5 tw the recon-tblind matrix quantized away as "stroke
//! offset"). Mode <= 14 keeps `P = cm` (the L-TBLIND-UNIFIED text
//! law, unchanged). A FLOATING table keeps the unified float law
//! (herm5: a mode-15 float draws its filetto OUTSIDE and pads `cm`
//! only - pinned, not re-measured here).
//!
//! The suite also pins the neighbouring laws the briefing lists:
//! the direct `tblInd` of a styleless table is ACTIVE (the falsified
//! diag-c5 reading, now a pin), the default style's `tblInd` stays
//! inert without a reference (T28x-d), and `jc=center` replaces the
//! anchor (L-TORIG-CENTER).
//!
//! Errata (law L-HALFPEN, R-39, `TMP\confronto\sonde\sonda78.py` to
//! `sonda81.py`): the border moves too, by half the pen of the first
//! left border. The older verbale read those 5 tw as stroke
//! quantization; they scale with the pen, so they are placement.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The text column left edge: Letter page, the builder's default 720
/// margins.
const FILO: i32 = 720;

/// The 2-tw origin bias every placed run carries (`place_line`).
const BIAS: i32 = 2;

/// The direct `tblInd` of the carrier's tables (L2-022 tbl[0]).
const IND: i32 = 117;

/// Half the sz-4 pen (law L-HALFPEN).
const HALF_PEN: i32 = 5;

/// The `TableParagraph` style indent of the carrier (left 103).
const TP: i32 = 103;

/// The fixture styles: docDefaults zero the spacing, `TableNormal`
/// carries the corpus margins (tblInd 0, cellMar 0/108/0/108) and
/// `TP` is the named paragraph style with the carrier's left indent.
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
            r#"<w:style w:type="paragraph" w:customStyle="1" w:styleId="TP">"#,
            r#"<w:name w:val="Table Paragraph"/><w:basedOn w:val="Normal"/>"#,
            r#"<w:pPr><w:ind w:left="103"/></w:pPr></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#
        ),
        support::W_NS
    )
}

/// The mode-15 settings part (the L2-022 compatibility form).
fn settings15() -> String {
    format!(
        concat!(
            r#"<w:settings xmlns:w="{}">"#,
            r#"<w:compat><w:compatSetting w:name="compatibilityMode""#,
            r#" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/>"#,
            r#"</w:compat></w:settings>"#
        ),
        support::W_NS
    )
}

/// The sz-uniform border set (single, `sz` eighths on every side).
fn borders(sz: u32) -> String {
    format!(
        concat!(
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="single" w:sz="{sz}" w:space="0" w:color="000000"/>"#,
            r#"<w:left w:val="single" w:sz="{sz}" w:space="0" w:color="000000"/>"#,
            r#"<w:bottom w:val="single" w:sz="{sz}" w:space="0" w:color="000000"/>"#,
            r#"<w:right w:val="single" w:sz="{sz}" w:space="0" w:color="000000"/>"#,
            r#"<w:insideH w:val="single" w:sz="{sz}" w:space="0" w:color="000000"/>"#,
            r#"<w:insideV w:val="single" w:sz="{sz}" w:space="0" w:color="000000"/>"#,
            r#"</w:tblBorders>"#
        ),
        sz = sz
    )
}

/// The carrier's `w:tblPr` form (L2-022 tbl[0]): styleless, auto
/// width, direct `tblInd` 117, sz-4 borders, partial direct cellMar
/// left/right 0 (or none, for the chain-cm variant).
fn tblpr(sz: u32, cm: Option<i32>) -> String {
    let cm = cm
        .map(|tw| {
            format!(
                concat!(
                    r#"<w:tblCellMar><w:left w:w="{}" w:type="dxa"/>"#,
                    r#"<w:right w:w="{}" w:type="dxa"/></w:tblCellMar>"#
                ),
                tw, tw
            )
        })
        .unwrap_or_default();
    format!(
        concat!(
            r#"<w:tblW w:w="0" w:type="auto"/>"#,
            r#"<w:tblInd w:w="{ind}" w:type="dxa"/>"#,
            r#"{borders}<w:tblLayout w:type="fixed"/>{cm}"#,
            r#"<w:tblLook w:val="01E0" w:firstRow="1" w:lastRow="1""#,
            r#" w:firstColumn="1" w:lastColumn="1" w:noHBand="0" w:noVBand="0"/>"#
        ),
        ind = IND,
        borders = borders(sz),
        cm = cm,
    )
}

/// One cell paragraph: the `TP` style plus an optional direct
/// `w:ind`, one probe run.
fn cell_p(direct_ind: Option<&str>) -> String {
    let ind = direct_ind.unwrap_or("");
    format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="TP"/>{ind}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>CELLTEXT</w:t></w:r></w:p>"#
        ),
        ind = ind,
    )
}

/// The 4-column probe table (the carrier's grid shape): one row, one
/// gridSpan-4 cell carrying `cell_p`.
fn table(ppr_cell: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{tblpr}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="1246"/><w:gridCol w:w="993"/>"#,
            r#"<w:gridCol w:w="1559"/><w:gridCol w:w="850"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4648" w:type="dxa"/>"#,
            r#"<w:gridSpan w:val="4"/></w:tcPr>{cell}</w:tc></w:tr></w:tbl>"#
        ),
        tblpr = tblpr(4, Some(0)),
        cell = ppr_cell,
    )
}

/// A variant table with a parameterized `tblPr` (the law-2 matrix
/// points and the TORIG/T28x-d pins).
fn table_with(tblpr: &str, cell: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{tblpr}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="1246"/><w:gridCol w:w="993"/>"#,
            r#"<w:gridCol w:w="1559"/><w:gridCol w:w="850"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4648" w:type="dxa"/>"#,
            r#"<w:gridSpan w:val="4"/></w:tcPr>{cell}</w:tc></w:tr></w:tbl>"#
        ),
        tblpr = tblpr,
        cell = cell,
    )
}

fn compose(tag: &str, body: &str, mode: Option<u32>) -> Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec {
        page: (12240, 15840),
        paragraphs: Vec::new(),
        extra_body: body.to_string(),
        styles_xml: Some(styles()),
        ..DocxSpec::a4(&[])
    };
    if mode.is_some() {
        spec = spec.with_settings(&settings15());
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The table's left border edge: the leftmost vertical filetto.
fn border_x(composed: &Composed) -> i32 {
    composed.document.pages[0]
        .tables
        .iter()
        .flat_map(|table| &table.verticals)
        .map(|stroke| stroke.x_tw.get())
        .min()
        .expect("the table draws its filetti")
}

/// The first cell's text start: the leftmost run of the page (the
/// fixtures carry no body paragraphs).
fn text_x(composed: &Composed) -> i32 {
    composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .map(|run| run.x_tw.get())
        .min()
        .expect("the cell text renders")
}

#[test]
fn direct_partial_ind_merges_per_side_with_the_chain() {
    // L-IND-PERSIDE, cell facet: the carrier's exact form - styleless
    // table, direct tblInd 117, partial cellMar 0, cell paragraph on
    // the TP style (left 103) with a DIRECT right-only `w:ind`
    // (right 649, the L2-022 intro rows). LibreOffice renders the
    // chain left (herm3 row B == row A at the twip); the expected
    // text sits one chain-left right of the border.
    let composed = compose(
        "tblind-dir-cell",
        &table(&cell_p(Some(r#"<w:ind w:right="649"/>"#))),
        None,
    );
    assert_eq!(
        border_x(&composed),
        FILO + IND - HALF_PEN,
        "the direct tblInd of a styleless table is active (mode 14: ind - cm 0)"
    );
    assert_eq!(
        text_x(&composed),
        FILO + IND + TP + BIAS,
        "the direct right-only w:ind must not switch the chain left off"
    );
    // Body facet: the same merge on a body paragraph (the shared
    // `finish` fold - the raw paragraph is the only content).
    let body = concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="TP"/>"#,
        r#"<w:ind w:right="649"/></w:pPr>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
        r#"<w:t>CELLTEXT</w:t></w:r></w:p>"#
    );
    let composed = compose("tblind-dir-body", body, None);
    assert_eq!(
        text_x(&composed),
        FILO + TP + BIAS,
        "the body paragraph keeps the chain left under a right-only direct w:ind"
    );
}

#[test]
fn mode15_pads_the_cell_text_past_the_left_filetto() {
    // L-FILETTO-INSET: three points of the herm4 matrix (floor,
    // big-filetto, f/2 + cm branch) plus the mode-14 control.
    //
    // (cm 0, sz 4): P = max(10, 5 + 0) = 10.
    let m15 = compose("tblind-dir-m15", &table(&cell_p(None)), Some(15));
    assert_eq!(
        border_x(&m15),
        FILO + IND + HALF_PEN,
        "mode 15: border = filo + ind + half the pen"
    );
    assert_eq!(
        text_x(&m15),
        FILO + IND + 10 + TP + BIAS,
        "mode 15: the cell text pads max(f, f/2 + cm) past the border"
    );
    // The mode gate: legacy mode keeps the text at the indent, the
    // border steps back by half the pen (`sonda84.py`).
    let legacy = compose("tblind-dir-m14", &table(&cell_p(None)), None);
    assert_eq!(
        text_x(&legacy),
        FILO + IND + TP + BIAS,
        "mode <= 14: the text stands at the indent"
    );
    // (cm 0, sz 16 left): P = max(40, 20 + 0) = 40.
    let sz16 = compose(
        "tblind-dir-sz16",
        &table_with(&tblpr(16, Some(0)), &cell_p(None)),
        Some(15),
    );
    assert_eq!(
        text_x(&sz16),
        FILO + IND + 40 + TP + BIAS,
        "a sz-16 left filetto pads its full width"
    );
    // (chain cm 108, sz 4): P = max(10, 5 + 108) = 113 - the +5 tw
    // the recon-tblind matrix quantized away.
    let chain = compose(
        "tblind-dir-chain",
        &table_with(&tblpr(4, None), &cell_p(None)),
        Some(15),
    );
    assert_eq!(
        border_x(&chain),
        FILO + IND + HALF_PEN,
        "mode 15: the chain cellMar does not move the border"
    );
    assert_eq!(
        text_x(&chain),
        FILO + IND + 113 + TP + BIAS,
        "the f/2 + cm branch: a chain cm 108 under a sz-4 filetto pads 113"
    );
}

#[test]
fn the_neighbouring_laws_stay_pinned() {
    // (a) The falsified diag-c5 reading, pinned: a styleless table
    // with a direct tblInd places its border at filo + ind - cm in
    // BOTH modes (the law was already implemented; the carrier's
    // border coincides with LibreOffice at the filetto).
    let legacy = compose("tblind-dir-pin-a", &table(&cell_p(None)), None);
    assert_eq!(border_x(&legacy), FILO + IND - HALF_PEN);
    let m15 = compose("tblind-dir-pin-a15", &table(&cell_p(None)), Some(15));
    assert_eq!(border_x(&m15), FILO + IND + HALF_PEN);
    // (b) T28x-d: the default table style's `tblInd` stays inert
    // without a reference - a styleless table without a direct
    // tblInd borders at the filo even when TableNormal declares one.
    let mut spec_styles = styles();
    spec_styles = spec_styles.replace(
        r#"<w:tblInd w:w="0" w:type="dxa"/>"#,
        r#"<w:tblInd w:w="300" w:type="dxa"/>"#,
    );
    let dir = TempDir::new("tblind-dir-pin-b");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let no_ind_tblpr = format!(
        concat!(
            r#"<w:tblW w:w="0" w:type="auto"/>{borders}"#,
            r#"<w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblLook w:val="01E0" w:firstRow="1" w:lastRow="1""#,
            r#" w:firstColumn="1" w:lastColumn="1" w:noHBand="0" w:noVBand="0"/>"#
        ),
        borders = borders(4),
    );
    let spec = DocxSpec {
        page: (12240, 15840),
        paragraphs: Vec::new(),
        extra_body: table_with(&no_ind_tblpr, &cell_p(None)),
        styles_xml: Some(spec_styles),
        ..DocxSpec::a4(&[])
    };
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        border_x(&composed),
        FILO - HALF_PEN,
        "T28x-d: without a tblStyle reference the default style's tblInd is inert"
    );
    // (c) L-TORIG-CENTER: a declared center alignment replaces the
    // indent anchor - the border sits at the alignment position
    // alone (wrap box 10800, grid 4648: 720 + (10800 - 4648) / 2).
    let center_tblpr = format!(
        concat!(
            r#"<w:tblW w:w="0" w:type="auto"/>"#,
            r#"<w:tblInd w:w="{ind}" w:type="dxa"/>"#,
            r#"<w:jc w:val="center"/>{borders}<w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblLook w:val="01E0" w:firstRow="1" w:lastRow="1""#,
            r#" w:firstColumn="1" w:lastColumn="1" w:noHBand="0" w:noVBand="0"/>"#
        ),
        ind = IND,
        borders = borders(4),
    );
    let composed = compose(
        "tblind-dir-pin-c",
        &table_with(&center_tblpr, &cell_p(None)),
        None,
    );
    assert_eq!(
        border_x(&composed),
        FILO + (10800 - 4648) / 2,
        "TORIG: jc=center replaces the anchor, the tblInd is inert under it"
    );
}

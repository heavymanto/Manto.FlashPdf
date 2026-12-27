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

//! G3 (law L-FILETTO-RSIDE, verbale `TMP\g3\filetto-r\` - the herm8
//! emergency-break matrix, the herm10/herm11 space-threshold probes
//! and the m40-bisect regressions L2-047/L3-066): the RIGHT side of
//! the mode-15 cell inset - the declared lacuna n.1 of the
//! L-FILETTO-INSET verbale (`TMP\g3\tblind-direct\verbale-passo0.md`
//! par. 7: "the RIGHT padding of the cell - the wrap width - is not
//! measured").
//!
//! The LEFT law pads the in-flow cell text `max(f, f/2 + cm)` past
//! the border box from compatibilityMode 15 (herm4, exact). The
//! regression it uncovered: the box narrows from the LEFT with no
//! corresponding RELEASE on the right, so knife-edge cells wrap
//! where LibreOffice keeps one line:
//!
//! - **L2-047** (A -> D, `TMP\g3\m40-bisect\verbale.md` par. 4.2):
//!   the `noWrap` header cell keeps "Mosasauroidea" (72.58 pt) on
//!   ONE line in the golden at x 615.70-688.28 - the left law is
//!   EXACT there (the golden text sits at the law's position); what
//!   breaks is the FIT: the wrap width drops to 72.40 pt. The
//!   golden room is the pre-law 72.65 pt again once the right side
//!   releases.
//! - **L3-066** (A -> C, par. 4.3): same mechanism - the line "Who/
//!   what may be" enters the golden room with 0.00 pt margin; the
//!   left law's +5 tw moves the line start toward the golden and
//!   exposes the right side's 4 tw deficit.
//!
//! **The law** (herm10/herm11 space-threshold matrix, 12 points
//! exact to ±0.1 tw; the mode-14 rows cross-validate the instrument
//! against the ratified unified law): from mode 15 the in-flow
//! cell's wrap room is
//!
//! ```text
//! room = grid - ind - max(cm_l + cm_r, f_l/2 + 5)
//! ```
//!
//! - the LEFT pad (herm4: `max(f_l, f_l/2 + cm_l)`) shifts the pen
//!   but does NOT narrow the room - the text box is `[pen,
//!   pen + room]`, so the right edge reads `box_r + left_pad + 2 -
//!   max(cm_l + cm_r, f_l/2 + 5)` and the effective right pad is
//!   `max(cm_l + cm_r, f_l/2 + 5) - left_pad` (NEGATIVE under a fat
//!   left filetto with small cellMar: the room may extend past the
//!   border box, measured herm10 l16-cm0/cm20);
//! - the room is f_r-INVARIANT (herm11 l4-r16 == l4-r4 at the exact
//!   threshold) and mode-14 keeps the plain `grid - ind - cm_l -
//!   cm_r` (herm11 m14 rows: 4437.0 == our current arithmetic);
//! - at sz-4 the release is the carriers' `cm_r - 5`: the chain form
//!   `max(2*cm, 10) - (cm + 5)` = `cm - 5`.
//!
//! **L-CELLROOM (R-39, `sonda320.py` to `sonda325.py`)** replaces the
//! room: `max(cm_l + max(cm_r, h_r), h_l + h_r)`, `h_l` and `h_r` half
//! the borders of the table's FIRST cell, in every mode. The `5` above was
//! the half of a sz-4 right border.
//!
//! The herm8 emergency-bracket matrix agrees with the room law on
//! every point up to sz-16; the fat-filetto rows (sz 200/400) cut at
//! the painted ink instead - a declared lacuna (zero real-document
//! exposure, separate LO break path).
//!
//! **The `noWrap` falsification** (herm7/herm10/herm11): `w:noWrap`
//! is INERT for wrapping under fixed grid widths - LibreOffice's
//! exact fit threshold is IDENTICAL with and without it (herm11
//! `l4-r4-cm108-nw`); the L2-047 single line is the word FITTING the
//! released room, not a noWrap semantics. Pinned below so the
//! hypothesis stays falsified.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The text column left edge: Letter page, the builder's default 720
/// margins (the tblind_direct convention).
const FILO: i32 = 720;

/// The 2-tw origin bias every placed run carries (`place_line`).
const BIAS: i32 = 2;

/// The sz-4 filetto of the fixture borders (0.5 pt = 10 tw).
const FILETTO: i32 = 10;

/// The `TableParagraph` style indent of the herm fixtures.
const TP: i32 = 103;

/// The direct `tblInd` of the herm fixtures (the border box sits at
/// `FILO + IND` from mode 15).
const IND: i32 = 117;

/// The probe run size: 10 pt, so one font unit at advance 5 is
/// exactly 1 tw - the knife-edge words carry integer-tw widths.
const SZ: u32 = 20;
const SZ_UNITS_PER_TW: u16 = 5;

/// The fixture styles: docDefaults zero the spacing, `TableNormal`
/// carries the chain margins (tblInd 0, cellMar 0/108/0/108) and
/// `TP` is the named paragraph style with the herm left indent.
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

/// The mode-15 settings part.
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

/// The herm `w:tblPr`: styleless, auto width, direct `tblInd` 117,
/// sz-4 borders (or an asymmetric left-sz variant), direct cellMar
/// `cm` on both sides (or none, for the chain-cm variant).
fn tblpr(cm: Option<i32>) -> String {
    tblpr_borders(cm, 4)
}

/// The same with a parameterized LEFT border size (the floor probe).
fn tblpr_borders(cm: Option<i32>, lsz: u32) -> String {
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
            r#"<w:tblInd w:w="117" w:type="dxa"/>"#,
            r#"{borders}<w:tblLayout w:type="fixed"/>{cm}"#,
            r#"<w:tblLook w:val="01E0" w:firstRow="1" w:lastRow="1""#,
            r#" w:firstColumn="1" w:lastColumn="1" w:noHBand="0" w:noVBand="0"/>"#
        ),
        borders = borders(lsz),
        cm = cm,
    )
}

/// The gridSpan-4 probe cell (grid 4648): one paragraph on the `TP`
/// style carrying the knife-edge word, with optional `w:noWrap` and
/// `w:jc`. At `SZ` (10 pt) the probe `a` (5 units) advances exactly
/// 1 tw, so `word_tw` IS the word's width - and its glyph count.
fn cell(word_tw: i32, no_wrap: bool, jc: Option<&str>) -> String {
    let word = "a".repeat(word_tw.max(0) as usize);
    let nowrap = if no_wrap { "<w:noWrap/>" } else { "" };
    let jc = jc
        .map(|val| format!(r#"<w:jc w:val="{val}"/>"#))
        .unwrap_or_default();
    format!(
        concat!(
            r#"<w:tc><w:tcPr><w:tcW w:w="4648" w:type="dxa"/>"#,
            r#"<w:gridSpan w:val="4"/>{nowrap}</w:tcPr>"#,
            r#"<w:p><w:pPr><w:pStyle w:val="TP"/>{jc}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="{sz}"/><w:szCs w:val="{sz}"/></w:rPr>"#,
            r#"<w:t>{word}</w:t></w:r></w:p></w:tc>"#
        ),
        nowrap = nowrap,
        jc = jc,
        sz = SZ,
        word = word,
    )
}

/// The 4-column probe table over the herm grid (one row, one
/// gridSpan-4 cell).
fn table(tblpr: &str, cell: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{tblpr}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="1246"/><w:gridCol w:w="993"/>"#,
            r#"<w:gridCol w:w="1559"/><w:gridCol w:w="850"/></w:tblGrid>"#,
            r#"<w:tr>{cell}</w:tr></w:tbl>"#
        ),
        tblpr = tblpr,
        cell = cell,
    )
}

/// Compose a fixture: `body` lands in the document body, the font is
/// the probe face with the 1-tw `a` glyph, `mode` picks the settings
/// part.
fn compose(tag: &str, body: &str, mode: Option<u32>) -> Composed {
    let dir = TempDir::new(tag);
    let face = FaceSpec::probe().with_glyph('a', SZ_UNITS_PER_TW);
    dir.write("Probe.ttf", &ttf(&face));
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

/// The first cell paragraph's line count (the wrap decision).
fn cell_lines(composed: &Composed) -> usize {
    composed.tables[0].rows[0].cells[0].paragraphs[0]
        .lines
        .len()
}

/// The page's leftmost placed run x (the fixtures carry no body
/// text, so it is the cell's first run - the tblind_direct
/// convention).
fn cell_x(composed: &Composed) -> i32 {
    composed.document.pages[0]
        .lines
        .iter()
        .flat_map(|line| &line.runs)
        .map(|run| run.x_tw.get())
        .min()
        .expect("the cell text renders")
}

#[test]
fn mode15_releases_the_right_inset_past_the_filetto() {
    // The law's three matrix points (herm8), as knife-edge wrap
    // decisions. The probe font's `a` advances exactly 1 tw, so the
    // word widths are exact integers. The room subtracts the left
    // pad, the `TP` style indent (103) and the right pad.
    //
    // (a) chain cm 108 (the carriers' form): the left law pads 113;
    // the right releases 5 -> the room is 4648 - 113 - 103 - 103 =
    // 4329. The word 4326 fits ONLY under the release (the plain-cm
    // room is 4324): LibreOffice keeps it on one line.
    let chain = compose(
        "rside-chain",
        &table(&tblpr(None), &cell(4326, false, None)),
        Some(15),
    );
    assert_eq!(
        cell_lines(&chain),
        1,
        "mode 15, chain cm 108: the knife-edge word fits the released room"
    );
    // The left side stays pinned (the herm4 law): the line starts at
    // the border box plus the left pad plus the style indent.
    assert_eq!(
        cell_x(&chain),
        FILO + IND + FILETTO.max(FILETTO / 2 + 108) + TP + BIAS,
        "the left pad and the style indent are untouched by the release"
    );
    // (b) direct cm 20 on both sides: left pad max(10, 5+20) = 25;
    // the right releases to max(40, 10) - 25 = 15 -> room 4505
    // (plain cm: 4500). The word 4502 fits only under the release.
    let cm20 = compose(
        "rside-cm20",
        &table(&tblpr(Some(20)), &cell(4502, false, None)),
        Some(15),
    );
    assert_eq!(
        cell_lines(&cm20),
        1,
        "mode 15, direct cm 20: the release narrows the right pad to cm - f/2"
    );
    // (c) cm 0 on both sides: the room KEEPS the plain width - at
    // sz-4 the floor never bites (the left pad already covers it),
    // so the cm-0 form is a non-regression pin against a spurious
    // filetto floor (herm10 measured the room at exactly the plain
    // 4535).
    let cm0 = compose(
        "rside-cm0",
        &table(&tblpr(Some(0)), &cell(4533, false, None)),
        Some(15),
    );
    assert_eq!(
        cell_lines(&cm0),
        1,
        "mode 15, cm 0: the sz-4 room keeps the plain width (no floor)"
    );
    // (d) the FLOOR under a fat LEFT filetto (sz 16): the room ends
    // `f_l/2 + 5` = 25 short of the grid - the right pad goes
    // NEGATIVE (max(0, 25) - 40 = -15): the room may extend past
    // the border box. Room 4520 against the plain-cm 4505; the word
    // 4512 fits only under the floor (herm10/herm11 measured 4520
    // exactly, twice).
    // The right border of that probe is the sz-4 one.
    let thick_left = tblpr_borders(Some(0), 16).replacen(
        r#"<w:right w:val="single" w:sz="16""#,
        r#"<w:right w:val="single" w:sz="4""#,
        1,
    );
    let floor = compose(
        "rside-floor",
        &table(&thick_left, &cell(4512, false, None)),
        Some(15),
    );
    assert_eq!(
        cell_lines(&floor),
        1,
        "mode 15, sz-16 left filetto: the f_l/2 + 5 floor widens the room past the box"
    );
}

#[test]
fn mode14_reads_the_same_room() {
    // L-CELLROOM (R-39): the margins rule here, in every mode. The chain room is 4648 - 0 - 103 - 108 = 4437;
    // the word 4439 breaks in BOTH the old and the new law.
    let chain = compose(
        "rside-chain-m14",
        &table(&tblpr(None), &cell(4439, false, None)),
        None,
    );
    assert_eq!(
        cell_lines(&chain),
        2,
        "mode <= 14: the margins are wider than the borders"
    );
    // With cm 0 the two half borders rule: room 4648 - 10 - 103 = 4535
    // (`sonda321.py`, errata: the floor was read as a mode 15 law).
    let cm0 = compose(
        "rside-cm0-m14",
        &table(&tblpr(Some(0)), &cell(4543, false, None)),
        None,
    );
    assert_eq!(
        cell_lines(&cm0),
        2,
        "mode <= 14, cm 0: the half borders narrow the room"
    );
}

#[test]
fn nowrap_does_not_protect_overflowing_content() {
    // The falsification pin (herm7/herm10): under fixed grid widths
    // LibreOffice BREAKS a noWrap cell's overlong word exactly like
    // a plain cell - the L2-047 single line is the word fitting the
    // released room, not a noWrap semantics. The word 4331 exceeds
    // even the released room 4329: two lines, noWrap or not.
    let nowrap = compose(
        "rside-nowrap",
        &table(&tblpr(None), &cell(4331, true, None)),
        Some(15),
    );
    assert_eq!(
        cell_lines(&nowrap),
        2,
        "noWrap is inert for wrapping under fixed grid widths"
    );
}

#[test]
fn l2_047_header_cell_keeps_the_knife_edge_word() {
    // The regression carrier, ermetico: the L2-047 header cell is a
    // single 1669-tw column (gridCol), chain cm 108, sz-4 filetti,
    // `noWrap` + `w:jc center`, 12 pt, NO paragraph style (the real
    // header paragraph carries no indent) - "Mosasauroidea" (1451.6
    // tw at TNR 12) against the golden room 1453. The probe word is
    // 1452 tw (the `a` at 25 units = 6 tw, 242 glyphs): it fits only
    // under the release (the plain-cm room is 1448) - LibreOffice
    // keeps ONE line and centers it in the room.
    let word = "a".repeat(242);
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr>{tblpr}</w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="1669"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="1669" w:type="dxa"/>"#,
            r#"<w:noWrap/><w:vAlign w:val="center"/></w:tcPr>"#,
            r#"<w:p><w:pPr><w:jc w:val="center"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr>"#,
            r#"<w:t>{word}</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        ),
        tblpr = tblpr(None),
        word = word,
    );
    let dir = TempDir::new("rside-l2047");
    let face = FaceSpec::probe().with_glyph('a', 25);
    dir.write("Probe.ttf", &ttf(&face));
    let spec = DocxSpec {
        page: (12240, 15840),
        paragraphs: Vec::new(),
        extra_body: body,
        styles_xml: Some(styles()),
        ..DocxSpec::a4(&[])
    }
    .with_settings(&settings15());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    assert_eq!(
        cell_lines(&composed),
        1,
        "L2-047: the knife-edge header word stays on one line (golden 615.70-688.28)"
    );
    // Centered in the released room [box+113, box+1669-103] (box at
    // FILO+IND): the 1-tw slack centers the word at the room's left
    // edge (+ the 2-tw bias), never left of it.
    let room_left = FILO + IND + FILETTO.max(FILETTO / 2 + 108);
    assert!(
        (room_left + BIAS..=room_left + BIAS + 1).contains(&cell_x(&composed)),
        "the centered word sits at the released room's left edge"
    );
}

/// The widest word on one line in the second cell of the second row, whose
/// box is 3000 tw wide; `first` are the left and right borders of the first
/// cell, `own` those of the measured one.
fn second_room(margins: (i32, i32), first: (u32, u32), own: (u32, u32)) -> i32 {
    let side = |name: &str, sz: u32| match sz {
        0 => format!(r#"<w:{name} w:val="nil"/>"#),
        _ => format!(r#"<w:{name} w:val="single" w:sz="{sz}" w:space="0" w:color="auto"/>"#),
    };
    let cell = |(left, right): (u32, u32), text: &str| {
        format!(
            concat!(
                r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/><w:tcBorders>{}{}</w:tcBorders>"#,
                r#"</w:tcPr><w:p><w:r><w:rPr><w:sz w:val="20"/></w:rPr><w:t>{}</w:t></w:r></w:p></w:tc>"#,
            ),
            side("left", left),
            side("right", right),
            text
        )
    };
    let fits = |word_tw: i32| {
        let word = "a".repeat(word_tw as usize);
        let body = format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
                r#"<w:tblCellMar><w:left w:w="{}" w:type="dxa"/><w:right w:w="{}" w:type="dxa"/>"#,
                r#"</w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/>"#,
                r#"</w:tblGrid><w:tr>{}{}</w:tr><w:tr>{}{}</w:tr></w:tbl>"#,
            ),
            margins.0,
            margins.1,
            cell(first, ""),
            cell((0, 0), ""),
            cell((0, 0), ""),
            cell(own, &word),
        );
        let composed = compose("cell-room", &body, Some(15));
        composed.tables[0].rows[1].cells[1].paragraphs[0]
            .lines
            .len()
            == 1
    };
    let (mut low, mut high) = (2000, 3001);
    while high - low > 1 {
        let middle = (low + high) / 2;
        if fits(middle) {
            low = middle
        } else {
            high = middle
        }
    }
    low
}

#[test]
fn the_borders_of_the_first_cell_narrow_every_cell() {
    // L-CELLROOM: sz 36 is 90 tw, its half 45.
    assert_eq!(second_room((0, 0), (0, 0), (0, 0)), 3000);
    assert_eq!(second_room((0, 0), (36, 0), (0, 0)), 2955);
    assert_eq!(second_room((0, 0), (0, 36), (0, 0)), 2955);
    assert_eq!(second_room((0, 0), (36, 36), (0, 0)), 2910);
    assert_eq!(second_room((0, 0), (0, 0), (36, 36)), 3000);
    // The right half competes with the right margin, the left one only
    // with both.
    assert_eq!(second_room((100, 0), (36, 36), (0, 0)), 2855);
    assert_eq!(second_room((0, 100), (36, 36), (0, 0)), 2900);
    assert_eq!(second_room((60, 20), (36, 36), (0, 0)), 2895);
}

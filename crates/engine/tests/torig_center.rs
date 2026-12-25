// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License, version 3, for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 (law L-TORIG-CENTER, verbale `TMP\g3\diag-c4\verbale.md` §3.1, the
//! jc matrix of `TMP\g3\torig\sonda\sonda_matrix.txt`): the X origin of
//! a table that DECLARES an alignment.
//!
//! A declared `w:jc` center or right REPLACES the indent anchor of
//! L-TBLIND-UNIFIED: the border places at the alignment position alone -
//!
//! ```text
//! center: border = filo + (box - W) / 2     (tblInd and cm inert)
//! right:  border = filo + box - W           (tblInd and cm inert)
//! left/absent: the L-TBLIND-UNIFIED anchor (filo + ind - cm-[mode<=14])
//! ```
//!
//! The falsification (the L4-135 sonda, five variants then extended to
//! the 14-case matrix): the border does not move when `tblInd` varies
//! -432/0/+432 under center, in EITHER compatibility mode (934 tw on
//! the overwide 10373-in-9360 carrier, 1607 tw exact on the fitting
//! 9026 one); `right` flushes 427/1774 tw exact; `left` keeps the
//! unified anchor (900 at mode 14, 1008 at mode 15). The law is
//! mode-INDEPENDENT: the mode only gates the left/absent anchor.
//!
//! Carriers: L4-135 (overwide 10373, jc center, tblInd -432, mode 14 -
//! the whole 5-page table block sat 539 tw = tblInd - cm left of the
//! golden), L4-144 tbl1 (overwide 16461, jc center, chain tblInd 0),
//! L4-156/L5-219 (direct tblInd 93). The certified corpus carries NO
//! center/right table at all (`census_certified2.txt`, 128 docs) - the
//! gates are immune by construction.
//!
//! Declared gaps: a NESTED centered table keeps the measured L-TBLJC
//! host-box formula (the L4-92 carrier carries no tblInd - the
//! ind-under-center question was never measured inside a host cell);
//! a floating table ignores the alignment (zero jc instances).

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The ECMA left cellMar the TableNormal default declares.
const CM: i32 = 108;

/// The 2-tw origin bias every placed run carries (`place_line`).
const BIAS: i32 = 2;

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="TableNormal">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            // a0ind: NAMED, chain-only tblInd 300 (the L4-144 carrier
            // shape - an indent that arrives via the style chain).
            r#"<w:style w:type="table" w:styleId="a0ind">"#,
            r#"<w:name w:val="a0ind"/><w:basedOn w:val="TableNormal"/>"#,
            r#"<w:tblPr><w:tblInd w:w="300" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:left w:w="115" w:type="dxa"/>"#,
            r#"<w:right w:w="115" w:type="dxa"/></w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#
        ),
        support::W_NS
    )
}

/// The settings part of one compatibility mode: `None` keeps the
/// part absent (the legacy behaviour).
fn settings(mode: Option<u32>) -> Option<String> {
    mode.map(|mode| {
        format!(
            concat!(
                r#"<w:settings xmlns:w="{}">"#,
                r#"<w:compat><w:compatSetting w:name="compatibilityMode""#,
                r#" w:uri="http://schemas.microsoft.com/office/word" w:val="{}"/>"#,
                r#"</w:compat></w:settings>"#
            ),
            support::W_NS,
            mode
        )
    })
}

const BORDERS: &str = concat!(
    r#"<w:tblBorders>"#,
    r#"<w:top w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="000000"/>"#,
    r#"</w:tblBorders>"#
);

/// The `w:tblPr` of one variant: an optional style reference, a
/// declared width, an optional `w:jc` and an optional `w:tblInd`.
fn tblpr(style: Option<&str>, width: i32, jc: Option<&str>, ind: Option<i32>) -> String {
    let style_xml = style
        .map(|id| format!(r#"<w:tblStyle w:val="{id}"/>"#))
        .unwrap_or_default();
    let jc_xml = jc
        .map(|v| format!(r#"<w:jc w:val="{v}"/>"#))
        .unwrap_or_default();
    let ind_xml = ind
        .map(|tw| format!(r#"<w:tblInd w:w="{tw}" w:type="dxa"/>"#))
        .unwrap_or_default();
    format!(
        concat!(
            r#"{}<w:tblW w:w="{}" w:type="dxa"/>{}"#,
            r#"{}<w:tblLayout w:type="fixed"/>{}"#,
        ),
        style_xml, width, jc_xml, BORDERS, ind_xml,
    )
}

/// The one-row two-cell probe table (each cell half the width).
fn table(tblpr: &str, width: i32) -> String {
    let half = width / 2;
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{}"#,
            r#"<w:tblLook w:val="0400" w:firstRow="0" w:lastRow="0" w:firstColumn="0" w:lastColumn="0" w:noHBand="0" w:noVBand="1"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{}"/><w:gridCol w:w="{}"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>CELLTEXT</w:t></w:r></w:p></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>X</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#
        ),
        tblpr, half, half, half, half,
    )
}

fn compose(tag: &str, tblpr: &str, width: i32, mode: Option<u32>) -> Composed {
    let dir = TempDir::new(tag);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec {
        page: (12240, 15840),
        paragraphs: Vec::new(),
        extra_body: table(tblpr, width),
        styles_xml: Some(styles()),
        ..DocxSpec::a4(&[])
    };
    if let Some(xml) = settings(mode) {
        spec = spec.with_settings(&xml);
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

/// The first cell's text start: the leftmost run of the page.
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
fn overwide_center_replaces_the_indent_anchor() {
    // The L4-135 carrier shape: 11800 in the 10800 box (overflow
    // 1000), jc center, direct tblInd -432, legacy mode. The law:
    // border = 720 + (10800 - 11800)/2 = 220, text = 220 + 110.
    let composed = compose(
        "torig-over-center",
        &tblpr(None, 11800, Some("center"), Some(-432)),
        11800,
        None,
    );
    assert_eq!(
        border_x(&composed),
        220,
        "the overwide centered border sits at the column center"
    );
    assert_eq!(
        text_x(&composed),
        220 + CM + BIAS,
        "the cell text follows the centered border"
    );
}

#[test]
fn center_makes_the_direct_indent_inert() {
    // The falsifier (sonda v1/v2): tblInd 0 and +432 leave the
    // centered border at the SAME 220 - the indent never joins the
    // alignment arithmetic.
    for ind in [0, 432] {
        let composed = compose(
            "torig-center-inert",
            &tblpr(None, 11800, Some("center"), Some(ind)),
            11800,
            None,
        );
        assert_eq!(
            border_x(&composed),
            220,
            "tblInd {ind} is inert under a declared center"
        );
        assert_eq!(text_x(&composed), 220 + CM + BIAS);
    }
}

#[test]
fn fitting_center_replaces_the_indent_anchor() {
    // The v4/f14 law: a FITTING 6000 tw table with tblInd -432
    // centers exactly - border = 720 + (10800 - 6000)/2 = 3120.
    let composed = compose(
        "torig-fit-center",
        &tblpr(None, 6000, Some("center"), Some(-432)),
        6000,
        None,
    );
    assert_eq!(
        border_x(&composed),
        3120,
        "the fitting centered border sits at the column center"
    );
    assert_eq!(text_x(&composed), 3120 + CM + BIAS);
}

#[test]
fn center_replaces_the_anchor_in_mode_15() {
    // The law is mode-independent (the c15 sonda rows: 934/1607
    // identical to mode 14): at compatibilityMode 15 the centered
    // border still ignores the declared tblInd, and the text pads
    // the bare cell margin past it: the half rule of L-FILETTO-INSET
    // belongs to the anchor the alignment replaces (measured in
    // LibreOffice in both modes, sonda114).
    let composed = compose(
        "torig-center-m15",
        &tblpr(None, 11800, Some("center"), Some(-432)),
        11800,
        Some(15),
    );
    assert_eq!(
        border_x(&composed),
        220,
        "mode 15 does not resurrect the indent under center"
    );
    assert_eq!(text_x(&composed), 220 + CM + BIAS);
}

#[test]
fn left_keeps_the_unified_indent_anchor() {
    // The pin: with NO declared alignment the L-TBLIND-UNIFIED
    // anchor stays - border = 720 - 432 - 108 = 180 (legacy mode).
    let composed = compose(
        "torig-left-pin",
        &tblpr(None, 6000, None, Some(-432)),
        6000,
        None,
    );
    assert_eq!(
        border_x(&composed),
        180,
        "left/absent keeps the unified indent anchor"
    );
    assert_eq!(text_x(&composed), 180 + CM + BIAS);
}

#[test]
fn right_flushes_the_box_right_edge() {
    // The r14/rf14 law: right flushes the border's right edge to
    // the box's right edge - border = 720 + 10800 - 6000 = 5520,
    // with the declared tblInd inert.
    let composed = compose(
        "torig-right",
        &tblpr(None, 6000, Some("right"), Some(-432)),
        6000,
        None,
    );
    assert_eq!(
        border_x(&composed),
        5520,
        "right flushes to the box right edge without the indent"
    );
    assert_eq!(text_x(&composed), 5520 + CM + BIAS);
}

#[test]
fn center_makes_the_chain_indent_inert() {
    // The L4-144 carrier shape: the indent arrives via the style
    // chain (a0ind, tblInd 300, cellMar 115) - under center the
    // indent is inert: border = 720 + (10800 - 6000)/2 = 3120 and
    // the text follows at the chain cellMar.
    let composed = compose(
        "torig-chain-center",
        &tblpr(Some("a0ind"), 6000, Some("center"), None),
        6000,
        None,
    );
    assert_eq!(
        border_x(&composed),
        3120,
        "the chain indent is inert under a declared center"
    );
    assert_eq!(text_x(&composed), 3120 + 115 + BIAS);
}

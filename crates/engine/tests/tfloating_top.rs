// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the TOP-LEVEL floating table (T28x-f, night
//! campaign, letter 013749590 - the only top-level `w:tblpPr` of
//! the whole park). The laws come from the black-box probes on the
//! golden master (`TMP\t28\t28x\t28f_probe2.txt` on the real letter,
//! `t28f_law_probe.txt` on the synthetic minimal):
//!
//! - law TF1 (X): the float's border left sits at the ordinary
//!   in-flow left PLUS `tblpX` - linear, no clamp (the letter:
//!   tblpX -176/0/+300 move the border 24.4/33.2/48.2 pt, the
//!   deltas exactly 176/300 tw). G3 errata (L-TBLIND-UNIFIED,
//!   `TMP\g3\recon-tblind\verbale.md` par. 4.3): that equality of
//!   the float and the in-flow border is the MODE-15 shape (the
//!   letter); the legacy modes subtract the cellMar from the float
//!   (L2-025) - the pins below read the two regimes;
//! - law TF2 (Y): the float's top filetto sits at the ordinary
//!   in-flow top PLUS `tblpY` (the probe: tblpY 0/94/200/300 move
//!   the box linearly);
//! - law TF3 (the flow): the float does not reserve its footprint -
//!   the paragraph after it anchors where it would anchor WITHOUT
//!   the table (the letter: the five empty marks flow under the
//!   invisible overlap and the following table lands at their
//!   natural bottom); when the float's own placement moved the flow
//!   to a fresh page top, the following flow restarts at that page
//!   top;
//! - the vocabulary: an explicit `w:tblpX` is IN (the T28h
//!   nested-only scoping is superseded at the top level); a page
//!   anchor keeps the honest `Feature::Table` reason.
//!
//! RED stage: the top-level float composes in flow with the honest
//! reason (the T28h law), so the offset and flow expectations below
//! observe the in-flow values instead.

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the T17e fixture, verbatim (tfloating.rs).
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

fn para(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// One top-level table: one column, two rows, with or without the
/// `w:tblpPr` floating declaration. NO `w:tblStyle` reference: the
/// TF1/TF2 laws were measured on the 013749590 letter's no-ref
/// float; the C3c L-TFFLOATX law (a resolved reference floats the
/// border at the filo) has its own suite (`c3c_float_border.rs`).
fn table(tblppr: Option<(&str, &str)>, width: i32) -> String {
    let float = tblppr
        .map(|(x, y)| {
            format!(r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin" w:tblpX="{x}" w:tblpY="{y}"/>"#)
        })
        .unwrap_or_default();
    table_raw(&float, width)
}

/// The same table with a RAW `w:tblpPr` string (the L-PGFLOAT
/// page-anchor shapes).
fn table_raw(tblppr: &str, width: i32) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>"#,
            r#"<w:tblBorders><w:top w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="single" w:sz="4" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders>"#,
            r#"{}"#,
            r#"<w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{}" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
            r#"</w:tbl>"#,
        ),
        tblppr,
        width,
        width,
        width,
        para("F1"),
        width,
        para("F2")
    )
}

fn fixture(dir: &TempDir, body: &str) -> Composed {
    fixture_mode(dir, body, None)
}

fn fixture_mode(dir: &TempDir, body: &str, mode: Option<u32>) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec {
        page: (11906, 16838),
        paragraphs: vec!["Body text".to_string()],
        extra_body: body.to_string(),
        styles_xml: Some(styles()),
        numbering_xml: None,
        media: Vec::new(),
        ..DocxSpec::a4(&[])
    };
    if let Some(mode) = mode {
        spec = spec.with_settings(&format!(
            concat!(
                r#"<w:settings xmlns:w="{}">"#,
                r#"<w:compat><w:compatSetting w:name="compatibilityMode""#,
                r#" w:uri="http://schemas.microsoft.com/office/word" w:val="{}"/>"#,
                r#"</w:compat></w:settings>"#
            ),
            support::W_NS,
            mode
        ));
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The first page's horizontal filetti: (x0, x1, top).
fn horizontals(composed: &Composed) -> Vec<(i32, i32, i32)> {
    composed.document.pages[0]
        .tables
        .iter()
        .flat_map(|table| &table.horizontals)
        .map(|stroke| (stroke.x0_tw.get(), stroke.x1_tw.get(), stroke.top_tw.get()))
        .collect()
}

/// The first page's text-line baselines, sorted.
fn baselines(composed: &Composed) -> Vec<i32> {
    let mut v: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    v.sort();
    v
}

/// The float's top-left filetto: the stroke with the smallest top.
fn top_left_stroke(composed: &Composed) -> (i32, i32, i32) {
    let mut strokes = horizontals(composed);
    assert!(!strokes.is_empty(), "the table draws its filetti");
    strokes.sort_by_key(|s| (s.2, s.0));
    strokes[0]
}

#[test]
fn the_declared_offsets_shift_the_float_linearly() {
    // TF1 (the tblpX slope), repinned for G3 L-TBLIND-UNIFIED: two
    // floats that differ only in `tblpX` differ by exactly that -
    // the cellMar the mode gate subtracts cancels, so the slope is
    // 1 in every mode (the probe sweeps of the verbale par. 4.2).
    // ERRATA: the original pin compared the float against the SAME
    // TABLE IN FLOW - a mode-15 relation (the 013749590 letter,
    // where the float and the in-flow border coincide at tblpX 0)
    // that the legacy modes break by the cellMar (L2-025); the
    // mode-15 equality has its own leg in
    // `zero_offsets_match_the_in_flow_rendering` below.
    let near = {
        let dir = TempDir::new("float-top-near");
        let body = format!("{}{}", table(Some(("-176", "94")), 3000), para("TAIL"));
        fixture(&dir, &body)
    };
    let far = {
        let dir = TempDir::new("float-top-far");
        let body = format!("{}{}", table(Some(("0", "94")), 3000), para("TAIL"));
        fixture(&dir, &body)
    };
    let (nx0, nx1, ntop) = top_left_stroke(&near);
    let (fx0, fx1, ftop) = top_left_stroke(&far);
    assert_eq!(
        (fx0 - nx0, fx1 - nx1, ftop - ntop),
        (176, 176, 0),
        "the float follows tblpX with slope 1: near ({nx0},{nx1},{ntop}) far ({fx0},{fx1},{ftop})"
    );
}

#[test]
fn zero_offsets_match_the_in_flow_rendering() {
    // ERRATA (G3 L-TBLIND-UNIFIED, verbale
    // `TMP\g3\recon-tblind\verbale.md` par. 4.3): the zero-offset
    // float equals the in-flow rendering only from mode 15 on (the
    // letter's TF1 shape); in the legacy modes the float subtracts
    // the cellMar from the border - the L2-025 falsification (a
    // mode-14 float mutated to mode 15 moves by exactly the
    // cellMar, 108 tw here).
    let plain = {
        let dir = TempDir::new("float-top-zero-plain");
        let body = format!("{}{}", table(None, 3000), para("TAIL"));
        fixture(&dir, &body)
    };
    let zero_legacy = {
        let dir = TempDir::new("float-top-zero");
        let body = format!("{}{}", table(Some(("0", "0")), 3000), para("TAIL"));
        fixture(&dir, &body)
    };
    let (px0, px1, ptop) = top_left_stroke(&plain);
    let (zx0, zx1, ztop) = top_left_stroke(&zero_legacy);
    assert_eq!(
        (zx0 - px0, zx1 - px1, ztop - ptop),
        (-108, -108, 0),
        "the legacy zero-offset float sits one cellMar left of the in-flow border: \
         plain ({px0},{px1},{ptop}) zero ({zx0},{zx1},{ztop})"
    );
    let zero_m15 = {
        let dir = TempDir::new("float-top-zero-m15");
        let body = format!("{}{}", table(Some(("0", "0")), 3000), para("TAIL"));
        fixture_mode(&dir, &body, Some(15))
    };
    assert_eq!(
        top_left_stroke(&zero_m15),
        top_left_stroke(&plain),
        "the mode-15 zero-offset float matches the in-flow rendering (the letter's TF1)"
    );
}

#[test]
fn the_flow_after_the_float_ignores_its_footprint() {
    // TF3 + C3c errata (law L-TFPUSH): the EMPTY trailing
    // paragraph keeps its natural position (the letter's five
    // marks flow under the invisible overlap), while the first
    // paragraph WITH CONTENT anchors below the float's exit -
    // exactly where it would anchor after the SAME table IN FLOW
    // (the L2-035 law: the text never climbs over the float). The
    // old pin read the letter's degenerate shape (its float's exit
    // coincides with the natural position) as a universal
    // no-push; the first non-degenerate carrier (L2-035) says
    // push.
    let empty = r#"<w:p><w:pPr><w:rPr><w:sz w:val="16"/></w:rPr></w:pPr></w:p>"#;
    let with_float = {
        let dir = TempDir::new("float-top-flow");
        let body = format!(
            "{}{}{}",
            table(Some(("-176", "94")), 9026),
            empty,
            para("TAIL")
        );
        fixture(&dir, &body)
    };
    let without = {
        let dir = TempDir::new("float-top-nofloat");
        let body = format!("{}{}", empty, para("TAIL"));
        fixture(&dir, &body)
    };
    // The empty paragraph's baseline survives the float at its
    // natural position (the letter's marks under the overlay).
    let with = baselines(&with_float);
    let without_baselines = baselines(&without);
    let empty_baseline = without_baselines[0];
    assert!(
        with.contains(&empty_baseline),
        "the empty paragraph keeps its natural baseline {empty_baseline} \
         under the float: with {with:?}"
    );
    // The content paragraph anchors below the float's exit (the
    // L2-035 push): below the float's own last cell line, and NOT
    // at its no-table natural position when the float's exit sits
    // deeper (this fixture's shape: the exit is deeper than the
    // natural 1733 - the letter's was not, there the push is a
    // no-op).
    let tail_with = *with.last().expect("the float document has lines");
    let float_last_cell = with[with.len() - 2]; // the last table row's line
    assert!(
        tail_with > float_last_cell,
        "the content paragraph lands below the float's last row: \
         {tail_with} vs {float_last_cell}"
    );
    let tail_natural = *without_baselines
        .last()
        .expect("the no-table document has lines");
    assert_ne!(
        tail_with, tail_natural,
        "the push fired: the exit sits deeper than the natural {tail_natural}"
    );
    assert!(
        tail_with > tail_natural,
        "the push moves the paragraph DOWN, never up: {tail_with} vs {tail_natural}"
    );
}

#[test]
fn the_top_level_float_leaves_no_honest_reason() {
    // The vocabulary: an explicit tblpX is IN at the top level - no
    // Feature::Table reason for the in-vocabulary float.
    let dir = TempDir::new("float-top-honest");
    let body = format!("{}{}", table(Some(("-176", "94")), 3000), para("TAIL"));
    let composed = fixture(&dir, &body);
    if let FallbackDecision::Fallback(reasons) = &composed.decision {
        assert!(
            !reasons.iter().any(|r| r.feature == Feature::Table),
            "no Table reason for the in-vocabulary float: {reasons:?}"
        );
    }
}

#[test]
fn a_page_anchor_with_tblpx_spec_keeps_the_honest_reason() {
    // ERRATA (G3 L-PGFLOAT): the page anchors are vocabulary at the
    // top level now (see the two law tests below) - the vocabulary
    // BOUNDARY moves to the `tblpXSpec` qualification: a centered
    // page anchor (the L4-142 carrier's two `tblpXSpec="center"`
    // tables) has no measured law and keeps the honest reason with
    // the in-flow rendering.
    let dir = TempDir::new("float-top-page-spec");
    let body = format!(
        "{}{}",
        table_raw(
            r#"<w:tblpPr w:vertAnchor="page" w:horzAnchor="page" w:tblpXSpec="center" w:tblpY="198"/>"#,
            3000
        ),
        para("TAIL")
    );
    let composed = fixture(&dir, &body);
    let FallbackDecision::Fallback(reasons) = &composed.decision else {
        panic!(
            "a tblpXSpec page anchor stays honest: {:?}",
            composed.decision
        );
    };
    assert!(
        reasons.iter().any(|r| r.feature == Feature::Table),
        "the Table reason: {reasons:?}"
    );
}

#[test]
fn page_anchored_float_reads_the_page_origin() {
    // G3 L-PGFLOAT (diag-geom verbale LEGGE 5, decomposed on the
    // L2-042 golden - A4, margins 1800, tblpX 829, tblpY 3421):
    // a `horzAnchor="page"` float computes its border X from the
    // PAGE EDGE, not from the filo - `x = tblpX - first_cellMar`
    // (the golden draws the border box at 36.1 pt = 829 - 108 tw
    // and the first cell text at 41.55 pt = tblpX), keeping the
    // L-TBLIND-UNIFIED cellMar subtraction of the legacy modes
    // (the carrier is mode 14; the mode-15 page shape follows the
    // unified no-subtraction reading, unmeasured). The fixture
    // here: margins 720, so the page-edge origin differs from the
    // filo by exactly 720 - border 829 - 108 = 721, less half the
    // sz-4 pen (errata, law L-HALFPEN, `sonda81.py` page row: a sz-12
    // float draws at 829 - 108 - 15), the stroke spanning
    // [716 - 5, 716 + 3000 + 5].
    let dir = TempDir::new("float-top-page-origin");
    let body = format!(
        "{}{}",
        table_raw(
            r#"<w:tblpPr w:vertAnchor="page" w:horzAnchor="page" w:tblpX="829" w:tblpY="3421"/>"#,
            3000
        ),
        para("TAIL")
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        top_left_stroke(&composed),
        (711, 3721, 3421),
        "the page/page float: border at tblpX - cellMar from the page edge, \
         opening at tblpY from the page top"
    );
    // The vocabulary discharge: no honest Table reason.
    if let FallbackDecision::Fallback(reasons) = &composed.decision {
        assert!(
            !reasons.iter().any(|r| r.feature == Feature::Table),
            "no Table reason for the in-vocabulary page float: {reasons:?}"
        );
    }
}

#[test]
fn page_vertical_anchor_reads_the_page_top() {
    // G3 L-PGFLOAT, the vertical half (measured on BOTH the L2-042
    // golden - first rule at 171.35 pt = tblpY 3421 tw + the
    // filetto offset, portrait - and the L4-141 golden - first
    // rule at 83.0 pt = tblpY 1659 tw, landscape): a
    // `vertAnchor="page"` float anchors its opening boundary at
    // `tblpY` from the PAGE TOP, not at the in-flow boundary plus
    // `tblpY` (law TF2's ordinary shape). The X keeps the ordinary
    // margin law when `horzAnchor="margin"` (the L4-141 carrier
    // shape): border = filo + tblpX - cellMar = 720 - 108 here,
    // less half the sz-4 pen (law L-HALFPEN).
    let dir = TempDir::new("float-top-page-vert");
    let body = format!(
        "{}{}",
        table_raw(
            r#"<w:tblpPr w:vertAnchor="page" w:horzAnchor="margin" w:tblpY="1659"/>"#,
            3000
        ),
        para("TAIL")
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        top_left_stroke(&composed),
        (602, 3612, 1659),
        "the page/margin float: the ordinary X law, the opening at tblpY \
         from the page top"
    );
}

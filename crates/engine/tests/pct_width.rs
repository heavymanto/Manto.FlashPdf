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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the percentage table width through the engine
//! pipeline (task T28n, DOCK-ADV series - ratifica differita alla
//! revisione di serie). The laws come from the T28n passo 0 probes
//! (`TMP\t28\t28n-passo0\verbale-passo0.md`, black-box on the golden
//! master), on the tfloating fixture numbers: A4 margins 720 ->
//! filo 10466, text left 720, outer left 612 (tblInd 0 minus the
//! first cell margin 108), cell content at plus 108, every placed
//! origin at plus 2 (the T22g bias), filetti spanning the border
//! halves (bt 10 gives plus/minus 5):
//!
//! - W1 (quantization): LO floors the 50ths value to whole percent
//!   (4929 and 4900 render IDENTICALLY, both 98%; 4875 == 4850);
//! - W2 (width): W = eff% x filo, rounded to the twip;
//! - W3 (columns): the grid scales proportionally - boundary_1 =
//!   round(grid_0 x W / sum), the last column absorbs the rest;
//! - W4 (cells): a pct `w:tcW` is inert under fixed layout - the
//!   grid distributes, no honest reason;
//! - W5 (indent): `tblInd` shifts the left (T28j law), the pct base
//!   stays the FULL filo;
//! - a NESTED pct table keeps the honest `Feature::Table` (the
//!   measured law is top-level only).
//!
//! RED stage: runtime - the parser notes the honest `Feature::Table`
//! for every percentage declaration (tblW and tcW) and the table
//! composes on its declared grid at full width, so every decision
//! and geometry expectation below observes that behavior instead.

mod support;

use docx_model::Feature;
use engine::{Composed, Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles of the tfloating fixture, verbatim.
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

/// A top-level two-column table: the given `w:tblW`, the optional
/// direct `w:tblInd`, grid [4000, 6000], one word per cell.
fn table(tbl_w: &str, ind: Option<i32>, tc0: &str, tc1: &str) -> String {
    let ind = match ind {
        Some(v) => format!(r#"<w:tblInd w:w="{v}" w:type="dxa"/>"#),
        None => String::new(),
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>{ind}"#,
            r#"<w:tblW {tbl_w}/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="6000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW {tc0}/></w:tcPr>{p0}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW {tc1}/></w:tcPr>{p1}</w:tc></w:tr></w:tbl>"#,
        ),
        ind = ind,
        tbl_w = tbl_w,
        tc0 = tc0,
        tc1 = tc1,
        p0 = para("AAAA"),
        p1 = para("BBBB")
    )
}

fn fixture(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: Vec::new(),
            extra_body: body.to_string(),
            styles_xml: Some(styles()),
            numbering_xml: None,
            media: Vec::new(),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The sorted x origins of the first-page text lines (the two cell
/// words) and the first horizontal filetto.
fn line_xs(composed: &Composed) -> Vec<i32> {
    let mut v: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.runs[0].x_tw.get())
        .collect();
    v.sort();
    v
}

fn first_horizontal(composed: &Composed) -> (i32, i32) {
    composed.document.pages[0]
        .tables
        .iter()
        .flat_map(|table| &table.horizontals)
        .map(|stroke| (stroke.x0_tw.get(), stroke.x1_tw.get()))
        .min_by_key(|(x0, _)| *x0)
        .expect("the table draws its filetti")
}

#[test]
fn a_top_level_pct_table_scales_the_grid_to_the_filo() {
    // Laws W2/W3 at 100%: W = 10466, boundary_1 = round(4000 x
    // 10466 / 10000) = 4186. The table's border edge sits at 612
    // (tblInd 0 - first margin 108): AAAA at 612 + 108 + 2 = 722,
    // BBBB at 612 + 4186 + 108 + 2 = 4908, the filetto spans
    // 607..11083 (612 + 10466 + 5).
    let dir = TempDir::new("pct-full");
    let body = table(
        r#"w:w="5000" w:type="pct""#,
        None,
        r#"w:w="4000" w:type="dxa""#,
        r#"w:w="6000" w:type="dxa""#,
    );
    let composed = fixture(&dir, &body);
    assert_eq!(line_xs(&composed), vec![722, 4908], "the scaled columns");
    assert_eq!(
        first_horizontal(&composed),
        (607, 11083),
        "the filo-wide table"
    );
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a top-level pct tblW converts: {:?}",
        composed.decision
    );
}

#[test]
fn a_pct_over_one_hundred_caps_at_the_filo() {
    // C3c (G3, law L-PCTCAP, L3-072): a tblW in pct ABOVE 100%
    // does not grow the table past the text column - the width
    // CAPS at the filo (the probe `TMP\g3\c3c_l3072_probe.py`:
    // a half-width grid at 105% and a full-width grid at 105%
    // both land at the filo; 50% scales normally). L3-072's
    // supplementary table declares 5273 pct (105.46%) over a
    // grid that already sums to the filo - LibreOffice renders
    // the grid at face value, our uncapped scaling drifted every
    // column by +5.4% (the +1.7 pt/col of the header offset).
    let dir = TempDir::new("pct-105-cap");
    let body = table(
        r#"w:w="5273" w:type="pct""#,
        None,
        r#"w:w="4000" w:type="dxa""#,
        r#"w:w="6000" w:type="dxa""#,
    );
    let composed = fixture(&dir, &body);
    // The 105.46% table renders EXACTLY like the 100% one: the
    // columns, the words and the filetto (the cap).
    assert_eq!(
        line_xs(&composed),
        vec![722, 4908],
        "the over-100 pct caps at the filo (L3-072): {:?}",
        line_xs(&composed)
    );
    assert_eq!(
        first_horizontal(&composed),
        (607, 11083),
        "the table never passes the filo"
    );
}

#[test]
fn the_pct_floors_to_whole_percent() {
    // W1: 4929 and 4900 both floor to 98% - W = round(98 x 10466 /
    // 100) = 10257, boundary_1 = round(4000 x 10257 / 10000) = 4103:
    // AAAA at 722, BBBB at 612 + 4103 + 110 = 4825, the filetto
    // ends at 612 + 10257 + 5 = 10874. The two declarations render
    // identically.
    let mut seen = Vec::new();
    for raw in ["4929", "4900"] {
        let dir = TempDir::new(&format!("pct-{raw}"));
        let body = table(
            &format!(r#"w:w="{raw}" w:type="pct""#),
            None,
            r#"w:w="4000" w:type="dxa""#,
            r#"w:w="6000" w:type="dxa""#,
        );
        let composed = fixture(&dir, &body);
        assert_eq!(
            line_xs(&composed),
            vec![722, 4825],
            "pct {raw}: the 98% columns"
        );
        assert_eq!(
            first_horizontal(&composed),
            (607, 10874),
            "pct {raw}: the 98% width"
        );
        seen.push(composed.decision);
    }
    assert_eq!(
        seen[0],
        FallbackDecision::Convert,
        "the quantized pct converts: {:?}",
        seen[0]
    );
}

#[test]
fn a_pct_tcw_is_inert_under_fixed_layout() {
    // W4: a dxa tblW with pct cell widths - the grid distributes
    // ([4000, 6000] verbatim: boundary_1 = 4000), the pct tcW never
    // moves a column and never stands as a reason.
    let dir = TempDir::new("pct-tcw");
    let body = table(
        r#"w:w="10000" w:type="dxa""#,
        None,
        r#"w:w="2500" w:type="pct""#,
        r#"w:w="2500" w:type="pct""#,
    );
    let composed = fixture(&dir, &body);
    assert_eq!(line_xs(&composed), vec![722, 4722], "the grid columns");
    assert_eq!(first_horizontal(&composed), (607, 10617), "the dxa width");
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a pct tcW is inert: {:?}",
        composed.decision
    );
}

#[test]
fn tblind_shifts_a_pct_table_without_shrinking_its_base() {
    // W5 (the DDS1 geometry, pct 98% + tblInd 150): the border edge
    // moves to 720 + 150 - 108 = 762, the width stays 98% of the
    // FULL filo (10257): AAAA at 762 + 110 = 872, BBBB at 762 +
    // 4103 + 110 = 4975, the filetto ends at 762 + 10257 + 5 = 11024.
    // (Fixture correction: the first draft expected 4875 - an
    // arithmetic slip, 762 + 4103 is 4865, plus 110 is 4975.)
    let dir = TempDir::new("pct-ind");
    let body = table(
        r#"w:w="4900" w:type="pct""#,
        Some(150),
        r#"w:w="4000" w:type="dxa""#,
        r#"w:w="6000" w:type="dxa""#,
    );
    let composed = fixture(&dir, &body);
    assert_eq!(
        line_xs(&composed),
        vec![872, 4975],
        "the shifted 98% columns"
    );
    assert_eq!(
        first_horizontal(&composed),
        (757, 11024),
        "the shifted width"
    );
    assert_eq!(composed.decision, FallbackDecision::Convert);
}

#[test]
fn a_nested_pct_table_keeps_the_honest_reason() {
    // The measured law is TOP-LEVEL only: a pct width on a table
    // nested in a cell keeps the honest `Feature::Table` (the
    // nested table composes on its declared grid). This pin
    // survives the T28n change.
    let dir = TempDir::new("pct-nested");
    let nested = table(
        r#"w:w="2500" w:type="pct""#,
        None,
        r#"w:w="4000" w:type="dxa""#,
        r#"w:w="6000" w:type="dxa""#,
    );
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Grigliatabella"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="8000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="8000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        nested
    );
    let composed = fixture(&dir, &body);
    let FallbackDecision::Fallback(reasons) = &composed.decision else {
        panic!("a nested pct tblw stays honest: {:?}", composed.decision);
    };
    assert!(
        reasons.iter().any(|r| r.feature == Feature::Table),
        "the Table reason: {reasons:?}"
    );
}

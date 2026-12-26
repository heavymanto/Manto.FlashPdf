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
// You should have received a copy of the GNU General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the floating table's exit ink (task T28s-ter, law
//! L-INK - DOCK-ADV series, ratifica differita alla revisione di
//! serie). The law comes from the T28s-ter passo 0 probes
//! (`TMP\t28\t28s-ter\`: the REN3/DDS1/ATT2 outer-exit fixtures and
//! the stroke maps):
//!
//! - the exit of a table whose last row hosts floats anchors at the
//!   LOWEST INK. When the empty trailing paragraph of a host cell
//!   PUSHES below the float (T28o law O1: no beside lane - the
//!   acts' `rightFromText` 180 makes it negative), the departing
//!   line is that trailing mark line, and the float's band reaches
//!   the exit only through the FOOTPRINT the mark anchors at;
//! - the footprint of a FLOATING table therefore reads the float's
//!   own effective bottom band - the LAST ROW's band
//!   (`rows[last].border_bottom_tw`, the 2b aggregate: the table
//!   side max the cells' direct `w:tcBorders` bottoms) - not the
//!   table-level band. Measured: REN3 and ATT2 (the lowest float
//!   carries sz-4 cell filets, table borders `none`) sit 10 tw
//!   short; DDS1 (the lowest float is the filet-less one) is
//!   already exact - the max is per float, NEVER additive (the
//!   blanket reading of T28s-bis added the higher float's band in
//!   DDS1 too and regressed p1 by 0.058);
//! - when the trailing paragraph COLLAPSES (O1: positive lane) the
//!   departing line falls inside the float and the 2b exit pile
//!   already carries the same band - that path is pinned here
//!   unchanged.
//!
//! Fixture arithmetic (the probe face): ascent 176 / descent 44,
//! text top 720, host content top 720, tblpY 53 -> float boundary
//! 773; F0 = 949, F1 = 1226, content bottom 1327 (descent 44 +
//! cellMar 57); the filet band is 10 (sz 4) or 20 (sz 8); the
//! pushed mark line anchors at footprint + 176; the exit step of
//! the AFTER paragraph reads the mark line's rhythm (44 + 176 +
//! extra 33) with pile 0 and no row margin.
//!
//! RE-PIN (LARGE, law L-TBLEXIT, 6 Dec 2026): the four trailing
//! marks moved +200 - the departing float cells' LAST paragraph
//! carries its w:spacing w:after (docDefaults 200 in these
//! fixtures) BELOW the table now, the exit reserving it. Measured
//! on LO: the term lives under floating tables too (the float
//! probe f2/f3: -24.93 -> -44.93 with cells after 0/400). The old
//! pins encoded our pre-law behavior - the real acts' cells carry
//! after=0 (TableParagraph style), so the law was invisible there
//! and the fixtures' after=200 was never exercised against LO.
//!
//! ERRATA (T31i-c-1, law L-CELL-AFTER): the docDefaults carry
//! `w:after="200"` and the fixture's float rows now count their
//! cell paragraphs' trailing after in the row height (the twin of
//! the T28s-bis L-BEFORE 2 law, measured on the real 2608.30231v1
//! transition table) - every nested row grows by 200, so F1 sits
//! at 1426 (not 1226) and the marks and exits shift by the same
//! 200. The L-INK laws above are UNCHANGED (the band, the max,
//! the pile read the same way - only the row arithmetic under
//! them moved). The real acts confirm the new geometry: REN3
//! 0.9624 -> 0.9627, ATT2 and DDS1 identical, no regressions.
//!
//! RE-PIN (C3c, law L-LINEXIT-CELL, 7 Dec 2026): the docDefaults
//! also carry `w:line="276" w:lineRule="auto"` and the fixture's
//! cell rows now count their LAST paragraph's line-rule extra
//! below the last line's descent (the same seat as the after) -
//! every COMPLETED cell row grows by `trunc(0.15 * 220)` = 33
//! and everything below shifts by the cumulative multiples (the
//! first float line 1426 -> 1459, the two-row marks +66, the
//! three-row low float +99). Measured against LibreOffice: the
//! 2x2 hermetic probe at 240/276/360/480 matches at the tenth
//! (13.8 / 15.9 / 20.7 / 27.6 pt), so this is the fixture's own
//! true geometry - the old pins encoded our pre-law behavior.
//! The real acts' cells resolve to `exact 206` (extra 0) and the
//! corpus to `auto 240` single (byte-immune by census); the L-INK
//! laws are again UNCHANGED - only the row arithmetic moved.

//! RE-PIN (G3, law L-CELL-EXIT-LEAD, 8 Dec 2026,
//! `TMP\g3\diag-c2\verbale.md` section 2.5): the fixture's cells
//! resolve docDefaults `auto 276` and the table's LAST row now
//! carries the reduced trailing lead `(N - 240)/20` pt = 36 tw
//! (was the full extra 33 -> every nested last row's footprint and
//! the pushed mark below it grow by 3), while the outer table exit
//! DROPS the departing paragraph's auto extra (-33: net -30 where
//! the departing line is the pushed mark, exact -33 in the
//! collapsed path - the departing line there is the float's own
//! last line, whose baseline never moves). Measured at 480 on the
//! L2-047 bisection (the supplementary-tables cluster); the 276
//! reading is the law's formula, unmeasured at this value. The
//! L-INK laws are AGAIN unchanged - only the row arithmetic under
//! them moved; the real acts' cells resolve `exact 206` (extra 0,
//! lead 0 - immune by census).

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
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn para(text: &str) -> String {
    if text.is_empty() {
        return "<w:p/>".to_string();
    }
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text
    )
}

/// A floating nested table with `none` table borders (table-level
/// band 0): `rows` rows of one 3800-wide column with cellMar bottom
/// 57, direct sz-4 (or sz-8) `tcBorders` bottoms on the LAST row
/// when `filet_sz` is set, `rightFromText` 180 when `push` (the
/// acts' lane-negative shape).
fn floating_nested(rows: usize, filet_sz: Option<&str>, push: bool) -> String {
    let mut body = String::new();
    for r in 0..rows {
        let tcb = match (filet_sz, r + 1 == rows) {
            (Some(sz), true) => format!(
                r#"<w:tcBorders><w:bottom w:val="single" w:sz="{sz}" w:space="0" w:color="auto"/></w:tcBorders>"#
            ),
            _ => String::new(),
        };
        body.push_str(&format!(
            concat!(
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="3800" w:type="dxa"/>{}"#,
                r#"<w:tcMar><w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>"#,
                r#"<w:bottom w:w="57" w:type="dxa"/><w:right w:w="108" w:type="dxa"/></w:tcMar>"#,
                r#"</w:tcPr>{}</w:tc></w:tr>"#,
            ),
            tcb,
            para(&format!("F{r}"))
        ));
    }
    let from_text = if push {
        r#" w:leftFromText="180" w:rightFromText="180""#
    } else {
        ""
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblpPr w:vertAnchor="text" w:horzAnchor="margin"{from_text} w:tblpY="53"/>"#,
            r#"<w:tblW w:w="3800" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3800"/></w:tblGrid>{body}</w:tbl>"#,
        ),
        from_text = from_text,
        body = body,
    )
}

/// The outer table with `none` borders and one row of two cells:
/// cell 0 hosts the float plus an empty trailing paragraph, cell 1
/// carries CTRL.
fn outer2(float: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="8000" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl>"#,
        ),
        float,
        para(""),
        para("CTRL")
    )
}

fn fixture(dir: &TempDir, body: &str) -> engine::Composed {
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

/// Every text-line baseline of the first page, sorted.
fn baselines(composed: &engine::Composed) -> Vec<i32> {
    let mut v: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect();
    v.sort();
    v
}

#[test]
fn pushed_trailing_mark_anchors_below_the_float_ink() {
    // The acts' shape (REN3/ATT2): no beside lane (rightFromText
    // 180 over a 3800 float in a 4000 cell), the empty trailing
    // paragraph pushes below the footprint and its mark line is the
    // departing line. The footprint carries the float's LAST-ROW
    // band (10): the mark anchors at 1327 + 10 + 176 = 1513 and
    // AFTER reads 1513 + 44 + 176 + 33 = 1766 - not the
    // table-level footprint (1503 -> 1756).
    let dir = TempDir::new("floatink-push4");
    let composed = fixture(
        &dir,
        &format!(
            "{}{}",
            outer2(&floating_nested(2, Some("4"), true)),
            para("AFTER")
        ),
    );
    // RE-PIN (G3, law L-EXIT-bis, 9 Dec 2026: the trailing lead
    // scales on the document-default single - trunc(36/240*253)
    // = 37 at this fixture's 11 pt default, was the flat 36 - and
    // the table exit carries it: the footprint marks gain 1 tw, the
    // AFTER exits gain the lead (37/38 tw).)
    // RE-PIN (G3, law L-EMPTYCELL-BOX, 9 Dec 2026): the pushed trailing
    // mark resolves the docDefaults `auto 276` and now reads the
    // FULL proportional box 220 + trunc(36 x 253 / 240) = 257 (the
    // multiple's share is the standard line's, `sonda271.py`) with the
    // exact-box split - the mark anchors at footprint + 206 (the
    // box ascent, was the ink 176: +26) and its Exact rule carries
    // NO exit lead, so the AFTER exit reads the mark's box descent
    // 51 + the natural + the after 200 (was D 44 + lead 37: net
    // -4). The L-INK laws (the band 10, the max, the pile) are
    // UNCHANGED - only the row arithmetic under them moved, the
    // same shape as the four re-pins above. The real acts' trailing
    // marks resolve `exact 206` (no auto rule, no transform -
    // immune); the mark's anchor split is unmeasurable in LO (no
    // ink), the box HEIGHT is the measured law.
    // RE-PIN (G3, law L-TBLROW-STACK, 11 Dec 2026,
    // `TMP\g3\wt-tblrow\`): the float's interior `auto 276` rows
    // now read the S lead trunc(36/240*253) = 37 instead of the
    // cell extra 33 (+4 per row) - the same document-default term
    // the exit already carries.
    assert_eq!(
        baselines(&composed),
        vec![896, 949, 1463, 2017, 2444],
        "the pushed mark anchors below the float's ink: {:?}",
        baselines(&composed)
    );
}

#[test]
fn the_float_ink_band_scales_with_the_width() {
    // sz 8 -> band 20: the mark anchors at 1327 + 20 + 176 = 1523
    // and AFTER reads 1523 + 253 = 1776.
    let dir = TempDir::new("floatink-push8");
    let composed = fixture(
        &dir,
        &format!(
            "{}{}",
            outer2(&floating_nested(2, Some("8"), true)),
            para("AFTER")
        ),
    );
    // RE-PIN (G3, law L-EXIT-bis, 9 Dec 2026: the trailing lead
    // scales on the document-default single - trunc(36/240*253)
    // = 37 at this fixture's 11 pt default, was the flat 36 - and
    // the table exit carries it: the footprint marks gain 1 tw, the
    // AFTER exits gain the lead (37/38 tw).)
    // RE-PIN (G3, law L-EMPTYCELL-BOX, 9 Dec 2026): the mark line
    // becomes the auto-276 box (anchor +202, descent 51, no lead) -
    // the same +26/-4 shift as the sz-4 pin above.
    // RE-PIN (G3, law L-TBLROW-STACK, 11 Dec 2026): the interior
    // auto-276 rows read the S lead 37 (was the cell extra 33): +4
    // per row. ERRATA (the merge follow-up, 11 Dec 2026): the first
    // re-pin of this test updated only the float's own line (1459 ->
    // 1463) and left the pushed mark and AFTER at their pre-law
    // values (2019/2446) - a pin typo, invisible to the lot's gate
    // run; the measured value of the law on the delivered tree AND on
    // the merged tree (the L-OPENSYMBOL-MARKERFALLBACK merge, no
    // numbering in this fixture - the marker path never runs here)
    // is the SAME [.., 2023, 2450]: the +4 S lead on the float's
    // completed rows grows its footprint and everything below (the
    // pushed mark and the AFTER exit) follows by the same 4.
    assert_eq!(
        baselines(&composed),
        vec![896, 949, 1463, 2027, 2454],
        "the ink band scales with the filet width: {:?}",
        baselines(&composed)
    );
}

#[test]
fn the_lower_filetless_float_wins_the_max() {
    // The DDS1 discriminator: the lowest float is the FILET-LESS
    // one, so the higher float's band never reaches the exit. Two
    // floats - cell 0: 2 rows WITH sz-4 filets; cell 2: 3 rows with
    // no filets - each with its pushed trailing mark. The deepest
    // departing line is cell 2's mark (1604 + 176 = 1780) and AFTER
    // reads 1780 + 253 = 2033: NOT 2043 (the additive reading the
    // T28s-bis blanket attempt measured as the DDS1 p1 regression).
    let dir = TempDir::new("floatink-max");
    let f_high = floating_nested(2, Some("4"), true);
    let f_low = floating_nested(3, None, true);
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="9000" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblBorders>"#,
            r#"<w:top w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:left w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:bottom w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:right w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideH w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"<w:insideV w:val="none" w:sz="0" w:space="0" w:color="auto"/>"#,
            r#"</w:tblBorders></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{}{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{}</w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{}{}</w:tc></w:tr></w:tbl>"#,
        ),
        f_high,
        para(""),
        para("CTRL"),
        f_low,
        para(""),
    );
    let composed = fixture(&dir, &format!("{body}{}", para("AFTER")));
    // RE-PIN (G3, law L-EXIT-bis, 9 Dec 2026: the trailing lead
    // scales on the document-default single - trunc(36/240*253)
    // = 37 at this fixture's 11 pt default, was the flat 36 - and
    // the table exit carries it: the footprint marks gain 1 tw, the
    // AFTER exits gain the lead (37/38 tw).)
    // RE-PIN (G3, law L-EMPTYCELL-BOX, 9 Dec 2026): both pushed
    // marks become the auto-276 box (anchor +202, no lead - the
    // +26/-4 shift of the pins above); the MAX law itself is the
    // unchanged discriminator (the higher float's band still never
    // reaches the exit).
    // RE-PIN (G3, law L-TBLROW-STACK, 11 Dec 2026): the interior
    // auto-276 rows read the S lead 37 (was the cell extra 33): +4
    // per row.
    assert_eq!(
        baselines(&composed),
        vec![896, 949, 949, 1463, 1463, 1977, 2017, 2521, 2948],
        "the lowest ink wins: the higher float's band is inert: {:?}",
        baselines(&composed)
    );
}

#[test]
fn collapsed_trailing_keeps_the_pile_path() {
    // Path A pin (O1: positive lane - no rightFromText, lane
    // 4000 - 108 - 3800 = 92): the empty trailing paragraph
    // COLLAPSES, the departing line is the float's own last line
    // and the 2b exit pile already carries the last-row band:
    // AFTER = 1226 + 44 + 176 + 33 + 57 + 10 = 1546.
    let dir = TempDir::new("floatink-collapse");
    let composed = fixture(
        &dir,
        &format!(
            "{}{}",
            outer2(&floating_nested(2, Some("4"), false)),
            para("AFTER")
        ),
    );
    // RE-PIN (G3, law L-EXIT-bis, 9 Dec 2026: the trailing lead
    // scales on the document-default single - trunc(36/240*253)
    // = 37 at this fixture's 11 pt default, was the flat 36 - and
    // the table exit carries it: the footprint marks gain 1 tw, the
    // AFTER exits gain the lead (37/38 tw).)
    // RE-PIN (G3, law L-TBLROW-STACK, 11 Dec 2026): the float's
    // interior auto-276 row reads the S lead 37 (was 33): +4.
    assert_eq!(
        baselines(&composed),
        vec![896, 949, 1463, 1987],
        "the collapsed path reads the band through the pile: {:?}",
        baselines(&composed)
    );
}

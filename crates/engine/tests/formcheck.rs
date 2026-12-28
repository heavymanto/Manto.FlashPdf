// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
// only, as published by the Free Software Foundation. See the GNU
// Affero General Public License for more details. You should have
// received a copy of the GNU Affero General Public License along with
// this program. If not, see <https://www.gnu.org/licenses/>.

//! L1 tests of the checkbox square (G3, law L-FORMCHECK,
//! `TMP\g3\formcheck\verbale.md`): a legacy `w:checkBox` field composes
//! as an unbreakable inline atom of width lineHeight (hhea asc+gap+desc
//! of the control font - the run that closes the field, sonda 3), the
//! square inset 25 tw inside that box on every side, and the atom
//! contributes the control font's own R-02 metrics (the line never
//! moves when host = control, the real carriers). The numbers below are
//! the law on the probe face (1000 upem, hhea 800/-200/0, 11 pt):
//!
//! - lineHeight = 11 pt = 220 tw -> the pen advances 220 tw past the
//!   checkbox (W);
//! - side = W - 50 = 170 tw, inset 25 tw: x = pen + 25;
//! - top above the baseline = round(ascent x 20) - 25 = 176 - 25 = 151;
//! - baseline 896, line origin 722 (A4, 720 margins, +2 bias): "AB"
//!   ends at pen 220 -> the square at x 967, the run after the field
//!   at 722 + 220 + 220 = 1162.
//!
//! RED stage: today the field reports `Feature::Field` and renders
//! nothing - no square, no pen advance.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use mantoconvert_units::Twips;
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The corpus styles: docDefaults Probe 11 pt, after 0 (single).
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One probe run at 11 pt.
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

/// One full checkbox field whose every run resolves Probe 11 pt (the
/// control font - the `end` run owns it).
fn checkbox_field(default: &str) -> String {
    format!(
        concat!(
            r#"<w:r><w:rPr>{RPR}</w:rPr>"#,
            r#"<w:fldChar w:fldCharType="begin"><w:ffData>"#,
            r#"<w:name w:val="Check1"/><w:enabled/>"#,
            r#"<w:calcOnExit w:val="0"/>"#,
            r#"<w:checkBox><w:sizeAuto/><w:default w:val="{default}"/></w:checkBox>"#,
            r#"</w:ffData></w:fldChar></w:r>"#,
            r#"<w:r><w:rPr>{RPR}</w:rPr>"#,
            r#"<w:instrText xml:space="preserve"> FORMCHECKBOX </w:instrText></w:r>"#,
            r#"<w:r><w:rPr>{RPR}</w:rPr></w:r>"#,
            r#"<w:r><w:rPr>{RPR}</w:rPr><w:fldChar w:fldCharType="end"/></w:r>"#,
        ),
        RPR =
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/><w:szCs w:val="22"/>"#,
        default = default,
    )
}

/// Composes a document whose single body paragraph is `body`.
fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write(
        "Probe.ttf",
        &ttf(&FaceSpec::probe().with_glyph('\u{a0}', 250)),
    );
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

#[test]
fn checkbox_composes_the_square_and_advances_the_pen() {
    // AB [checkbox] CD on one line: the square sits in the atom's box
    // (inset 25 tw of the 220-tw box, side 170, top 151 above the
    // baseline 896) and the "CD" run starts 220 tw past "AB"'s end
    // (the pen advanced W), at 722 + 220 + 220 = 1162.
    let dir = TempDir::new("formcheck-square");
    let body = format!(
        r#"<w:p>{}{}{}</w:p>"#,
        run("AB"),
        checkbox_field("0"),
        run("CD")
    );
    let composed = compose(&dir, &body);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the checkbox is modeled, no reason: {composed:?}"
    );
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.checkboxes.len(), 1, "one square on the line");
    let checkbox = &line.checkboxes[0];
    assert_eq!(checkbox.x_tw, Twips::new(967), "pen 942 + inset 25");
    assert_eq!(checkbox.side_tw, Twips::new(170), "W 220 - 50");
    assert_eq!(checkbox.top_tw, Twips::new(151), "ascent 176 - 25");
    assert!(!checkbox.checked, "default val=0");
    // The pen: "AB" at 722, the zero-ink atom advances 220, "CD" at
    // 1162 - the text after the field flows past the square (the
    // golden's 13.77 pt advance).
    assert_eq!(line.runs.len(), 2, "the atom itself never places");
    assert_eq!(line.runs[0].x_tw, Twips::new(722));
    assert_eq!(line.runs[1].x_tw, Twips::new(1162));
    assert_eq!(line.runs[1].glyphs.len(), 2, "CD shaped");
}

#[test]
fn checkbox_checked_flag_and_the_no_field_pin() {
    // default val=1 rides the square as the checked flag; the pin: the
    // same paragraph WITHOUT the field never moves - "CD" starts right
    // after "AB" (942) and no square exists.
    let dir = TempDir::new("formcheck-pin");
    let body = format!(
        r#"<w:p>{}{}{}</w:p>"#,
        run("AB"),
        checkbox_field("1"),
        run("CD")
    );
    let composed = compose(&dir, &body);
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.checkboxes.len(), 1);
    assert!(line.checkboxes[0].checked, "default val=1 is checked");

    let dir = TempDir::new("formcheck-nofield");
    let plain = format!(r#"<w:p>{}{}</w:p>"#, run("AB"), run("CD"));
    let composed = compose(&dir, &plain);
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the plain fixture never falls back"
    );
    let line = &composed.document.pages[0].lines[0];
    assert!(line.checkboxes.is_empty(), "no field, no square");
    // L-RUNMERGE (R-03): equal runs are one text, so CD follows AB with
    // no gap: the pen before it is the 942 of the two-run placement.
    assert_eq!(line.runs.len(), 1, "AB and CD are one text");
    assert_eq!(line.runs[0].x_tw, Twips::new(722));
    assert_eq!(line.runs[0].glyphs.len(), 4, "ABCD shaped");
    let before: f64 = line.runs[0].glyphs[..2].iter().map(|g| g.advance_pt).sum();
    assert_eq!(before, 11.0, "CD right after AB");
}

/// One table cell holding the paragraph (the L5-209 matrix shape: the
/// checkbox flows mid-text inside a cell).
fn cell_with(inner: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="9000" w:type="dxa"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/></w:tcPr>"#,
            r#"{}</w:tc></w:tr></w:tbl>"#,
        ),
        inner
    )
}

#[test]
fn checkbox_in_a_cell_survives_the_graft_merge() {
    // The cell's mirrored graft law joins the segment a hard line
    // break opens onto the previous line when it fits (T29c mirrored)
    // - the merged line must keep the checkbox marks of the joined
    // segment, their glyph indices rebased (the L5-209 matrix lost
    // 25 of 108 squares before the rebase: its mega-cell paragraphs
    // all carry `w:br` before their checkbox lists).
    let dir = TempDir::new("formcheck-cellmerge");
    let para = format!(
        concat!(r#"<w:p>{}"#, r#"<w:r><w:br/></w:r>"#, r#"{}{}{}</w:p>"#,),
        run("HDR "),
        run("SO4 "),
        checkbox_field("0"),
        run(" FE "),
    );
    let composed = compose(&dir, &cell_with(&para));
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the cell fixture never falls back: {composed:?}"
    );
    let lines: Vec<_> = composed
        .document
        .pages
        .iter()
        .flat_map(|page| page.lines.iter())
        .collect();
    let total: usize = lines.iter().map(|line| line.checkboxes.len()).sum();
    assert_eq!(total, 1, "the merged cell line keeps the square");
    let line = lines
        .iter()
        .find(|line| !line.checkboxes.is_empty())
        .expect("the checkbox line");
    let mark = &line.checkboxes[0];
    // The mark's geometry is the law's (side 170, top 151 above the
    // baseline, unchecked), whatever line the merge landed it on.
    assert_eq!(mark.side_tw, Twips::new(170));
    assert_eq!(mark.top_tw, Twips::new(151));
    assert!(!mark.checked);
}

#[test]
fn a_checkbox_after_a_tab_keeps_its_square() {
    // L-TABCHECK (R-31): AB [tab] [checkbox] CD [tab] [checkbox] EF -
    // each square sits at its stop plus the inset 25 (L4-079, L4-087).
    let dir = TempDir::new("formcheck-tab");
    let tab = r#"<w:r><w:tab/></w:r>"#;
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="4000"/>"#,
            r#"<w:tab w:val="left" w:pos="6000"/></w:tabs></w:pPr>{}{}{}{}{}{}{}</w:p>"#
        ),
        run("AB"),
        tab,
        checkbox_field("0"),
        run("CD"),
        tab,
        checkbox_field("1"),
        run("EF")
    );
    let composed = compose(&dir, &body);
    let line = &composed.document.pages[0].lines[0];
    let squares: Vec<(i32, bool)> = line
        .checkboxes
        .iter()
        .map(|mark| (mark.x_tw.get(), mark.checked))
        .collect();
    assert_eq!(squares, [(4745, false), (6745, true)]);
    let last = line.runs.last().expect("the last run");
    assert_eq!(last.x_tw, Twips::new(6940), "EF follows the square");
}

#[test]
fn a_checkbox_on_the_wrapped_line_of_a_tab_keeps_its_square() {
    // The text after the tab wraps: the square follows it to the next
    // line.
    let dir = TempDir::new("formcheck-tabwrap");
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:tabs><w:tab w:val="left" w:pos="4000"/></w:tabs></w:pPr>"#,
            r#"{}<w:r><w:tab/></w:r>{}{}</w:p>"#
        ),
        run("AB"),
        run(&"ABCDEF ".repeat(12)),
        checkbox_field("0"),
    );
    let composed = compose(&dir, &body);
    let squares: Vec<usize> = composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.checkboxes.len())
        .collect();
    assert!(squares.len() > 1, "the text wraps: {squares:?}");
    assert_eq!(squares.iter().sum::<usize>(), 1, "{squares:?}");
    assert_eq!(squares.last(), Some(&1), "{squares:?}");
}

#[test]
fn a_space_after_a_checkbox_opens_no_line() {
    // `sonda510.py`, L4-103: the square is no blank of the paragraph tail.
    for before in ["", "text"] {
        let dir = TempDir::new("formcheck-tail");
        let body = format!(
            r#"<w:p>{}{}<w:r><w:t xml:space="preserve"> </w:t></w:r></w:p><w:p>{}</w:p>"#,
            if before.is_empty() {
                String::new()
            } else {
                run(before)
            },
            checkbox_field("0"),
            run("end")
        );
        assert_eq!(
            compose(&dir, &body).document.pages[0].lines.len(),
            2,
            "{before:?}"
        );
    }
}

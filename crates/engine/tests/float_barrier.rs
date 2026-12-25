// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-FLOATBARRIER: a floating table that leaves no room beside itself
//! stops every line that would touch it, the empty paragraphs included:
//! the lines that fit above it stay there, the first one that does not
//! restarts below. LibreOffice probe `TMP\confronto\sonde\sonda22.py`;
//! carriers L4-111, L2-020.
//!
//! The text area is 9906 tw wide, every line and every row 400 tw high.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("float-barrier");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles).with_sectpr(concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
    ));
    spec.settings_xml = Some(format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting w:name="compatibilityMode" "#,
            r#"w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#
        ),
        support::W_NS
    ));
    spec.extra_body = body.to_string();
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes")
}

fn par(ppr: &str, run: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/>"#,
            r#"{}</w:pPr><w:r>{}</w:r></w:p>"#
        ),
        ppr, run
    )
}

fn float(width: i32, y: i32, rows: usize) -> String {
    let row = format!(
        concat!(
            r#"<w:tr><w:trPr><w:trHeight w:val="400" w:hRule="exact"/></w:trPr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="{}" w:type="dxa"/></w:tcPr><w:p/></w:tc></w:tr>"#
        ),
        width
    );
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblpPr w:leftFromText="180" w:rightFromText="180" "#,
            r#"w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="{}"/><w:tblW w:w="{}" w:type="dxa"/>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid>{}</w:tbl>"#
        ),
        y,
        width,
        width,
        row.repeat(rows)
    )
}

/// The rows of the text lines, counted from the line before the table.
fn rows(table: String, rest: &str) -> Vec<i32> {
    let top = par("", "<w:t>top</w:t>");
    let composed = compose(&format!("{top}{table}{rest}"));
    let lines: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .collect();
    lines[1..].iter().map(|y| y - lines[0]).collect()
}

fn text(empties: usize) -> String {
    let word = par("", "<w:t>word</w:t>");
    par("", "").repeat(empties) + &word + &word
}

#[test]
fn the_empty_paragraphs_go_below_the_table() {
    for empties in 0..4 {
        let first = 2801 + 400 * empties as i32;
        assert_eq!(
            rows(float(9906, 1, 6), &text(empties)),
            [first, first + 400]
        );
    }
}

#[test]
fn the_lines_that_fit_above_the_table_stay_there() {
    assert_eq!(rows(float(9906, 900, 6), &text(0)), [400, 800]);
    assert_eq!(rows(float(9906, 900, 6), &text(1)), [800, 3700]);
    assert_eq!(rows(float(9906, 900, 6), &text(2)), [3700, 4100]);
    assert_eq!(rows(float(9906, 900, 6), &text(3)), [4100, 4500]);
}

#[test]
fn a_line_that_just_fits_stays_above() {
    assert_eq!(rows(float(9906, 400, 6), &text(0)), [400, 3200]);
    assert_eq!(rows(float(9906, 390, 6), &text(0)), [3190, 3590]);
}

#[test]
fn one_paragraph_splits_around_the_table() {
    let split = par("", "<w:t>word</w:t><w:br/><w:t>word</w:t>");
    assert_eq!(rows(float(9906, 400, 6), &split), [400, 3200]);
}

#[test]
fn beside_a_narrow_table_the_empty_paragraphs_keep_their_place() {
    // The letter 013749590: room beside the table.
    let first = rows(float(8000, 1, 6), &text(2))[0];
    assert!(first <= 2801, "{first}");
}

#[test]
fn a_line_already_below_the_table_keeps_the_spacing_above_it() {
    // Law L-FLOATGAP (L2-053): six empty paragraphs end 1 twip above the
    // bottom of the table, the spacing after the last one carries the text
    // below it. The bottom of the table must not swallow that spacing.
    let empty = par("", "");
    let spaced = empty.replace(r#"w:after="0""#, r#"w:after="200""#);
    let word = par("", "<w:t>word</w:t>");
    assert_eq!(
        rows(float(8000, 1, 6), &(empty.repeat(5) + &spaced + &word)),
        [3000]
    );
    // The same for a table that follows (L5-173): its row starts 200 below
    // the last empty paragraph, not at the bottom of the float.
    let table = |after: &str| {
        let empties = empty.repeat(5) + &empty.replace(r#"w:after="0""#, after);
        let next = float(9906, 0, 1).replace("<w:p/>", &word);
        let start = next.find("<w:tblpPr").expect("the float has a position");
        let end = start + next[start..].find("/>").expect("the element closes") + 2;
        rows(
            float(8000, 1, 6),
            &(empties + &next[..start] + &next[end..] + &word),
        )[0]
    };
    assert_eq!(table(r#"w:after="300""#) - table(r#"w:after="200""#), 100);
}

/// How much lower the first line below the table sits with this
/// spacing than with single spacing.
fn lead(line: i32, y: i32, empties: usize) -> i32 {
    let first = |line: i32| {
        let word = par("", "<w:t>word</w:t>").replace(
            r#"w:line="400" w:lineRule="exact""#,
            &format!(r#"w:line="{line}" w:lineRule="auto""#),
        );
        rows(float(9906, y, 6), &(par("", "").repeat(empties) + &word))[0]
    };
    first(line) - first(240)
}

#[test]
fn the_first_line_below_keeps_its_proportional_spacing() {
    let single = lead(480, 1, 0);
    assert!(single > 200, "{single}");
    for (y, empties) in [(1, 0), (500, 1)] {
        assert_eq!(lead(480, y, empties), single);
        assert!((lead(360, y, empties) - single / 2).abs() <= 1);
        assert_eq!(lead(200, y, empties), lead(200, 1, 0));
    }
}

#[test]
fn a_paragraph_pushed_below_keeps_its_spacing_before() {
    let word = |before: i32, after: i32| {
        par("", "<w:t>word</w:t>").replace(
            r#"w:before="0" w:after="0""#,
            &format!(r#"w:before="{before}" w:after="{after}""#),
        )
    };
    // The first word stays above the table, the second is pushed.
    let pushed = |first: String| rows(float(9906, 400, 6), &(first + &word(160, 0)));
    assert_eq!(pushed(word(0, 0)), [400, 3360]);
    // Only what exceeds the spacing after of the line above counts.
    assert_eq!(pushed(word(0, 300)), [400, 3200]);
}

#[test]
fn a_raised_table_sends_the_lines_it_meets_below() {
    // Law L-FLOATUP: the table keeps its place, 21 above the line behind it.
    let one = par("", "<w:t>one</w:t>");
    let two = par("", "<w:t>one</w:t><w:br/><w:t>two</w:t>");
    let raised = |before: &str, y: i32| rows(format!("{before}{}", float(9906, y, 6)), &text(0));
    assert_eq!(raised(&one, -21), [3179, 3579, 3979]);
    assert_eq!(raised(&two, -21), [400, 3579, 3979, 4379]);
    assert_eq!(raised(&two, -500), [3100, 3500, 3900, 4300]);
    assert_eq!(raised(&par("", ""), -21), [3579, 3979]);
}

#[test]
fn a_raised_table_leaves_the_lines_it_only_touches() {
    let two = par("", "<w:t>one</w:t><w:br/><w:t>two</w:t>");
    let table = format!("{two}{}", float(9906, -400, 6));
    assert_eq!(rows(table, &text(0))[..2], [400, 3200]);
}

#[test]
fn a_raised_table_with_room_beside_it_moves_no_line() {
    let one = par("", "<w:t>one</w:t>");
    let table = format!("{one}{}", float(8000, -21, 6));
    assert_eq!(rows(table, &text(0))[0], 400);
}

/// Law L-FLOATWIDE (`TMP\confronto\sonde\sonda83.py`): without
/// `w:horzAnchor` a table that leaves no room beside it is the same
/// float as one anchored to the margin.
#[test]
fn a_wide_table_without_an_anchor_obeys_its_offset() {
    let bare = |y| float(9906, y, 6).replace(r#" w:horzAnchor="margin""#, "");
    assert_eq!(rows(bare(1), &text(0)), [2801, 3201]);
    assert_eq!(rows(bare(92), &text(0)), [2892, 3292]);
    assert_eq!(rows(bare(400), &text(0)), [400, 3200]);
    assert_eq!(rows(bare(900), &text(1)), [800, 3700]);
}

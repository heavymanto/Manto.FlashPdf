// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-FLOATBESIDE: a body table with `w:tblpPr`, `vertAnchor="text"` and no
//! `w:horzAnchor` floats like any other, and the paragraphs behind it run
//! beside it when their first word fits next to it (an empty paragraph
//! needs 300 tw); otherwise they go below. LibreOffice probes
//! `TMP\confronto\sonde\sonda16.py`, `sonda17.py`; carrier L5-183.
//!
//! The text area is 9906 tw wide, every line and every row 400 tw high.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("float-beside");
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

fn float(width: i32, x: i32, rows: usize) -> String {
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
            r#"w:vertAnchor="text" w:tblpX="{}" w:tblpY="1"/><w:tblW w:w="{}" w:type="dxa"/>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="{}"/></w:tblGrid>{}</w:tbl>"#
        ),
        x,
        width,
        width,
        row.repeat(rows)
    )
}

/// The last text line: its x from the margin and its row, counted from
/// the line before the table.
fn last(table: String, rest: &str) -> (i32, i32) {
    let top = par("", "<w:t>top</w:t>");
    let composed = compose(&format!("{top}{table}{rest}"));
    let lines: Vec<_> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| (line.runs[0].x_tw.get() - 1000, line.baseline_tw.get()))
        .collect();
    let (x, y) = *lines.last().expect("the text line");
    (x, (y - lines[0].1 + 200) / 400)
}

const WORD: &str = "<w:t>word</w:t>";

#[test]
fn the_text_runs_beside_the_table() {
    assert_eq!(last(float(8421, 0, 6), &par("", WORD)), (8603, 1));
    let two = par("", WORD) + &par("", WORD);
    assert_eq!(last(float(8421, 0, 6), &two), (8603, 2));
}

#[test]
fn an_empty_paragraph_takes_its_line_beside_the_table() {
    let rest = par("", "") + &par("", WORD);
    assert_eq!(last(float(8421, 0, 6), &rest), (8603, 2));
}

#[test]
fn an_empty_paragraph_needs_300_tw() {
    // The word fits in neither room and goes below: the row tells
    // whether the empty paragraph stood beside the table.
    let rest = par("", "") + &par("", WORD);
    assert_eq!(last(float(9426, 0, 6), &rest), (2, 7));
    assert_eq!(last(float(9430, 0, 6), &rest), (2, 8));
}

#[test]
fn the_left_side_comes_first() {
    assert_eq!(last(float(7000, 1000, 6), &par("", WORD)), (2, 1));
    // The indent leaves the left side too narrow: the right side serves.
    let indented = par(r#"<w:ind w:left="600"/>"#, WORD);
    assert_eq!(last(float(7000, 1000, 6), &indented), (8182, 1));
}

#[test]
fn a_word_that_does_not_fit_goes_below() {
    assert_eq!(last(float(9700, 0, 6), &par("", WORD)), (2, 7));
    let narrow = par(r#"<w:ind w:right="1000"/>"#, WORD);
    assert_eq!(last(float(8421, 0, 6), &narrow), (2, 7));
}

#[test]
fn past_the_table_the_text_returns_to_the_margin() {
    // The offset of 1 tw makes the table reach the seventh line.
    let rest = |empty| par("", "").repeat(empty) + &par("", WORD);
    assert_eq!(last(float(8421, 0, 6), &rest(6)), (8603, 7));
    assert_eq!(last(float(8421, 0, 6), &rest(7)), (2, 8));
}

#[test]
fn a_page_break_beside_the_table_stays_on_its_page() {
    // The table leaves no line below itself on page 1.
    let body = par("", "<w:t>top</w:t>")
        + &float(8421, 0, 36)
        + &par("", r#"<w:br w:type="page"/>"#)
        + &par("", WORD);
    assert_eq!(compose(&body).document.pages.len(), 2);
}

#[test]
fn the_table_does_not_push_a_table_of_the_next_page() {
    let table = float(9700, 0, 1);
    let start = table.find("<w:tblpPr").expect("the float");
    let end = start + table[start..].find("/>").expect("its end") + 2;
    let plain = format!("{}{}", &table[..start], &table[end..]);
    let body = par("", "<w:t>top</w:t>")
        + &float(8421, 0, 20)
        + &par("", r#"<w:br w:type="page"/>"#)
        + &plain
        + &par("", WORD);
    let composed = compose(&body);
    assert_eq!(composed.document.pages.len(), 2);
    let lines = &composed.document.pages[1].lines;
    let word = lines.iter().rfind(|line| !line.runs.is_empty());
    let y = word.expect("the text line").baseline_tw.get();
    assert!(y < 1000 + 4 * 400, "the text follows the table: {y}");
}

/// A paragraph with 400 tw lines that can grow.
fn growing(content: &str) -> String {
    par("", content).replace("exact", "atLeast")
}

const CLEAR: &str = r#"<w:br w:type="textWrapping" w:clear="all"/>"#;

#[test]
fn a_clearing_break_sends_the_next_line_below_the_table() {
    // L-BRCLEAR: the line after the break starts under the table,
    // whichever side the text runs on.
    let text = growing(&format!("{WORD}{CLEAR}{WORD}"));
    assert_eq!(last(float(8421, 0, 6), &text), (2, 7));
    assert_eq!(last(float(3000, 6900, 6), &text), (2, 7));
    // A plain break stays beside it.
    let plain = growing(&format!("{WORD}<w:br/>{WORD}"));
    assert_eq!(last(float(8421, 0, 6), &plain), (8603, 2));
}

#[test]
fn a_paragraph_of_one_clearing_break_ends_below_the_table() {
    let rest = growing(CLEAR) + &par("", WORD);
    assert_eq!(last(float(8421, 0, 6), &rest), (2, 8));
}

#[test]
fn a_clearing_break_without_a_table_is_a_plain_line_break() {
    let text = growing(&format!("{WORD}{CLEAR}{WORD}"));
    assert_eq!(last(String::new(), &text), (2, 2));
}

/// The baseline of the last text line after a paragraph that holds only
/// `content`, with natural lines and a mark of 20 pt.
fn after_empty_lines(table: String, content: &str) -> i32 {
    let natural = |text: String| text.replace(r#" w:line="400" w:lineRule="exact""#, "");
    let holder = natural(format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/>"#,
            r#"<w:rPr><w:sz w:val="40"/></w:rPr></w:pPr>{}</w:p>"#
        ),
        content
    ));
    let composed = compose(&format!(
        "{}{table}{holder}{}",
        natural(par("", "<w:t>top</w:t>")),
        natural(par("", WORD))
    ));
    let lines = &composed.document.pages[0].lines;
    let word = lines.iter().rfind(|line| !line.runs.is_empty());
    word.expect("the text line").baseline_tw.get()
}

#[test]
fn a_bare_break_line_beside_the_table_keeps_its_own_size() {
    // L-SSIM-002 beside a table: the line of the break takes the size of
    // its run, only the line after it the size of the mark.
    let line = "<w:r><w:br/></w:r>";
    assert_eq!(
        after_empty_lines(float(3000, 0, 6), line),
        after_empty_lines(String::new(), line)
    );
}

#[test]
fn a_clearing_break_leaves_the_mark_below_the_table() {
    // L-BRCLEAR: the empty line under the table has the size of the
    // mark, the line of the break the size of the text around it: the
    // size of the break counts for neither.
    let clear = |size: &str| format!("<w:r><w:rPr>{size}</w:rPr>{CLEAR}</w:r>");
    let below = |content: &str| after_empty_lines(float(3000, 0, 6), content);
    // The mark: 20 pt against the 11 pt of the text, a line of 1 em.
    // The table is 2400 high and starts 1 lower.
    let small = below(&clear("")) - 2401;
    let plain = after_empty_lines(String::new(), "");
    assert_eq!(small, plain, "the mark is the only line under the table");
    let big = r#"<w:sz w:val="72"/>"#;
    assert_eq!(below(&clear(big)), below(&clear("")));
    assert_eq!(
        after_empty_lines(String::new(), &clear(big)),
        after_empty_lines(String::new(), &clear(""))
    );
}

/// `float` with `w:horzAnchor="margin"`.
fn margin_float(width: i32, x: i32, rows: usize) -> String {
    float(width, x, rows).replace(
        r#"w:vertAnchor="text""#,
        r#"w:vertAnchor="text" w:horzAnchor="margin""#,
    )
}

#[test]
fn a_clearing_break_works_behind_a_table_of_the_margin() {
    // L-BRCLEAR (`sonda364.py`): the line of the break stands beside the
    // table, the empty one after it below.
    let rest = growing(CLEAR) + &par("", WORD);
    assert_eq!(last(margin_float(8421, 0, 6), &rest), (2, 8));
}

#[test]
fn behind_a_split_table_the_text_starts_at_the_page_top() {
    // L-FLOATCONT (R-21, `sonda357.py`, `sonda364.py`): 36 rows stay on
    // page 1 under the first line, 4 go to page 2 with the text beside.
    let row_of_word = |width: i32, between: &str| {
        let body =
            par("", "<w:t>top</w:t>") + &margin_float(width, 0, 40) + between + &par("", WORD);
        let composed = compose(&body);
        assert_eq!(composed.document.pages.len(), 2);
        let lines = &composed.document.pages[1].lines;
        let word = lines.iter().rfind(|line| !line.runs.is_empty());
        (word.expect("the text line").baseline_tw.get() - 1000) / 400
    };
    let rest = par("", "") + &growing(CLEAR);
    assert_eq!(row_of_word(8421, &rest), 5);
    // Without room beside the rest of the table all of it goes below.
    assert_eq!(row_of_word(9800, &rest), 7);
}

/// The float of the margin frame, centred on it.
fn centred_float(width: i32, rows: usize) -> String {
    margin_float(width, 0, rows).replace(r#"w:tblpX="0""#, r#"w:tblpXSpec="center""#)
}

#[test]
fn the_text_runs_beside_a_table_of_the_margin() {
    // L-FLOATMARGIN (`sonda364.py`, `sonda370.py`).
    assert_eq!(last(margin_float(4000, 0, 6), &par("", WORD)), (4182, 1));
    assert_eq!(last(margin_float(4000, 3000, 6), &par("", WORD)), (2, 1));
    assert_eq!(last(centred_float(4000, 6), &par("", WORD)), (2, 1));
    // Centred, 123 twips are left on each side.
    assert_eq!(last(centred_float(9300, 6), &par("", WORD)), (2, 7));
}

/// Where a table of one word, `width` wide, lands after a float: the
/// slide from its own place and the row.
fn table_after(float: String, width: i32) -> (i32, i32) {
    let table = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{0}" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="{0}"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="{0}" w:type="dxa"/></w:tcPr>{1}</w:tc></w:tr></w:tbl>"#
        ),
        width,
        par("", WORD)
    );
    let alone = last(String::new(), &table);
    let (x, row) = last(float, &table);
    (x - alone.0, row)
}

#[test]
fn a_table_behind_a_float_goes_beside_it() {
    // L-FLOATTBL (`sonda372.py`): right of the float when it fits there,
    // the gap aside.
    assert_eq!(table_after(margin_float(3000, 0, 4), 1000), (3180, 1));
    assert_eq!(table_after(margin_float(3000, 0, 4), 6906), (3180, 1));
    assert_eq!(table_after(margin_float(3000, 0, 4), 6907), (0, 5));
    assert_eq!(table_after(float(3000, 0, 4), 1000), (3180, 1));
    // Left of it the table keeps its place, up to the border.
    assert_eq!(table_after(margin_float(3000, 1000, 4), 1000), (0, 1));
    assert_eq!(table_after(margin_float(3000, 6000, 4), 3000), (0, 1));
    assert_eq!(table_after(margin_float(3000, 1000, 4), 3000), (4180, 1));
}

#[test]
fn a_table_behind_a_centred_float_keeps_its_place() {
    assert_eq!(table_after(centred_float(3000, 4), 3000), (0, 1));
    assert_eq!(table_after(centred_float(3000, 4), 9000), (0, 1));
}

/// A table as wide as the text, one paragraph a row, in a 1 pt box.
fn wide_table(tblpr: &str, cell: &str, words: &str, rows: usize) -> String {
    let side = |name: &str| format!(r#"<w:{name} w:val="single" w:sz="8" w:space="0"/>"#);
    let row = format!(
        concat!(
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9906" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:pPr>{}</w:pPr>{}</w:p></w:tc></w:tr>"#
        ),
        cell, words
    );
    format!(
        concat!(
            r#"<w:tbl><w:tblPr>{}<w:tblW w:w="9906" w:type="dxa"/><w:tblBorders>{}{}</w:tblBorders>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="9906"/></w:tblGrid>{}</w:tbl>"#
        ),
        tblpr,
        side("top"),
        side("bottom"),
        row.repeat(rows)
    )
}

fn wide_float(attributes: &str, y: i32, cell: &str) -> String {
    let place = format!(
        r#"<w:tblpPr {attributes} w:vertAnchor="text" w:horzAnchor="margin" w:tblpY="{y}"/>"#
    );
    wide_table(&place, cell, "", 1)
}

/// The baselines of the words, from the line before `body`.
fn baselines(body: &str) -> Vec<i32> {
    let composed = compose(&(par("", "<w:t>top</w:t>") + body));
    let lines = &composed.document.pages[0].lines;
    let words = lines.iter().filter(|line| !line.runs.is_empty());
    let all: Vec<_> = words.map(|line| line.baseline_tw.get()).collect();
    all[1..].iter().map(|tw| tw - all[0]).collect()
}

/// The two lines behind a table of one 400 tw row.
fn behind_a_wide_float(attributes: &str, y: i32, cell: &str) -> [i32; 2] {
    let two = par("", WORD) + &par("", WORD);
    let lines = baselines(&(wide_float(attributes, y, cell) + &two));
    [lines[0], lines[1]]
}

const CELL: &str = r#"<w:spacing w:line="400" w:lineRule="exact"/>"#;

#[test]
fn the_text_below_a_lowered_float_clears_its_whole_exit() {
    // L-FLOATEXIT (`sonda438.py`, `sonda439.py`): the first line fits above
    // the table, the second one starts below the bottom rule and the
    // spacing after of the last cell.
    assert_eq!(
        behind_a_wide_float("", 500, CELL),
        [400, 500 + 400 + 40 + 400]
    );
    let after = CELL.replace("/>", r#" w:after="160"/>"#);
    let below = 500 + 400 + 40 + 160 + 400;
    assert_eq!(behind_a_wide_float("", 500, &after), [400, below]);
}

#[test]
fn the_bottom_clearance_of_a_float_lowers_the_text() {
    // L-FLOATEXIT (`sonda437.py`), L4-125.
    let gap = r#"w:bottomFromText="202""#;
    let plain = behind_a_wide_float("", 1, CELL);
    assert_eq!(behind_a_wide_float(gap, 1, CELL), plain.map(|y| y + 202));
    let [first, second] = behind_a_wide_float("", 500, CELL);
    assert_eq!(behind_a_wide_float(gap, 500, CELL), [first, second + 202]);
}

#[test]
fn a_wide_table_meets_a_lowered_float() {
    // L-FLOATTBL (`sonda440.py`, `sonda441.py`): the table stays above the
    // float when all of it fits there; otherwise it starts below the whole
    // exit, its own rule apart.
    let words = format!("<w:r>{WORD}</w:r>");
    let table = |rows: usize| wide_table("", CELL, &words, rows);
    let float = |y: i32| wide_float("", y, CELL);
    let own = 20;
    let below = |y: i32| y + 20 + 400 + 20 + own + 400;
    assert_eq!(baselines(&(float(1) + &table(1))), [below(1)]);
    assert_eq!(baselines(&(float(500) + &table(1))), [own + 400]);
    assert_eq!(baselines(&(float(500) + &table(2)))[0], below(500));
    // A paragraph between them changes nothing.
    let after_a_word = |y: i32| baselines(&(float(y) + &par("", WORD) + &table(1)));
    assert_eq!(after_a_word(500), [400, below(500)]);
    assert_eq!(after_a_word(900), [400, 400 + own + 400]);
}

/// A table 1500 wide with its anchors, `x` from the start of the text column.
fn anchored(horz: &str, vert: &str, x: i32, y: i32) -> String {
    let origin = if horz == "page" { 1000 } else { 0 };
    float(1500, x + origin, 6)
        .replace(
            r#"w:vertAnchor="text""#,
            &format!(r#"w:horzAnchor="{horz}" w:vertAnchor="{vert}""#),
        )
        .replace(r#"w:tblpY="1""#, &format!(r#"w:tblpY="{y}""#))
}

#[test]
fn a_table_in_the_margin_pushes_nothing() {
    // L-FLOATCLEAR (R-21, probe 534): the column is 9906 wide and the
    // clearance 180.
    let tabbed = par("", "<w:tab/><w:t>word</w:t>");
    for (horz, vert) in [("page", "page"), ("page", "text"), ("margin", "text")] {
        for x in [9906 + 180, -1500 - 180] {
            assert_eq!(last(anchored(horz, vert, x, 1), &par("", WORD)), (2, 1));
            assert_eq!(last(anchored(horz, vert, x, 1), &tabbed).1, 1);
        }
    }
}

#[test]
fn the_text_runs_beside_a_table_placed_on_the_page() {
    // L-FLOATPAGEX: `horzAnchor="page"` only moves the origin.
    for x in [-400, -1500 - 100, 300] {
        assert_eq!(
            last(anchored("page", "text", x, 1), &par("", WORD)),
            last(anchored("margin", "text", x, 1), &par("", WORD)),
        );
    }
    assert_eq!(
        last(anchored("page", "text", -400, 1), &par("", WORD)),
        (1282, 1)
    );
}

#[test]
fn a_table_in_the_margin_counts_from_the_top_margin() {
    let first_row = |vert: &str, y: i32| {
        let top = par("", "<w:t>top</w:t>").repeat(3);
        let table = anchored("page", vert, 9906 + 180, y).replacen("<w:p/>", &par("", WORD), 1);
        let composed = compose(&format!("{top}{table}{}", par("", WORD)));
        let lines = &composed.document.pages[0].lines;
        let of_table = lines.iter().find(|line| line.runs[0].x_tw.get() > 10000);
        of_table.expect("the text of the table").baseline_tw.get()
    };
    assert_eq!(first_row("margin", 500), first_row("page", 1500));
}

#[test]
fn a_table_in_the_margin_keeps_the_reach_of_the_one_before() {
    // L-FLOATCLEAR: the first table ends above the text, the second one
    // stands in the margin and reaches far below.
    let above = float(3000, 1000, 1).replace(
        r#"w:vertAnchor="text""#,
        r#"w:horzAnchor="page" w:vertAnchor="page""#,
    );
    let two = |second: &str| last(format!("{above}{second}"), &par("", WORD));
    assert_eq!(two(""), (2, 1));
    assert_eq!(two(&anchored("page", "page", 9906 + 180, 1000)), (2, 1));
}

/// A table of the margin on one side of the column, its first cell text.
fn sided_float(attributes: &str, words: &str) -> String {
    margin_float(4000, 0, 2)
        .replace(r#"w:tblpX="0""#, attributes)
        .replacen("<w:p/>", &par("", words), 1)
}

#[test]
fn a_float_stands_on_the_side_it_names() {
    // L-FLOATSIDE (R-21), `sonda545.py`; carrier L5-144, page 26.
    let left_of = |attributes: &str| {
        let body = par("", "<w:t>top</w:t>") + &sided_float(attributes, WORD) + &par("", WORD);
        let mut lefts: Vec<i32> = (compose(&body).document.pages[0].lines.iter())
            .filter(|line| !line.runs.is_empty())
            .map(|line| line.runs[0].x_tw.get() - 1000)
            .collect();
        lefts.sort_unstable();
        lefts
    };
    let plain = left_of(r#"w:tblpX="0""#);
    // The cell's own margin, then the column (9906) less table and gap.
    let cell = plain[1] - plain[0];
    let near = |x: i32, y: i32| assert!((x - y).abs() <= 3, "{x} for {y}");
    let right = left_of(r#"w:tblpXSpec="right""#);
    near(right[2], plain[0] + cell + 9906 - 4000 - 180);
    near(right[1], plain[0]);
    assert_eq!(left_of(r#"w:tblpX="900" w:tblpXSpec="right""#), right);
    let left = left_of(r#"w:tblpXSpec="left""#);
    near(left[1], plain[0] + cell + 180);
    near(left[2], plain[0] + 180 + 4000 + 180);
}

#[test]
fn between_two_floats_the_text_keeps_clear_of_both() {
    // L-FLOATSIDE (R-21), `sonda545.py`: the first word stands between.
    let (left, right) = (r#"w:tblpX="0""#, r#"w:tblpXSpec="right""#);
    let of = |width: i32, attributes: &str| {
        margin_float(width, 0, 6).replace(r#"w:tblpX="0""#, attributes)
    };
    let pair = |width: i32| of(width, left) + &of(width, right);
    assert_eq!(last(pair(4000), &par("", WORD)), (4182, 1));
    // No room in the middle: below the two.
    assert_eq!(last(pair(4800), &par("", WORD)), (2, 7));
}

/// A row of three tables that leaves no room, each behind an empty line.
fn full_row(rows: usize) -> String {
    let empty = par("", "");
    [
        margin_float(3100, 0, rows),
        empty.clone(),
        margin_float(3100, 3300, rows),
        empty,
        margin_float(3300, 6600, rows),
    ]
    .concat()
}

#[test]
fn the_text_keeps_clear_of_every_float_above() {
    // L-FLOATROW (R-21), `sonda697.py`: the empty lines between the tables
    // stand beside them, the text meets them all.
    let pair = margin_float(3000, 0, 6) + &par("", "") + &margin_float(3000, 3200, 6);
    assert_eq!(last(pair.clone(), &par("", WORD)), (6382, 2));
    let two = par("", WORD) + &par("", WORD);
    assert_eq!(last(pair, &two), (6382, 3));
    assert_eq!(last(full_row(6), &par("", WORD)), (2, 9));
}

#[test]
fn below_a_row_of_floats_the_deepest_one_counts() {
    let pair = margin_float(4700, 0, 12) + &par("", "") + &margin_float(4900, 4900, 4);
    assert_eq!(last(pair, &par("", WORD)), (2, 13));
    // A second row of tables over the first.
    let rest = par("", "") + &full_row(7) + &par("", WORD);
    assert_eq!(last(full_row(6), &rest), (2, 13));
}

// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-PAGEWALL (R-21): a table placed on the page (`vertAnchor="page"`)
//! with no room beside it is a wall for every line of its page, whether
//! written before or after it (`sonda682.py`; carrier L5-132).
//!
//! The text starts at 1000 tw and every line and every row is 400 tw high.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn compose(body: &str) -> Composed {
    let dir = TempDir::new("page-float-wall");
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

/// `count` lines of text, or empty ones.
fn lines(count: usize, text: &str) -> String {
    let run = if text.is_empty() {
        String::new()
    } else {
        format!("<w:r><w:t>{text}</w:t></w:r>")
    };
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="400" w:lineRule="exact"/>"#,
            r#"</w:pPr>{}</w:p>"#
        ),
        run
    )
    .repeat(count)
}

/// A table of two rows, `width` wide and centred, at `y` on the page.
fn table(width: i32, y: i32) -> String {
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
            r#"w:vertAnchor="page" w:horzAnchor="margin" w:tblpXSpec="center" w:tblpY="{y}"/>"#,
            r#"<w:tblW w:w="{w}" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="{w}"/>"#,
            r#"</w:tblGrid>{rows}</w:tbl>"#
        ),
        y = y,
        w = width,
        rows = row.repeat(2)
    )
}

/// The steps between the lines of text of the first page.
fn steps(body: &str) -> Vec<i32> {
    let composed = compose(body);
    let mut tops: Vec<i32> = composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| line.baseline_tw.get())
        .collect();
    tops.sort_unstable();
    tops.windows(2).map(|pair| pair[1] - pair[0]).collect()
}

const WIDE: i32 = 9000;

#[test]
fn the_text_behind_the_table_jumps_over_it() {
    // Two lines end at 1800, the table stands from 1900 to 2700.
    let body = table(WIDE, 1900) + &lines(4, "word");
    assert_eq!(steps(&body), [400, 1300, 400]);
}

#[test]
fn the_text_before_the_table_jumps_too() {
    let body = lines(1, "word") + &table(WIDE, 1900) + &lines(3, "word");
    assert_eq!(steps(&body), [400, 1300, 400]);
    let body = lines(6, "word") + &table(WIDE, 1900) + &lines(1, "word");
    assert_eq!(steps(&body), [400, 1300, 400, 400, 400, 400]);
}

#[test]
fn empty_lines_meet_the_wall_as_well() {
    let body = lines(1, "word") + &table(WIDE, 1900) + &lines(2, "") + &lines(2, "word");
    // The second empty line opens below the table.
    assert_eq!(steps(&body), [2100, 400]);
}

#[test]
fn two_tables_are_two_walls() {
    let body = table(WIDE, 1900) + &table(WIDE, 3600) + &lines(6, "word");
    assert_eq!(steps(&body), [400, 1300, 400, 1300, 400]);
}

#[test]
fn a_table_clear_of_the_lines_moves_none() {
    let above = table(WIDE, 100) + &lines(3, "word");
    assert_eq!(steps(&above), [400, 400]);
    let below = lines(2, "word") + &table(WIDE, 5000) + &lines(1, "word");
    assert_eq!(steps(&below), [400, 400]);
    // With room beside it the text stays there.
    let narrow = table(3000, 1900) + &lines(4, "word");
    assert_eq!(steps(&narrow), [400, 400, 400]);
}

/// A line of text or an empty mark with its own spacing.
fn spaced(spacing: &str, extra: &str, text: &str) -> String {
    let run = if text.is_empty() {
        String::new()
    } else {
        format!("<w:r><w:t>{text}</w:t></w:r>")
    };
    format!(r#"<w:p><w:pPr><w:spacing {spacing}/>{extra}</w:pPr>{run}</w:p>"#)
}

#[test]
fn the_space_before_stands_below_the_wall() {
    let line = r#"w:line="400" w:lineRule="exact""#;
    let before = |after: i32| {
        let upper = spaced(
            &format!(r#"w:before="0" w:after="{after}" {line}"#),
            "",
            "word",
        );
        let lower = spaced(&format!(r#"w:before="300" w:after="0" {line}"#), "", "word");
        steps(&(lines(1, "word") + &upper + &table(WIDE, 1900) + &lower))
    };
    // The part that the space after of the line above does not cover.
    assert_eq!(before(0), [400, 1600]);
    assert_eq!(before(100), [400, 1500]);
}

#[test]
fn only_the_first_line_of_a_paragraph_keeps_its_lead_below_the_wall() {
    let spacing = r#"w:before="0" w:after="0" w:line="480" w:lineRule="auto""#;
    let two = |parted: bool| {
        let run = if parted {
            spaced(spacing, "", "word").repeat(4)
        } else {
            spaced(
                spacing,
                "",
                "word</w:t><w:br/><w:t>word</w:t><w:br/><w:t>word</w:t><w:br/><w:t>word",
            )
        };
        steps(&(table(WIDE, 1900) + &run))
    };
    let (parted, whole) = (two(true), two(false));
    let lead = parted[0] / 2;
    let jump = parted
        .iter()
        .position(|step| *step != parted[0])
        .expect("a jump");
    assert_eq!(parted[jump] - whole[jump], lead);
}

#[test]
fn a_section_mark_that_does_not_fit_still_gives_its_space() {
    // The text of the first section ends at 2600: six lines and no mark.
    let section = concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="3600"/><w:pgMar w:top="1000" w:right="1000" "#,
        r#"w:bottom="1000" w:left="1000"/></w:sectPr>"#
    );
    let title = |count: usize| {
        let mark = spaced(
            r#"w:before="0" w:after="100" w:line="400" w:lineRule="exact""#,
            section,
            "",
        );
        let title = spaced(
            r#"w:before="240" w:after="0" w:line="400" w:lineRule="exact""#,
            "",
            "word",
        );
        let composed = compose(&(lines(count, "word") + &mark + &title));
        assert_eq!(composed.document.pages.len(), 2);
        composed.document.pages[1].lines[0].baseline_tw.get()
    };
    assert_eq!(title(4), title(3));
}

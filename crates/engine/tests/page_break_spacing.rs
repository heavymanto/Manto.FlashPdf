// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! What an explicit page break leaves of the spacing at the top of the
//! page it opens (R-40). Every value is a LibreOffice measure
//! (`TMP\confronto\sonde\sonda85.py` to `sonda87.py`).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const BREAK: &str = r#"<w:r><w:br w:type="page"/></w:r>"#;
const FLAG: &str = "<w:pageBreakBefore/>";
/// One line of the probe face at 11 pt.
const LINE: i32 = 220;

fn par(props: &str, spacing: (i32, i32), leading: &str, text: &str) -> String {
    let (before, after) = spacing;
    let run = if text.is_empty() {
        String::new()
    } else {
        format!("<w:r><w:t>{text}</w:t></w:r>")
    };
    format!(
        concat!(
            r#"<w:p><w:pPr>{}<w:spacing w:before="{}" w:after="{}" w:line="240""#,
            r#" w:lineRule="auto"/></w:pPr>{}{}</w:p>"#
        ),
        props, before, after, leading, run
    )
}

fn table(first: &str, second: &str) -> String {
    let cell = |content: &str| {
        format!(r#"<w:tc><w:tcPr><w:tcW w:w="3000" w:type="dxa"/></w:tcPr>{content}</w:tc>"#)
    };
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="3000"/><w:gridCol w:w="3000"/></w:tblGrid>"#,
            r#"<w:tr>{}{}</w:tr></w:tbl>"#
        ),
        cell(first),
        cell(second)
    )
}

/// The baselines of every page, from the first line a page can hold.
fn pages(mode: u32, body: &str) -> Vec<Vec<i32>> {
    pages_with("", mode, body)
}

/// The same with one more `w:compat` switch.
fn pages_with(switch: &str, mode: u32, body: &str) -> Vec<Vec<i32>> {
    let dir = TempDir::new("page-break-spacing");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        support::W_NS
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles);
    spec.settings_xml = Some(format!(
        concat!(
            r#"<w:settings xmlns:w="{}"><w:compat>{}<w:compatSetting"#,
            r#" w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word""#,
            r#" w:val="{}"/></w:compat></w:settings>"#
        ),
        support::W_NS,
        switch,
        mode
    ));
    spec.extra_body = par("", (0, 0), "", "first") + body;
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let top = composed.document.pages[0].lines[0].baseline_tw.get();
    composed
        .document
        .pages
        .iter()
        .map(|page| {
            page.lines
                .iter()
                .filter(|line| !line.runs.is_empty())
                .map(|line| line.baseline_tw.get() - top)
                .collect()
        })
        .collect()
}

#[test]
fn a_legacy_paragraph_keeps_the_space_it_adds_after_its_own_break() {
    for (props, leading) in [(FLAG, ""), ("", BREAK)] {
        for (after, kept) in [(0, 200), (100, 100), (300, 0)] {
            let body = par("", (0, after), "", "last") + &par(props, (200, 0), leading, "title");
            assert_eq!(pages(14, &body)[1], [kept], "after {after}, legacy");
            assert_eq!(pages(15, &body)[1], [0], "after {after}, mode 15");
        }
    }
}

#[test]
fn after_a_table_the_whole_space_stays() {
    let body = table(&par("", (0, 0), "", "a"), &par("", (0, 0), "", "b"))
        + &par(FLAG, (200, 0), "", "title");
    assert_eq!(pages(14, &body)[1], [200]);
    assert_eq!(pages(15, &body)[1], [0]);
}

#[test]
fn a_break_in_the_paragraph_before_drops_the_space() {
    for mode in [14, 15] {
        let body = par("", (0, 0), BREAK, "") + &par("", (200, 0), "", "title");
        assert_eq!(pages(mode, &body)[1], [0]);
    }
}

#[test]
fn a_table_after_a_break_drops_the_space_of_its_first_paragraph() {
    let open = |text| par("", (200, 0), "", text);
    let plain = |text| par("", (0, 0), "", text);
    for mode in [14, 15] {
        let bare = pages(
            mode,
            &(par("", (0, 0), BREAK, "") + &table(&plain("a"), &plain("b"))),
        );
        let top = bare[1][0];
        // The first cell only: the second one keeps its space.
        let body = par("", (0, 0), BREAK, "") + &table(&open("a"), &open("b"));
        assert_eq!(pages(mode, &body)[1], [top, top + 200]);
        // The second paragraph of the first cell keeps it too.
        let body = par("", (0, 0), BREAK, "") + &table(&(open("a") + &open("c")), &plain("b"));
        let lines = &pages(mode, &body)[1];
        assert_eq!(lines[..2], [top, top]);
        assert!(lines[2] > top + 200);
    }
}

#[test]
fn a_page_break_before_in_the_first_cell_moves_the_table() {
    let body = table(&par(FLAG, (200, 0), "", "a"), &par("", (200, 0), "", "b"));
    for mode in [14, 15] {
        let pages = pages(mode, &body);
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].len(), 1);
        assert_eq!(pages[1][0], pages[1][1], "the space stays in both cells");
        assert!(pages[1][0] >= 200);
    }
    // In any other cell the flag is inert.
    let body = table(&par("", (0, 0), "", "a"), &par(FLAG, (0, 0), "", "b"));
    assert_eq!(pages(15, &body).len(), 1);
}

#[test]
fn a_page_break_inside_a_cell_paragraph_is_nothing() {
    let split = format!("<w:p><w:r><w:t>a</w:t></w:r>{BREAK}<w:r><w:t>c</w:t></w:r></w:p>");
    let whole = "<w:p><w:r><w:t>a</w:t></w:r><w:r><w:t>c</w:t></w:r></w:p>";
    let other = par("", (0, 0), "", "b");
    assert_eq!(
        pages(15, &table(&split, &other)),
        pages(15, &table(whole, &other))
    );
}

/// A section mark: the paragraph that closes a section on its page.
fn section_end(after: i32, text: &str) -> String {
    let sect = concat!(
        r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/><w:pgMar w:top="720" w:right="1440""#,
        r#" w:bottom="1440" w:left="1440" w:header="708" w:footer="708" w:gutter="0"/></w:sectPr>"#
    );
    par("", (0, after), "", text).replace("</w:pPr>", &format!("{sect}</w:pPr>"))
}

#[test]
fn a_new_section_keeps_what_its_before_adds_to_the_after_left_behind() {
    for mode in [14, 15] {
        for text in ["last", ""] {
            for (after, kept) in [(0, 200), (100, 100), (300, 0)] {
                let body = section_end(after, text) + &par("", (200, 0), "", "title");
                assert_eq!(pages(mode, &body)[1], [kept], "after {after}, mode {mode}");
            }
        }
    }
}

#[test]
fn the_empty_section_mark_below_a_table_takes_nothing_away() {
    let table = table(&par("", (0, 0), "", "a"), &par("", (0, 0), "", "b"));
    let title = par("", (200, 0), "", "title");
    let empty = table.clone() + &section_end(300, "") + &title;
    assert_eq!(pages(15, &empty)[1], [200]);
    let full = table + &section_end(300, "last") + &title;
    assert_eq!(pages(15, &full)[1], [0]);
}

#[test]
fn a_split_break_leaves_the_paragraph_mark_on_the_new_page() {
    // L-SPLITBREAK (R-40): the line of the mark, then the 300 tw
    // its paragraph keeps after it. Probe `sonda152.py`.
    let split = "<w:splitPgBreakAndParaMark/>";
    let next = par("", (0, 0), "", "next");
    for leading in [BREAK.to_string(), format!("<w:r><w:t>x</w:t></w:r>{BREAK}")] {
        let body = par("", (0, 300), &leading, "") + &next;
        assert_eq!(pages(15, &body)[1], [0]);
        assert_eq!(pages_with(split, 15, &body)[1], [LINE + 300]);
    }
    let own = par("", (0, 0), BREAK, "title");
    assert_eq!(pages_with(split, 15, &own)[1], [0]);
}

#[test]
fn two_breaks_in_a_row_open_one_page() {
    // L-TWOBREAKS (R-40).
    let body = par("", (0, 0), &BREAK.repeat(2), "") + &par("", (0, 0), "", "next");
    assert_eq!(pages(15, &body).len(), 2);
    let apart = par("", (0, 0), BREAK, "").repeat(2) + &par("", (0, 0), "", "next");
    assert_eq!(pages(15, &apart).len(), 3);
}

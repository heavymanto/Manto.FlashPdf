// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-CELLTAIL (R-03, `sonda582.py`, `sonda584.py`, `sonda585.py`): in the
//! cells of a document with `compatibilityMode` under 15 the blanks that
//! close a paragraph are not there.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const NBSP: char = '\u{a0}';

fn run(text: &str, props: &str) -> String {
    format!(r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// The left of the first glyph of the page, its baselines and the number of
/// decorations, for a centred paragraph followed by the text `ab`.
fn drawn(runs: &str, mode: Option<u32>, cell: bool) -> (i32, Vec<i32>, usize) {
    let dir = TempDir::new("cell-tail");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe().with_glyph(NBSP, 250)));
    let paragraph = format!(
        r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/><w:jc w:val="center"/></w:pPr>{runs}</w:p>"#
    );
    let held = if cell {
        format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="1600" w:type="dxa"/><w:tblLayout w:type="fixed"/></w:tblPr><w:tblGrid><w:gridCol w:w="1600"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="1600" w:type="dxa"/></w:tcPr>{paragraph}</w:tc></w:tr></w:tbl>"#
        )
    } else {
        paragraph
    };
    let after = r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0"/></w:pPr><w:r><w:t>ab</w:t></w:r></w:p>"#;
    let mut spec = DocxSpec::a4(&[]).with_extra_body(&format!("{held}{after}"));
    let settings;
    if let Some(mode) = mode {
        settings = format!(
            r#"<w:settings xmlns:w="{}"><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="{mode}"/></w:compat></w:settings>"#,
            support::W_NS
        );
        spec = spec.with_settings(&settings);
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let page = &composed.document.pages[0];
    let baselines = page.lines.iter().map(|line| line.baseline_tw.get());
    let runs = page.lines.iter().flat_map(|line| &line.runs);
    (
        page.lines[0].runs[0].x_tw.get(),
        baselines.collect(),
        runs.filter(|run| run.underline).count(),
    )
}

#[test]
fn a_no_break_space_at_the_end_of_a_legacy_cell_is_not_there() {
    let plain = drawn(&run("ab", ""), Some(14), true);
    for tail in [
        run("ab\u{a0}", ""),
        run("ab\u{a0} \u{a0} ", ""),
        run("ab", "") + &run("\u{a0}", r#"<w:sz w:val="80"/>"#),
        run("ab", "") + &run("\u{a0}\u{a0}", r#"<w:u w:val="single"/>"#),
        run("ab", "") + "<w:r><w:tab/></w:r>" + &run("\u{a0}", ""),
        run("ab", "") + &run(&"\u{a0}".repeat(80), ""),
    ] {
        assert_eq!(drawn(&tail, Some(14), true), plain, "{tail}");
    }
}

#[test]
fn it_stays_in_the_body_and_in_a_modern_cell() {
    let tail = run("ab\u{a0}\u{a0}", "");
    for (mode, cell) in [(Some(14), false), (Some(15), true), (None, true)] {
        let plain = drawn(&run("ab", ""), mode, cell).0;
        assert!(drawn(&tail, mode, cell).0 < plain, "{mode:?} {cell}");
    }
}

#[test]
fn a_line_of_blanks_keeps_the_height_of_the_first() {
    let big = r#"<w:sz w:val="80"/>"#;
    let height = |runs: String| *drawn(&runs, Some(14), true).1.last().expect("a line");
    let small = height(run("\u{a0}", ""));
    assert_eq!(height(run("\u{a0}", "") + &run("\u{a0}", big)), small);
    assert_eq!(height(run(&"\u{a0}".repeat(80), "")), small);
    assert!(height(run("\u{a0}", big) + &run("\u{a0}", "")) > small);
}

#[test]
fn after_a_break_the_blanks_leave_an_empty_line() {
    let broken = run("ab", "") + "<w:r><w:br/></w:r>";
    let empty = drawn(&broken, Some(14), true).1.last().copied();
    let blank = broken + &run("\u{a0}", r#"<w:sz w:val="80"/>"#);
    assert_eq!(drawn(&blank, Some(14), true).1.last().copied(), empty);
}

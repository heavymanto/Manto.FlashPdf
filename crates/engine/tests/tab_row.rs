// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-TABROW: a tab of the default grid whose stop reaches the right
//! edge of the line opens a new line, also when no text follows it.
//! LibreOffice probes `TMP\confronto\sonde\sonda11.py`, `sonda12.py`,
//! `sonda13.py`; the carrier is L4-078, whose list entries end with up
//! to a dozen tabs.
//!
//! - The next tabs continue from the start of the new line.
//! - A line of tabs only is as high as the tab run; the last line of the
//!   paragraph as the paragraph mark.
//! - The paragraph's last tab stays on its line when its stop lies
//!   farther from the line's left edge than the page text area is wide.
//!
//! The text area is 9906 tw wide: the last stop inside it is 9360.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The height of one paragraph with a 44 pt mark: a word of 440 tw,
/// `tabs` tabs, `post`.
fn height(ppr: &str, tabs: usize, post: &str) -> i32 {
    height_after("word", ppr, tabs, post)
}

fn height_after(pre: &str, ppr: &str, tabs: usize, post: &str) -> i32 {
    compose(pre, ppr, tabs, post).0
}

/// The paragraph's height and the x of its last run from the margin.
fn compose(pre: &str, ppr: &str, tabs: usize, post: &str) -> (i32, i32) {
    let dir = TempDir::new("tab-wrap");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        support::W_NS
    );
    let around = "<w:p><w:r><w:t>body</w:t></w:r></w:p>";
    let middle = format!(
        r#"<w:p><w:pPr>{ppr}<w:rPr><w:sz w:val="88"/></w:rPr></w:pPr><w:r><w:t>{pre}</w:t>{}{post}</w:r></w:p>"#,
        "<w:tab/>".repeat(tabs)
    );
    let mut spec = DocxSpec::a4(&[]).with_half_inch_tabs().with_styles(&styles);
    spec.sectpr = Some(
        concat!(
            r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
            r#"<w:pgMar w:top="1000" w:right="1000" w:bottom="1000" w:left="1000"/></w:sectPr>"#
        )
        .to_string(),
    );
    spec.extra_body = format!("{around}{middle}{around}");
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let first = lines.first().expect("the first line").baseline_tw.get();
    let last = lines.last().expect("the last line").baseline_tw.get();
    let word = &lines[lines.len() - 2];
    let x = word.runs.last().map_or(0, |run| run.x_tw.get());
    (last - first - 220, x - 1000)
}

const LEFT: &str = r#"<w:ind w:left="720"/>"#;
const RIGHT: &str = r#"<w:ind w:right="1000"/>"#;
const CODA: &str = "<w:t>coda</w:t>";

#[test]
fn a_trailing_tab_past_the_edge_opens_a_line() {
    // Twelve stops from 1440 to 9360 on every line.
    assert_eq!(height(LEFT, 12, ""), 220);
    assert_eq!(height(LEFT, 13, ""), 220 + 880);
    assert_eq!(height(LEFT, 24, ""), 220 + 880);
    assert_eq!(height(LEFT, 25, ""), 220 + 220 + 880);
}

#[test]
fn the_right_indent_moves_the_edge() {
    // The edge is 8906: twelve stops from 720 to 8640.
    assert_eq!(height(RIGHT, 12, ""), 220);
    assert_eq!(height(RIGHT, 13, ""), 220 + 880);
}

#[test]
fn a_stop_exactly_on_the_edge_does_not_fit() {
    let on_edge = r#"<w:ind w:right="546"/>"#;
    assert_eq!(height(on_edge, 12, ""), 220);
    assert_eq!(height(on_edge, 13, ""), 220 + 880);
    let inside = r#"<w:ind w:right="540"/>"#;
    assert_eq!(height(inside, 13, ""), 220);
}

#[test]
fn the_last_tab_past_the_text_area_width_stays() {
    // Stop 10080 against 9906.
    assert_eq!(height("", 14, ""), 220);
    assert_eq!(height("", 15, ""), 220 + 880);
    assert_eq!(height("", 27, ""), 220 + 880);
    assert_eq!(height("", 28, ""), 220 + 220 + 880);
}

#[test]
fn the_text_after_the_tabs_follows_them() {
    assert_eq!(height("", 13, CODA), 220);
    assert_eq!(height("", 15, CODA), 220 + 220);
    assert_eq!(height(LEFT, 14, CODA), 220 + 220);
}

#[test]
fn a_first_line_of_tabs_is_as_high_as_the_tabs() {
    assert_eq!(height_after("", "", 13, ""), 880);
    assert_eq!(height_after("", "", 15, ""), 220 + 880);
    assert_eq!(height_after("", "", 28, ""), 220 + 220 + 880);
}

#[test]
fn the_default_grid_resumes_after_a_declared_stop() {
    // Two stops fit on every line: the declared 9000 and 9360.
    let stop = r#"<w:tabs><w:tab w:val="left" w:pos="9000"/></w:tabs>"#;
    assert_eq!(height(stop, 2, ""), 220);
    assert_eq!(height(stop, 3, ""), 220);
    assert_eq!(height(stop, 14, ""), 6 * 220 + 880);
    assert_eq!(height(stop, 15, ""), 6 * 220 + 880);
}

#[test]
fn the_text_past_a_declared_stop_follows_the_default_grid() {
    let stop = r#"<w:tabs><w:tab w:val="left" w:pos="3000"/></w:tabs>"#;
    let at = |tabs| compose("word", stop, tabs, "</w:r><w:r><w:t>coda</w:t>");
    assert_eq!(at(1), (220, 3002));
    assert_eq!(at(2), (220, 3602));
    assert_eq!(at(10), (220, 9362));
    assert_eq!(at(11), (440, 3002));
    assert_eq!(at(12), (440, 3602));
}

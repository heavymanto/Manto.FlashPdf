// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Law L-TABMARK (27 probes K-*, LO 26.2.6.3): the height of a line
//! that opens with a tab comes from its TEXT alone. The tabs add
//! nothing, whatever their size, and the paragraph mark counts only
//! when no text shares the line. The carrier is the L4-102 footer: an
//! 8 pt line under a 12 pt mark sat 4.6 pt too high on 15 pages.
//!
//! Probe face: 11 pt text is 220 tw high (ascent 176), the 44 pt mark
//! four times as much.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The distance between the lines around one paragraph with a 44 pt
/// mark, which is that paragraph's height.
fn height(stops: &str, runs: &str) -> i32 {
    height_of("", stops, runs)
}

/// The same with an interline of its own.
fn height_of(spacing: &str, stops: &str, runs: &str) -> i32 {
    let dir = TempDir::new("tab-mark");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe().with_glyph('.', 250)));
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
        r#"<w:p><w:pPr><w:tabs>{stops}</w:tabs>{spacing}<w:rPr><w:sz w:val="88"/></w:rPr></w:pPr>{runs}</w:p>"#
    );
    let mut spec = DocxSpec::a4(&[]).with_styles(&styles);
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
    last - first - 220
}

const TAB: &str = "<w:r><w:tab/></w:r>";
const TEXT: &str = "<w:r><w:t>coda</w:t></w:r>";
const STOPS: [&str; 4] = [
    "",
    r#"<w:tab w:val="left" w:pos="3000"/>"#,
    r#"<w:tab w:val="center" w:pos="3000"/>"#,
    r#"<w:tab w:val="right" w:pos="5000"/>"#,
];

#[test]
fn the_text_after_a_leading_tab_gives_the_height() {
    for stops in STOPS {
        assert_eq!(height(stops, &format!("{TAB}{TEXT}")), 220, "{stops}");
        assert_eq!(height(stops, &format!("{TAB}{TAB}{TEXT}")), 220, "{stops}");
        assert_eq!(height(stops, &format!("{TEXT}{TAB}")), 220, "{stops}");
    }
}

#[test]
fn a_line_of_tabs_keeps_the_mark_height() {
    assert_eq!(height("", TAB), 880);
    assert_eq!(height(STOPS[1], TAB), 880);
}

const BIG_TAB: &str = r#"<w:r><w:rPr><w:sz w:val="44"/></w:rPr><w:tab/></w:r>"#;

#[test]
fn a_tab_counts_in_the_lead_after_the_last_line() {
    // L-TABLEAD (`sonda313.py`, `sonda314.py`): the lead of a line and a
    // half is half of the tallest face, the 22 pt tab of 440 tw.
    let half = r#"<w:spacing w:line="360" w:lineRule="auto"/>"#;
    for stops in STOPS {
        for runs in [
            format!("{BIG_TAB}{TEXT}"),
            format!("{TEXT}{BIG_TAB}{TEXT}"),
            format!("{TEXT}{BIG_TAB}"),
        ] {
            // Declared gap: under centre stops alone the closing tab is a
            // closing blank.
            if stops.contains("center") && runs.ends_with(BIG_TAB) {
                continue;
            }
            assert_eq!(height_of(half, stops, &runs), 220 + 220, "{stops} {runs}");
            assert_eq!(height(stops, &runs), 220, "{stops} {runs}");
        }
    }
}

#[test]
fn the_leader_of_a_tall_tab_leaves_the_line_alone() {
    let stop = r#"<w:tab w:val="right" w:leader="dot" w:pos="5000"/>"#;
    assert_eq!(height(stop, &format!("{TEXT}{BIG_TAB}{TEXT}")), 220);
}

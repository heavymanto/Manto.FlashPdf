// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 test of the `w:doNotUseHTMLParagraphAutoSpacing` feed through
//! the engine (G3 batch 1, law L-SPACINGSUM of
//! `TMP\g3\diag-pagina\verbale.md`): the settings flag must travel
//! docx-model -> engine -> layout and flip the paragraph boundary
//! from `max(after, before)` to `after + before`. End to end on the
//! probe face; the parse and the paginator law have their own suites
//! (`docx-model\tests\spacing_sum.rs`, `layout\tests\spacing_sum.rs`).
//!
//! Measured ground (the verbale, L4-160): the question/answer couple
//! carries after=284 / before=120 - LibreOffice renders 404 tw of
//! boundary spacing with the flag (sum), 284 tw without (max); the
//! flag alone moves the whole document from 28 to 30 pages.
//!
//! Expected numbers (probe face 11 pt: A=176, D=44, single=220,
//! extra auto-276 = 33; A4 with 720-tw margins, first baseline
//! 720 + 176 = 896):
//! - boundary = round(D+A) 220 + extra 33 + spacing term;
//! - without the flag (max 284): 537 tw -> second baseline 1433;
//! - with the flag (sum 404): 657 tw -> second baseline 1553.
//!
//! RED stage: runtime - the flag is not parsed (and not fed) today,
//! so the flagged fixture renders the max boundary 1433 like the
//! control.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// One body paragraph at 11 pt on the probe face with the L4-160
/// couple spacing: `after` on the first, `before` on the second
/// (line rule auto 276, the corpus docDefaults shape).
fn spaced_para(after: u32, before: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:before="{}" w:after="{}""#,
            r#" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        before, after, text,
    )
}

/// The two-paragraph couple, with the settings flag on or off.
fn compose(dir: &TempDir, with_flag: bool) -> engine::Composed {
    write_probe_font(dir);
    let body = spaced_para(284, 0, "First") + &spaced_para(0, 120, "Second");
    let settings = if with_flag {
        format!(
            concat!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                r#"<w:settings xmlns:w="{}">"#,
                r#"<w:doNotUseHTMLParagraphAutoSpacing/></w:settings>"#,
            ),
            support::W_NS
        )
    } else {
        format!(
            concat!(
                r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
                r#"<w:settings xmlns:w="{}"><w:zoom w:percent="100"/></w:settings>"#,
            ),
            support::W_NS
        )
    };
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
                .with_settings(&settings),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn baselines(composed: &engine::Composed) -> Vec<i32> {
    composed.document.pages[0]
        .lines
        .iter()
        .map(|line| line.baseline_tw.get())
        .collect()
}

#[test]
fn html_auto_spacing_flag_sums_the_boundary_through_the_engine() {
    // With the flag the boundary spacing term is after + before =
    // 284 + 120 = 404 tw (the verbale's L4-160 measurement): the
    // full boundary is 220 + 33 + 404 = 657 and the second paragraph
    // lands at 896 + 657 = 1553. Without the flag (the control) the
    // R-04 D1 max law holds: 220 + 33 + 284 = 537, second baseline
    // 1433 - the +6.0 pt per couple that moves L4-160 from 28 to 30
    // pages in LibreOffice.
    let flagged = TempDir::new("spsum-on");
    let control = TempDir::new("spsum-off");
    assert_eq!(
        baselines(&compose(&flagged, true)),
        vec![896, 1553],
        "the flag sums the boundary: after 284 + before 120 = 404 tw"
    );
    assert_eq!(
        baselines(&compose(&control, false)),
        vec![896, 1433],
        "without the flag the max law holds (R-04 D1 pin)"
    );
}

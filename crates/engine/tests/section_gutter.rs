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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the section gutter (task L-DIAG-162, campaign "50
//! uguali", slot 12). Law measured on the LibreOffice golden master of
//! L4-114-scientifico-chada-nanoxct-polyheater-2025: the `w:gutter`
//! of a `w:pgMar` is added to the left margin of the text area. The
//! first text origin sits at `w:left + w:gutter` (851 + 567 tw ->
//! 71.0 pt on the golden, against 42.6 pt without the gutter). Visible
//! behavior only: the origin of the placed runs.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// One plain probe paragraph of `text` at 11 pt.
fn paragraph(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text,
    )
}

/// A4 with a 720 tw left margin and a 567 tw gutter.
const GUTTER_SECTPR: &str = concat!(
    r#"<w:sectPr><w:pgSz w:w="11906" w:h="16838"/>"#,
    r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
    r#" w:header="360" w:footer="360" w:gutter="567"/></w:sectPr>"#,
);

/// The (x, baseline) of every placed run of the document's pages.
fn run_origins(composed: &engine::Composed) -> Vec<(i32, i32)> {
    let mut origins = Vec::new();
    for page in &composed.document.pages {
        for line in &page.lines {
            for run in &line.runs {
                origins.push((run.x_tw.get(), line.baseline_tw.get()));
            }
        }
    }
    origins
}

#[test]
fn gutter_shifts_the_text_origin_right() {
    // The text origin is the left margin plus the gutter: 720 + 567.
    let dir = TempDir::new("gutter-origin");
    write_probe_font(&dir);
    let body = paragraph("Alpha beta");
    let spec = DocxSpec::a4(&[&body]).with_sectpr(GUTTER_SECTPR);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let origins = run_origins(&composed);
    assert!(!origins.is_empty(), "the paragraph must place a run");
    assert!(
        origins.iter().all(|&(x, _)| x >= 720 + 567),
        "every run must start at or after left + gutter (1287 tw), got {origins:?}"
    );
}

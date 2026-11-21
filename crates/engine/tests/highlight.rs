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

//! L1 tests of the highlight propagation through the engine (task
//! T23, I-07/I-08 amendments - ratifica differita): a run carrying
//! `w:highlight` (parsed by T06, resolved by the T08 cascade)
//! reaches the placed run with its palette color, and the render
//! font carries the OS/2 win box the pdf-out law needs. The rect
//! geometry itself has its own suite in `pdf-out` (tests/highlight);
//! here only the composition contract.

mod support;

use engine::{Engine, EngineOptions};
use pdf_out::{Color, WinBox};

use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// One paragraph with a probe run at 11 pt and the given extra rPr.
fn paragraph(extra_rpr: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>{}</w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        extra_rpr, text,
    )
}

/// Composes a document whose single paragraph carries the given rPr.
fn compose(dir: &TempDir, extra_rpr: &str) -> engine::Composed {
    write_probe_font(dir);
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec::a4(&[]).with_extra_body(&paragraph(extra_rpr, "Evidenziato"))),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn highlighted_run_reaches_the_placed_run() {
    // The Word `yellow` palette entry (T08): FF FF 00 in the unit
    // range of the fill channel. The vocabulary is opt-in per run:
    // only the highlighted run carries it.
    let dir = TempDir::new("hl-engine");
    let composed = compose(&dir, r#"<w:highlight w:val="yellow"/>"#);
    assert_eq!(composed.document.pages[0].lines[0].runs.len(), 1, "one run");
    assert_eq!(
        composed.document.pages[0].lines[0].runs[0].highlight,
        Some(Color {
            r: 1.0,
            g: 1.0,
            b: 0.0
        }),
        "the highlight color travels to the placed run"
    );
}

#[test]
fn plain_run_carries_no_highlight() {
    // Control: a run without `w:highlight` composes to None (no
    // yellow fill can appear).
    let dir = TempDir::new("hl-plain");
    let composed = compose(&dir, "");
    assert_eq!(composed.document.pages[0].lines[0].runs.len(), 1, "one run");
    assert_eq!(
        composed.document.pages[0].lines[0].runs[0].highlight, None,
        "no highlight, no color"
    );
}

#[test]
fn render_font_carries_the_win_box() {
    // The OS/2 win metrics of the fixture face (ascent 850,
    // descent 250, the support `os2_table`) must reach the render
    // font: the pdf-out rect law reads them from there, like the
    // post underline pair.
    let dir = TempDir::new("hl-winbox");
    let composed = compose(&dir, r#"<w:highlight w:val="yellow"/>"#);
    assert_eq!(
        composed.document.fonts[0].win,
        WinBox {
            ascent_units: 850,
            descent_units: 250,
        },
        "the win box travels to the render font"
    );
}

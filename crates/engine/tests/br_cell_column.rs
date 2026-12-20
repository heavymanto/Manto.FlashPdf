// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// This program is distributed in the hope that it will be useful, but
// WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
// Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the explicit COLUMN break inside a TABLE CELL (law
//! L-BRCELL-COL, the L5-189 verbale): `w:br w:type="column"` in a cell
//! paragraph is an ordinary line break, the cell has no columns to
//! advance. Measured on L5-189: the sender cell opening with the
//! column break pushed its column ~18 pt low versus the same cell
//! without it; LibreOffice draws the two identically.

mod support;

use engine::{Composed, Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

/// Two cells side by side; the second (the probe) opens with `lead`
/// (a raw run list, possibly a column break) followed by `text`.
fn two_cell_table(lead: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="8000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/><w:gridCol w:w="4000"/></w:tblGrid>"#,
            r#"<w:tr>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:r>{rpr}<w:t>LEFT</w:t></w:r></w:p></w:tc>"#,
            r#"<w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p>{lead}<w:r>{rpr}<w:t xml:space="preserve">{text}</w:t></w:r></w:p></w:tc>"#,
            r#"</w:tr></w:tbl>"#,
        ),
        rpr = RPR,
        lead = lead,
        text = text,
    )
}

fn compose(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(&DocxSpec {
            page: (11906, 16838),
            paragraphs: Vec::new(),
            extra_body: body.to_string(),
            styles_xml: None,
            numbering_xml: None,
            media: Vec::new(),
            ..DocxSpec::a4(&[])
        }),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The baseline of the probe cell's last line (the probe text rides
/// the second cell only, so its lines are the rightmost ones).
fn probe_baseline(composed: &Composed) -> i32 {
    composed.document.pages[0]
        .lines
        .iter()
        .filter(|line| line.runs.iter().any(|run| run.x_tw.get() > 2_000))
        .map(|line| line.baseline_tw.get())
        .max()
        .expect("the probe line is placed")
}

#[test]
fn column_break_in_a_cell_is_an_ordinary_line_break() {
    let break_lead = format!(r#"<w:r>{RPR}<w:br w:type="column"/></w:r>"#);
    let with_break = compose(
        &TempDir::new("brcol-with"),
        &two_cell_table(&break_lead, "PROBE"),
    );
    let without = compose(&TempDir::new("brcol-without"), &two_cell_table("", "PROBE"));
    assert_eq!(
        probe_baseline(&with_break),
        probe_baseline(&without),
        "a column break inside a cell must not push the cell's column down"
    );
}

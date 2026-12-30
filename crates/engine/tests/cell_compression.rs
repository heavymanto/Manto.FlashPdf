// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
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

//! L-CELL-COMPRESS (T31x, DDS/L2-030 diagnosis): the justified-compression
//! budget of a compatibilityMode >= 15 document reaches the table cell
//! paragraphs too. Word and LibreOffice both admit the last line of a
//! justified cell paragraph through the paragraph-end quarter; the cell
//! walk used to hardcode the budget off.
//!
//! Hermetic fixture: a single-cell table whose cell content box is
//! exactly the probe face's natural width minus a small deficit that
//! only the budget can absorb.

mod support;

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

use engine::{Engine, EngineOptions};

fn settings_compat15() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:compat><w:compatSetting w:name="compatibilityMode""#,
        r#" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>"#,
        r#"</w:settings>"#,
    )
    .to_string()
}

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr></w:rPrDefault>"#,
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0"/></w:pPr></w:pPrDefault>"#,
            r#"</w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn cell_table(text: &str, cell_tw: i32) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{cell}" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/>"#,
            r#"<w:tblCellMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/></w:tblCellMar>"#,
            r#"</w:tblPr><w:tblGrid><w:gridCol w:w="{cell}"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="{cell}" w:type="dxa"/></w:tcPr>"#,
            r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
            r#"</w:tc></w:tr></w:tbl>"#,
        ),
        cell = cell_tw,
        text = text,
    )
}

#[test]
fn a_justified_cell_line_takes_the_paragraph_end_budget() {
    // "AA AA AA" on the probe face at 11 pt: 6 letters x 110 tw + 2
    // spaces x 55 tw = 770 tw. A 754 tw cell is overfull by 16 tw,
    // inside the quarter of its spaces (27.5 tw): ONE line.
    assert_eq!(cell_lines("AA AA AA", 754), 1);
    // Erratum of L-SPACEWEIGH (`sonda603.py`): without its last word the
    // line has no space to stretch, and nothing squeezes.
    assert_eq!(cell_lines("AA AA", 487), 2);
}

/// The lines of a justified text in a cell of that width.
fn cell_lines(text: &str, cell_tw: i32) -> usize {
    let dir = TempDir::new("cell-compress");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = cell_table(text, cell_tw);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_settings(&settings_compat15());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    composed.tables[0].rows[0].cells[0]
        .paragraphs
        .iter()
        .map(|paragraph| paragraph.lines.len())
        .sum()
}

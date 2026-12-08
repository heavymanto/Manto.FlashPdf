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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 test of the composition half of the law L-TXBX-TBL (G3,
//! verbale `TMP/g3/diag-tbl/verbale.md` sezione B3): a table inside
//! a `w:txbxContent` composes with the body's own table machine and
//! its cell lines render inside the box - the L5-211 CO2 table
//! ("k (gas production rate;%/h)", 146 golden words vs our 59)
//! loses the whole table today: the paragraphs of a textbox render
//! (T22f) but its tables never join the composition.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, TempDir, docx_bytes, font_config, write_probe_font};

/// One table cell: `w` dxa wide, one run of letters (the probe face
/// maps letters and the space only - never digits).
fn cell(width: &str, text: &str) -> String {
    format!(
        r#"<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr><w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p></w:tc>"#
    )
}

/// The docDefaults the content runs fold to: the probe family at
/// 11 pt.
fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{W}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#
        ),
        W = support::W_NS
    )
}

/// A `v:shape` textbox whose `w:txbxContent` carries a 2x2 table.
fn table_pict() -> String {
    let row1 = format!("{}{}", cell("2000", "alfa"), cell("2000", "beta"));
    let row2 = format!("{}{}", cell("2000", "gamma"), cell("2000", "delta"));
    format!(
        concat!(
            r##"<w:p><w:r><w:pict>"##,
            r##"<v:shape id="mrpTextBox1" style="position:absolute;margin-left:0;margin-top:0;width:200pt;height:66pt;z-index:10;mso-position-horizontal-relative:text" fillcolor="#f2f2f2" stroked="f">"##,
            r#"<v:textbox inset="5.85pt,3.9pt,5.85pt,3.9pt">"#,
            r#"<w:txbxContent><w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid>"#,
            r#"<w:tr>{row1}</w:tr><w:tr>{row2}</w:tr></w:tbl></w:txbxContent>"#,
            r#"</v:textbox></v:shape></w:pict></w:r></w:p>"#
        ),
        row1 = row1,
        row2 = row2,
    )
}

#[test]
fn a_table_inside_a_textbox_renders_its_cell_lines_in_the_box() {
    let dir = TempDir::new("txbx-table");
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&table_pict())
        .with_styles(&styles());
    let docx = dir.write("pict.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");

    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "a modeled textbox table is no fallback reason"
    );
    assert_eq!(composed.document.pages.len(), 1);

    let boxes = &composed.document.pages[0].textboxes;
    assert_eq!(boxes.len(), 1, "the textbox reaches the render document");
    let textbox = &boxes[0];

    // The four cell lines render inside the box (today the table
    // composes nothing and the box carries zero lines).
    let lines = &textbox.lines;
    assert_eq!(
        lines.len(),
        4,
        "the 2x2 table renders one line per cell, got {}",
        lines.len()
    );
    for (index, line) in lines.iter().enumerate() {
        assert!(
            !line.runs.is_empty() && !line.runs[0].glyphs.is_empty(),
            "the cell line {index} carries composed glyphs"
        );
    }

    // The grid geometry: two columns at two distinct x origins, two
    // rows at two distinct baselines - all inside the box.
    let x0 = lines[0].runs[0].x_tw.get();
    let x1 = lines[1].runs[0].x_tw.get();
    assert!(
        x1 > x0,
        "the second column starts right of the first ({x0} vs {x1})"
    );
    let row0 = lines[0].baseline_tw.get();
    let row1 = lines[2].baseline_tw.get();
    assert!(
        row1 > row0,
        "the second row sits below the first ({row0} vs {row1})"
    );
    for line in lines {
        let baseline = line.baseline_tw.get();
        assert!(
            baseline > 0 && baseline < textbox.height_tw.get(),
            "the cell baseline {baseline} sits inside the {}tw box",
            textbox.height_tw.get()
        );
        let x = line.runs[0].x_tw.get();
        assert!(
            x >= 0 && x < textbox.width_tw.get(),
            "the cell line origin {x} sits inside the {}tw box",
            textbox.width_tw.get()
        );
    }
    assert_eq!(
        lines[1].baseline_tw.get(),
        row0,
        "the cells of one row share the baseline"
    );
}

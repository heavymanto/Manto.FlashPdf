// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-CONDORDER (R-44, `sonda306.py` and `sonda307.py`): when several
//! `w:tblStylePr` conditions cover a cell, each run property reads the
//! first one that declares it - row, column, vertical band, horizontal
//! band. A band skips the rows or columns an active condition owns, and
//! the only row or column of a table is never its last.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The conditions, each with the letter its color stands for.
const KINDS: [(&str, char); 8] = [
    ("firstRow", 'R'),
    ("lastRow", 'r'),
    ("firstCol", 'C'),
    ("lastCol", 'c'),
    ("band1Vert", 'V'),
    ("band2Vert", 'v'),
    ("band1Horz", 'H'),
    ("band2Horz", 'h'),
];

fn styles(conditions: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:styleId="T"><w:name w:val="T"/>{}</w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS,
        conditions
    )
}

fn condition(kind: &str, rpr: &str) -> String {
    format!(r#"<w:tblStylePr w:type="{kind}"><w:rPr>{rpr}</w:rPr></w:tblStylePr>"#)
}

/// Composes a table; `look` lists the attributes that are on.
fn compose(name: &str, conditions: &str, look: &[&str], size: (usize, usize)) -> engine::Composed {
    let dir = TempDir::new(name);
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    for subfamily in ["Bold", "Italic"] {
        let mut face = FaceSpec::probe();
        face.subfamily = subfamily.to_owned();
        dir.write(&format!("Probe{subfamily}.ttf"), &ttf(&face));
    }
    let flags: String = [
        "firstRow",
        "lastRow",
        "firstColumn",
        "lastColumn",
        "noHBand",
        "noVBand",
    ]
    .iter()
    .map(|flag| format!(r#" w:{flag}="{}""#, u8::from(look.contains(flag))))
    .collect();
    let cell = r#"<w:tc><w:tcPr><w:tcW w:w="1500" w:type="dxa"/></w:tcPr><w:p><w:r><w:t>aa</w:t></w:r></w:p></w:tc>"#;
    let body = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="T"/><w:tblW w:w="0" w:type="auto"/>"#,
            r#"<w:tblLook w:val="0000"{}/></w:tblPr><w:tblGrid>{}</w:tblGrid>{}</w:tbl>"#,
        ),
        flags,
        r#"<w:gridCol w:w="1500"/>"#.repeat(size.1),
        format!("<w:tr>{}</w:tr>", cell.repeat(size.1)).repeat(size.0)
    );
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&["Body text"])
                .with_extra_body(&body)
                .with_styles(&styles(conditions)),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn runs(composed: &engine::Composed) -> Vec<Vec<&engine::align::LineRun>> {
    let rows = composed.tables[0].rows.iter();
    rows.map(|row| {
        let cells = row.cells.iter();
        cells
            .map(|cell| &cell.paragraphs[0].lines[0].runs[0])
            .collect()
    })
    .collect()
}

/// Which condition colors each cell, one letter per cell.
fn grid(name: &str, declared: &str, look: &[&str], size: (usize, usize)) -> String {
    let conditions: String = (1..)
        .zip(KINDS)
        .filter(|(_, (_, letter))| declared.contains(*letter))
        .map(|(n, (kind, _))| condition(kind, &format!(r#"<w:color w:val="0000{:02X}"/>"#, n * 16)))
        .collect();
    let composed = compose(name, &conditions, look, size);
    let letter = |run: &&engine::align::LineRun| {
        let index = (run.color.b * 255.0 / 16.0).round() as usize;
        index.checked_sub(1).map_or('-', |i| KINDS[i].1)
    };
    let rows: Vec<String> = runs(&composed)
        .iter()
        .map(|row| row.iter().map(letter).collect())
        .collect();
    rows.join("/")
}

const EDGES: [&str; 4] = ["firstRow", "lastRow", "firstColumn", "lastColumn"];

#[test]
fn a_row_wins_over_a_column_and_a_column_over_the_bands() {
    let all = "RrCcVvHh";
    assert_eq!(
        grid("order-all", all, &EDGES, (4, 4)),
        "RRRR/CVvc/CVvc/rrrr"
    );
    // Without the vertical bands the horizontal ones show.
    assert_eq!(
        grid("order-h", "RrCcHh", &EDGES, (4, 4)),
        "RRRR/CHHc/Chhc/rrrr"
    );
    assert_eq!(grid("order-bands", all, &[], (2, 3)), "VvV/VvV");
}

#[test]
fn a_band_skips_the_rows_and_columns_of_an_active_condition() {
    // The look owns them even when the style declares nothing there.
    assert_eq!(grid("skip-v", "Vv", &EDGES, (3, 4)), "-Vv-/-Vv-/-Vv-");
    assert_eq!(grid("skip-h", "Hh", &EDGES, (4, 2)), "--/HH/hh/--");
}

#[test]
fn the_only_row_or_column_is_not_the_last() {
    assert_eq!(
        grid("only-row", "rV", &["lastRow", "noHBand"], (1, 2)),
        "V-"
    );
    assert_eq!(
        grid("only-col", "cH", &["lastColumn", "noVBand"], (2, 1)),
        "H/-"
    );
}

#[test]
fn an_undeclared_property_falls_through() {
    // The real L4-110: the first column switches off the bold it gets
    // from nowhere, and the first row keeps its own.
    let conditions =
        condition("firstRow", "<w:b/>") + &condition("firstCol", r#"<w:b w:val="0"/><w:i/>"#);
    let composed = compose("through", &conditions, &["firstRow", "firstColumn"], (2, 2));
    let runs = runs(&composed);
    let plain = runs[1][1].font;
    assert_ne!(runs[0][1].font, plain, "bold");
    assert_ne!(runs[1][0].font, plain, "italic");
    assert_ne!(runs[0][0].font, plain);
    assert_ne!(runs[0][0].font, runs[1][0].font, "bold and italic");
}

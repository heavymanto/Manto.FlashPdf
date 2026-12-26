// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Law L-EMPTYLABEL (R-05 par. 4.9, `sonda316.py` to `sonda319.py`): a
//! list level without text still opens its first line. The text starts
//! where the label would, `left - hanging` or `left + firstLine`, and the
//! separator serves from there: a tab always moves on, to the first stop
//! past the start; a space is one space; a bullet without text has no
//! separator. What a level leaves out of its indent is zero.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// Where the first and the second line start, from the text margin of a
/// page with a tab grid of 720 twips.
fn starts(level: &str, paragraph: &str, cell: bool) -> (i32, i32) {
    let dir = TempDir::new("empty-label");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let ns = support::W_NS;
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
        ),
        ns
    );
    let numbering = format!(
        concat!(
            r#"<w:numbering xmlns:w="{}"><w:abstractNum w:abstractNumId="5">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/>{}</w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="5"><w:abstractNumId w:val="5"/></w:num></w:numbering>"#,
        ),
        ns, level
    );
    let settings =
        format!(r#"<w:settings xmlns:w="{ns}"><w:defaultTabStop w:val="720"/></w:settings>"#);
    let text = "parola ".repeat(40);
    let mut body = format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="5"/></w:numPr>{}</w:pPr>"#,
            r#"<w:r><w:t>{}</w:t></w:r></w:p>"#,
        ),
        paragraph, text
    );
    if cell {
        body = format!(
            concat!(
                r#"<w:tbl><w:tblPr><w:tblW w:w="6000" w:type="dxa"/><w:tblLayout w:type="fixed"/>"#,
                r#"<w:tblCellMar><w:left w:w="0" w:type="dxa"/><w:right w:w="0" w:type="dxa"/>"#,
                r#"</w:tblCellMar></w:tblPr><w:tblGrid><w:gridCol w:w="6000"/></w:tblGrid>"#,
                r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="6000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
                r#"</w:tbl><w:p/>"#,
            ),
            body
        );
    }
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles)
        .with_numbering(&numbering)
        .with_settings(&settings);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    let mut runs: Vec<(i32, i32)> = page
        .lines
        .iter()
        .filter(|line| !line.runs.is_empty())
        .map(|line| (line.baseline_tw.get(), line.runs[0].x_tw.get() - 722))
        .collect();
    runs.sort_unstable();
    (runs[0].1, runs[1].1)
}

fn level(format: &str, extra: &str, ind: &str) -> String {
    format!(
        r#"<w:numFmt w:val="{format}"/>{extra}<w:lvlText w:val=""/><w:pPr><w:ind {ind}/></w:pPr>"#
    )
}

const FLAT: &str = r#"w:left="0" w:firstLine="0""#;
const HANGING: &str = r#"w:left="1000" w:hanging="400""#;

#[test]
fn the_tab_of_an_empty_label_moves_on() {
    for cell in [false, true] {
        for format in ["none", "decimal"] {
            let at = |ind: &str| starts(&level(format, "", ind), "", cell);
            assert_eq!(at(FLAT), (720, 0), "{format} {cell}");
            assert_eq!(at(r#"w:left="720" w:firstLine="0""#), (1440, 720));
            assert_eq!(at(r#"w:left="0" w:firstLine="300""#), (720, 0));
            assert_eq!(at(HANGING), (1000, 1000));
        }
    }
}

#[test]
fn the_stops_of_the_paragraph_and_its_indent_serve() {
    let flat = level("none", "", FLAT);
    let stop = r#"<w:tabs><w:tab w:val="left" w:pos="1200"/></w:tabs>"#;
    assert_eq!(starts(&flat, stop, false), (1200, 0));
    let own = r#"<w:ind w:left="200" w:firstLine="0"/>"#;
    assert_eq!(starts(&level("none", "", HANGING), own, false), (720, 200));
}

#[test]
fn the_other_separators_start_at_the_label() {
    for cell in [false, true] {
        let at = |format: &str, suffix: &str| {
            let suffix = format!(r#"<w:suff w:val="{suffix}"/>"#);
            starts(&level(format, &suffix, HANGING), "", cell)
        };
        assert_eq!(at("none", "nothing"), (600, 1000));
        // The probe space is 55 twips wide.
        assert_eq!(at("none", "space"), (655, 1000));
        assert_eq!(at("bullet", "tab"), (600, 1000));
    }
}

#[test]
fn a_level_without_indent_starts_at_the_margin() {
    let bare = r#"<w:numFmt w:val="none"/><w:lvlText w:val=""/>"#;
    assert_eq!(starts(bare, "", false), (720, 0));
}

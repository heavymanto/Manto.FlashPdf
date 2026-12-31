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
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-NUMSTOP: the tab behind a list number is an ordinary tab. It
//! lands on the first stop at or past the end of the number, among the
//! hanging indent's `left` and the stops the paragraph declares; the
//! default grid serves only when none of them is left. LibreOffice
//! probes `TMP\confronto\sonde\sonda35.py` ... `sonda39.py`; carrier
//! L5-227 (`w:firstLine="0"` with a stop at 853).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The probe face plus digits and period at 500/250 units (11 pt at
/// 1000 upem: 500 units = 110 tw, 250 = 55 tw - the decimal marker
/// "1." advances 165 tw).
fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
}

/// The fixture numbering of the L-NUMTAB-LEVEL matrix. Marker "1." =
/// 165 tw at 11 pt.
///
/// * abstract 50: the L4-090 carrier level (left 720, hanging 360).
/// * abstract 51: the L4-089 pin level (left 786 - NOT a grid
///   multiple at dts 720: the target must be the grid, never 786).
/// * abstract 52: the L4-084 shape level (left 720, hanging 360).
/// * abstract 53: the no-ind pin level (left 720, hanging 360).
/// * abstract 54: the max-pin level (left 360, hanging 360 - the
///   paragraph's own left sits above it).
/// * abstract 55: the spec-less pin level (left 720, hanging 360).
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="50">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="51">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="786" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="52">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="53">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="54">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="55">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="50"><w:abstractNumId w:val="50"/></w:num>"#,
            r#"<w:num w:numId="51"><w:abstractNumId w:val="51"/></w:num>"#,
            r#"<w:num w:numId="52"><w:abstractNumId w:val="52"/></w:num>"#,
            r#"<w:num w:numId="53"><w:abstractNumId w:val="53"/></w:num>"#,
            r#"<w:num w:numId="54"><w:abstractNumId w:val="54"/></w:num>"#,
            r#"<w:num w:numId="55"><w:abstractNumId w:val="55"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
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

/// One numbered paragraph with the caller's direct `w:ind` (or none).
fn numbered(num_id: u32, ind: Option<&str>, text: &str) -> String {
    let ind = ind.map(|xml| xml.to_string()).unwrap_or_default();
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="{}"/></w:numPr>{}"#,
            r#"</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        num_id, ind, text,
    )
}

/// `word/settings.xml` declaring the given defaultTabStop (the
/// damage-class docs declare 720).
fn settings_dts(dts: u32) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:settings xmlns:w="{}"><w:defaultTabStop w:val="{}"/></w:settings>"#,
        ),
        support::W_NS,
        dts,
    )
}

fn compose(dir: &TempDir, body: String) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&marker_face()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
                .with_styles(&styles())
                .with_numbering(&numbering())
                .with_settings(&settings_dts(720)),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The (marker x, first text x) of the paragraph's first line, in
/// absolute page twips (A4, margins 720: the filo sits at 720, the
/// emission adds the T22g bias +2).
fn first_line_geometry(composed: &engine::Composed) -> (i32, i32) {
    let line = &composed.document.pages[0].lines[0];
    assert!(
        line.runs.len() >= 2,
        "marker + text runs expected: {:?}",
        line.runs.len()
    );
    (line.runs[0].x_tw.get(), line.runs[1].x_tw.get())
}

/// Where the text starts, from the text margin.
fn text_x(num_id: u32, ind: &str, stops: &[i32]) -> i32 {
    let stops: String = stops
        .iter()
        .map(|pos| format!(r#"<w:tab w:val="left" w:pos="{pos}"/>"#))
        .collect();
    let dir = TempDir::new("number-stops");
    let extra = format!("<w:tabs>{stops}</w:tabs>{ind}");
    first_line_geometry(&compose(&dir, numbered(num_id, Some(&extra), "alpha"))).1 - 722
}

const FIRST_LINE: &str = r#"<w:ind w:left="600" w:firstLine="0"/>"#;
const HANGING: &str = r#"<w:ind w:left="600" w:hanging="100"/>"#;

#[test]
fn a_first_line_number_reads_the_declared_stops() {
    // The number ends at 765.
    assert_eq!(text_x(50, FIRST_LINE, &[853]), 853);
    assert_eq!(text_x(50, FIRST_LINE, &[765]), 765);
    assert_eq!(text_x(50, FIRST_LINE, &[500, 900]), 900);
    assert_eq!(text_x(50, FIRST_LINE, &[1700]), 1700, "past the grid");
    assert_eq!(text_x(50, FIRST_LINE, &[700]), 1440, "the grid is left");
}

#[test]
fn a_hanging_number_reads_the_nearest_of_left_and_stops() {
    // The number ends at 665, past `left`.
    assert_eq!(text_x(50, HANGING, &[853]), 853);
    assert_eq!(text_x(50, HANGING, &[1700]), 1700);
    // It ends at 365: `left` 600 is a stop too.
    let fits = r#"<w:ind w:left="600" w:hanging="400"/>"#;
    assert_eq!(text_x(50, fits, &[853]), 600);
    assert_eq!(text_x(50, fits, &[400]), 400);
}

/// L-NEGGRID (R-24): a number that ends left of the margin puts its text on
/// the margin. LibreOffice probe `sonda666.py`; carrier L5-147.
#[test]
fn a_number_left_of_the_margin_stops_on_the_margin() {
    let left = |tw: i32| format!(r#"<w:ind w:left="{tw}" w:firstLine="0"/>"#);
    assert_eq!(text_x(50, &left(-270), &[]), 0);
    assert_eq!(text_x(50, &left(-600), &[]), 0);
    assert_eq!(text_x(50, &left(-100), &[]), 720, "it ends past the margin");
    assert_eq!(text_x(50, &left(-600), &[-90]), -90);
}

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

//! L-CELLMARK (G3 campaign, law 6 of the wrap verbale
//! `TMP\g3\diag-wrap\verbale.md`): a paragraph with `w:numPr` inside
//! a `w:tc` renders its numbering marker - the same T16c/T28i
//! machinery the body walks (the shaped level text in the hanging
//! zone, the level's rPr font and size, the counting formats
//! advancing the SHARED document counters, the honest reason for
//! every non-counting format). The engine today renders no marker
//! at all inside cells (a declared pre-existing lacuna of T28l) -
//! the real L2-022 checklists lose their Wingdings bullets (the
//! verbale's probes v1-v4 excluded the glyph, the font and the
//! numFmt: it is the CELL PATH).
//!
//! The level geometry applies inside the cell as in the body (the
//! T16b mirror): the thread left is the level `left`, the marker
//! sits at `left - hanging`, the text lands on the numbering pen.
//! The shared-counter semantics (a cell paragraph counting in the
//! body's own sequence, document order) is the natural mirror of
//! the body law - declared unmeasured on the golden (the six
//! carrier documents are bullets, no counters).
//!
//! Probe face at 11 pt: A = 176 tw. The one-cell table (grid 9000,
//! Tabellanormale, tblInd 0, cellMar 108) places its border edge at
//! 612 (the mode-14 law T28j L4: the fixture carries no settings.xml
//! compatSetting, so the edge is `filo 720 + tblInd 0 - cellMar
//! 108`) and its content box at 720; a level-0 paragraph (left 720)
//! boxes at 1440.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The marker face: the probe plus the digits and the period.
fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
}

/// The dedicated level face (T28i law B2): the literal bullet glyph.
fn level_face() -> FaceSpec {
    let mut face = FaceSpec {
        family: "MarkerFace".to_string(),
        ..FaceSpec::probe()
    };
    face = face.with_glyph('o', 500);
    face.with_glyph('\u{2022}', 400)
}

/// abstractNum 9 counts in decimal (left 720, hanging 720, "%1.");
/// abstractNum 8 is the DDS1-shaped bullet (the level's rPr font
/// and size); abstractNum 7 is a non-counting format (ordinal).
fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="9">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="8">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="o"/>"#,
            r#"<w:lvlJc w:val="left"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"<w:rPr><w:rFonts w:ascii="MarkerFace" w:hAnsi="MarkerFace"/>"#,
            r#"<w:sz w:val="18"/><w:szCs w:val="18"/></w:rPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="7">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="ordinal"/>"#,
            r#"<w:lvlText w:val="%1)"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="720"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="10"><w:abstractNumId w:val="9"/></w:num>"#,
            r#"<w:num w:numId="12"><w:abstractNumId w:val="8"/></w:num>"#,
            r#"<w:num w:numId="13"><w:abstractNumId w:val="7"/></w:num>"#,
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
            r#"<w:pPrDefault><w:pPr><w:spacing w:after="0" w:line="240" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"<w:style w:type="table" w:default="1" w:styleId="Tabellanormale">"#,
            r#"<w:name w:val="Normal Table"/>"#,
            r#"<w:tblPr><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblCellMar><w:top w:w="0" w:type="dxa"/>"#,
            r#"<w:left w:w="108" w:type="dxa"/>"#,
            r#"<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>"#,
            r#"</w:tblCellMar></w:tblPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One numbered cell paragraph with a probe run at 11 pt.
fn cell_para(num_id: u32, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="{}"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        num_id, text,
    )
}

/// A one-cell table carrying the caller's cell paragraphs.
fn cell_table(paras: &str) -> String {
    format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblStyle w:val="Tabellanormale"/>"#,
            r#"<w:tblW w:w="0" w:type="auto"/><w:tblLayout w:type="fixed"/></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="9000"/></w:tblGrid>"#,
            r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="9000" w:type="dxa"/></w:tcPr>"#,
            r#"{}"#,
            r#"</w:tc></w:tr></w:tbl><w:p><w:r><w:t>FINE</w:t></w:r></w:p>"#,
        ),
        paras,
    )
}

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&marker_face()));
    dir.write("Marker.ttf", &ttf(&level_face()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(body)
                .with_styles(&styles())
                .with_numbering(&numbering()),
        ),
    );
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

/// The glyph ids of the first run of `line`, in order.
fn first_run_ids(line: &pdf_out::RenderLine) -> Vec<u16> {
    line.runs[0].glyphs.iter().map(|glyph| glyph.id).collect()
}

/// The decision reasons as "Debug-of-feature@location" strings.
fn reasons(composed: &engine::Composed) -> Vec<String> {
    match &composed.decision {
        FallbackDecision::Convert => Vec::new(),
        FallbackDecision::Fallback(list) => list
            .iter()
            .map(|reason| format!("{:?}@{}", reason.feature, reason.location))
            .collect(),
    }
}

#[test]
fn cell_bullet_renders_its_marker() {
    // The law: the cell's numbered paragraph carries the T16c/T28i
    // marker - the level's rPr face and size (MarkerFace 9 pt), the
    // literal 'o' glyph, at `left - hanging` from the numbering pen
    // box. The cell content box sits at 720 (the border edge at 612
    // - the mode-14 T28j L4 law, `filo 720 + tblInd 0 - cellMar
    // 108` - plus the 108 cell margin), the level-0 thread at
    // 720 + 720 = 1440: the marker at 1440 - 360 + 2 = 1082, the
    // text on the tab pen at 1442.
    let dir = TempDir::new("cellmark-bullet");
    let composed = compose(&dir, &cell_table(&cell_para(12, "voce uno")));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2, "the marker run precedes the text run");
    let (marker, text) = (&line.runs[0], &line.runs[1]);
    assert_eq!(marker.size_pt, 9.0, "the level's rPr size");
    assert_ne!(marker.font, text.font, "the level's rPr face");
    let o = glyph_id(&level_face(), 'o').expect("the level face maps 'o'");
    assert_eq!(first_run_ids(line), vec![o]);
    assert_eq!(marker.x_tw.get(), 1082, "the hanging zone: 1440 - 360 + 2");
    assert_eq!(text.x_tw.get(), 1442, "the text lands on the numbering pen");
}

#[test]
fn cell_decimal_counts_in_document_order() {
    // The counting mirror: two numbered paragraphs in ONE cell
    // advance the shared counters - "1." then "2." (the body law,
    // document order). The level boxes at 1440, the marker at
    // 1440 - 720 + 2 = 722.
    let dir = TempDir::new("cellmark-decimal");
    let composed = compose(
        &dir,
        &cell_table(&(cell_para(10, "voce uno") + &cell_para(10, "voce due"))),
    );
    let lines = &composed.document.pages[0].lines;
    assert_eq!(lines.len(), 3, "two cell lines plus FINE");
    let face = marker_face();
    let period = glyph_id(&face, '.').expect("the face maps '.'");
    let one = glyph_id(&face, '1').expect("the face maps '1'");
    let two = glyph_id(&face, '2').expect("the face maps '2'");
    assert_eq!(first_run_ids(&lines[0]), vec![one, period]);
    assert_eq!(first_run_ids(&lines[1]), vec![two, period]);
    assert_eq!(lines[0].runs[0].x_tw.get(), 722);
    assert_eq!(lines[0].runs[1].x_tw.get(), 1442);
}

#[test]
fn cell_numbering_keeps_the_honest_reason() {
    // A non-counting format inside a cell keeps the honest reason
    // (the body law): the ordinal level renders no marker and
    // surfaces `numbering: ordinal` at the table's body location.
    let dir = TempDir::new("cellmark-ordinal");
    let composed = compose(&dir, &cell_table(&cell_para(13, "voce")));
    assert!(
        reasons(&composed).contains(&"Other(\"numbering: ordinal\")@body[0]".to_string()),
        "the honest reason surfaces at the table's location, got {:?}",
        reasons(&composed)
    );
}

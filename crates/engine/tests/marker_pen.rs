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

//! L1 tests of the numbering marker pen (law L-MARKPOS, G3 diag-c3
//! verbale par. 3.1 - the declared T28i follow-up): the marker pen
//! reads the paragraph's EFFECTIVE hanging, the direct `w:ind`
//! winning over the level's. The measured carriers (black-box,
//! `TMP\g3\markpos\passo0.py`):
//!
//! - L4-084 p2: margin 1134, direct `left=567 hanging=567`, level
//!   `left=720 hanging=360` - LO draws the bullet at the margin (567
//!   - 567 = 0), we drew it at 567 - 360 = 207 tw (+10.35 pt);
//! - L4-084 p4 (numId 6): direct `left=1134 hanging=425`, level
//!   hanging 360 - LO at 1134 - 425 = 709 tw, we at 774 (+3.25 pt);
//! - the text after the marker is ALREADY aligned in both engines
//!   (the L-NUMTAB pen stays at `left`), so only the marker moves.
//!
//! The delta is per-paragraph `(direct hanging - level hanging)`,
//! neither constant nor proportional - the falsification the verbale
//! asked for. Without a direct declaration the level hanging keeps
//! owning the pen (the T16c/T28i corpus law, pinned here). Census
//! `TMP\g3\markpos\census.py`: zero numbered paragraphs with a
//! direct `w:hanging` on the certified 128 park - byte-inert by
//! construction; 49/244 G3 carriers (`census_g3.py`).
//!
//! Probe face at 11 pt: a letter advances 110 tw; the section
//! margin is 720 tw.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, glyph_id, ttf};

/// The marker face: the probe plus the digits and the period, so the
/// decimal marker ("1.") shapes on the fixture itself.
fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
}

/// The fixture numbering: abstractNum 9 counts in decimal (left 720,
/// hanging 720, "%1."), abstractNum 8 is the carrier bullet shape
/// (left 720, hanging 360, literal "o" - the L4-084 levels).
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
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="10"><w:abstractNumId w:val="9"/></w:num>"#,
            r#"<w:num w:numId="12"><w:abstractNumId w:val="8"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

/// The fixture styles: docDefaults give the default run the probe
/// face at 11 pt and zero the paragraph spacing.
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
            r#"<w:style w:type="paragraph" w:styleId="Listed"><w:name w:val="Listed"/>"#,
            r#"<w:pPr><w:numPr><w:numId w:val="12"/></w:numPr>"#,
            r#"<w:ind w:left="1000" w:hanging="700"/></w:pPr></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// One numbered paragraph with the caller's direct `w:ind` and a
/// probe run at 11 pt.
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

/// Composes `body` with the fixture faces, styles and numbering.
fn compose(dir: &TempDir, body: String) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&marker_face()));
    let docx = dir.write(
        "input.docx",
        &docx_bytes(
            &DocxSpec::a4(&[])
                .with_extra_body(&body)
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

#[test]
fn direct_hanging_owns_the_marker_pen() {
    // L-MARKPOS, the L4-084 p2 carrier: direct `left=567
    // hanging=567` over the bullet level (left 720, hanging 360).
    // The thread keeps the direct left (the text stays at 720 + 567
    // + 2 = 1289, the L-NUMTAB pen at `left`) while the marker pen
    // reads the DIRECT hanging: 720 + 567 - 567 + 2 = 722, the
    // margin (LO draws the bullet at x 56.80 = the margin + the
    // glyph bearing). The level's 360 would put it at 929.
    let dir = TempDir::new("markpos-full");
    let composed = compose(
        &dir,
        numbered(
            12,
            Some(r#"<w:ind w:left="567" w:hanging="567"/>"#),
            "Alpha beta",
        ),
    );
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2, "the marker run precedes the text run");
    let (marker, text) = (&line.runs[0], &line.runs[1]);
    let o = glyph_id(&marker_face(), 'o').expect("the face maps 'o'");
    assert_eq!(
        marker
            .glyphs
            .iter()
            .map(|glyph| glyph.id)
            .collect::<Vec<_>>(),
        vec![o],
        "the literal bullet marker"
    );
    assert_eq!(
        marker.x_tw.get(),
        722,
        "the pen at left - DIRECT hanging + 2"
    );
    assert_eq!(text.x_tw.get(), 1289, "the text stays on the L-NUMTAB pen");
}

#[test]
fn direct_hanging_smaller_than_left_keeps_the_zone_offset() {
    // The L4-084 p4 carrier (numId 6): direct `left=1134
    // hanging=425` over the same level shape - the marker at
    // 720 + 1134 - 425 + 2 = 1431 (LO 92.25 pt on the 56.70
    // margin), the level's 360 would put it at 1496. The text
    // stays at 720 + 1134 + 2 = 1856.
    let dir = TempDir::new("markpos-partial");
    let composed = compose(
        &dir,
        numbered(
            12,
            Some(r#"<w:ind w:left="1134" w:hanging="425"/>"#),
            "Alpha beta",
        ),
    );
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2, "the marker run precedes the text run");
    let (marker, text) = (&line.runs[0], &line.runs[1]);
    assert_eq!(
        marker.x_tw.get(),
        1431,
        "the pen at left - DIRECT hanging + 2"
    );
    assert_eq!(text.x_tw.get(), 1856, "the text stays on the L-NUMTAB pen");
}

#[test]
fn level_hanging_owns_the_pen_without_a_direct_declaration() {
    // The pin (T16c/T28i, the corpus shape): a numbered paragraph
    // with NO direct `w:ind` keeps the level geometry - the decimal
    // marker at 720 + 720 - 720 + 2 = 722, the text at 720 + 720 +
    // 2 = 1442. The corpus decimal markers do not move.
    let dir = TempDir::new("markpos-level");
    let composed = compose(&dir, numbered(10, None, "Alpha beta"));
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(line.runs.len(), 2, "the marker run precedes the text run");
    let (marker, text) = (&line.runs[0], &line.runs[1]);
    let one = glyph_id(&marker_face(), '1').expect("the face maps '1'");
    let period = glyph_id(&marker_face(), '.').expect("the face maps '.'");
    assert_eq!(
        marker
            .glyphs
            .iter()
            .map(|glyph| glyph.id)
            .collect::<Vec<_>>(),
        vec![one, period],
        "the decimal marker"
    );
    assert_eq!(marker.x_tw.get(), 722, "the level hanging zone");
    assert_eq!(text.x_tw.get(), 1442, "the text on the level left");
}

/// L-LISTIND (R-05 par. 4.7): the style that carries the list owns both
/// the text and the marker, 1000 and 1000 - 700, over the level's
/// 720/360 - in the body and in a cell alike.
#[test]
fn the_list_style_owns_the_marker_pen() {
    let listed = concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="Listed"/></w:pPr>"#,
        r#"<w:r><w:t>Alpha</w:t></w:r></w:p>"#,
    );
    let pens = |name: &str, body: String| {
        let composed = compose(&TempDir::new(name), body);
        let line = composed.document.pages[0]
            .lines
            .iter()
            .find(|line| line.runs.len() == 2)
            .expect("a marker and its text");
        (line.runs[0].x_tw.get(), line.runs[1].x_tw.get())
    };
    assert_eq!(pens("listind-body", listed.to_string()), (1022, 1722));
    let table = format!(
        concat!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/><w:tblInd w:w="0" w:type="dxa"/>"#,
            r#"<w:tblLayout w:type="fixed"/><w:tblCellMar><w:left w:w="0" w:type="dxa"/>"#,
            r#"<w:right w:w="0" w:type="dxa"/></w:tblCellMar></w:tblPr>"#,
            r#"<w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr>"#,
            r#"<w:tcW w:w="4000" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr></w:tbl><w:p/>"#,
        ),
        listed
    );
    assert_eq!(pens("listind-cell", table), (1022, 1722), "in a cell");
}

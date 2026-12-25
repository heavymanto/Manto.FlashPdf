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
// License along with this program.
// <https://www.gnu.org/licenses/>.

//! L1 tests of the numbering marker's font chain (G3, law
//! L-MARKER-CHAIN, `TMP\g3\diag-render\verbale.md` legge L5; the
//! emendamento congiunto T28i/T28m). When the numbering level
//! declares no `rPr` (no rFonts / sz / b), the marker inherits from
//! the paragraph MARK chain - `w:pPr/w:rPr` > the paragraph style >
//! docDefaults, the same chain as the pilcrow (T28m M1). The probes:
//!
//! - L5-223 "Visibility and awareness raising": the pPr/rPr declares
//!   Arial + bold, the decimal level carries no rPr - LibreOffice
//!   renders the marker "1." as Arial-BoldMT 12 (we rendered
//!   TimesNewRomanPSMT regular);
//! - L1-013: the pPr/rPr declares sz 22 (11 pt), the Symbol bullet
//!   level carries no sz - LibreOffice renders the bullet at 11.0
//!   (we rendered 12.0, and the marker metrics join the R-02 line
//!   box, T28v).
//!
//! Hermetic faces: Probe (A 176 / D 44 / single 220 at 11 pt) and
//! MarkFace-Bold (hhea 1000/-300: A 220 / D 66 at 11 pt), so the
//! marker's face and size are readable from the merged line box.

mod support;

use engine::{Composed, Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The bold cut of the marker face: hhea 1000/-300, so at 11 pt the
/// marker's A = 220 tw against the text's 176 (the readable merge of
/// T28v) and its selection needs the bold style bit.
fn mark_face() -> FaceSpec {
    let mut face = FaceSpec {
        family: "MarkFace".to_string(),
        subfamily: "Bold".to_string(),
        ..FaceSpec::probe()
    };
    face.hhea = (1000, -300, 0);
    face = face.with_glyph('1', 500);
    face.with_glyph('.', 250)
}

/// The probe face plus the bullet glyph (the no-rPr level shapes its
/// marker on the default face - the pilcrow pattern).
fn probe_face() -> FaceSpec {
    FaceSpec::probe().with_glyph('\u{2022}', 400)
}

fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="7">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:abstractNum w:abstractNumId="8">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/>"#,
            r#"<w:lvlText w:val="•"/>"#,
            r#"<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>"#,
            r#"</w:lvl></w:abstractNum>"#,
            r#"<w:num w:numId="17"><w:abstractNumId w:val="7"/></w:num>"#,
            r#"<w:num w:numId="18"><w:abstractNumId w:val="8"/></w:num>"#,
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

/// One numbered paragraph: `mark_rpr` is the `w:pPr/w:rPr` content
/// (the paragraph MARK), the text runs in Probe 11 pt.
fn numbered(num_id: u32, mark_rpr: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="{}"/></w:numPr>"#,
            r#"<w:rPr>{}</w:rPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t>{}</w:t></w:r></w:p>"#,
        ),
        num_id, mark_rpr, text,
    )
}

fn compose(dir: &TempDir, body: &str) -> Composed {
    dir.write("Probe.ttf", &ttf(&probe_face()));
    dir.write("MarkFace.ttf", &ttf(&mark_face()));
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

#[test]
fn the_marker_inherits_the_mark_family_and_bold() {
    // The L5-223 shape: the pPr/rPr declares the family and bold, the
    // decimal level carries no rPr - the marker "1." shapes on
    // MarkFace-Bold at the chain's 11 pt. The T28v merge reads the
    // marker's ascent (220): the line anchors at 720 + 220 = 940.
    let dir = TempDir::new("marker-chain-family");
    let composed = compose(
        &dir,
        &numbered(
            17,
            r#"<w:rFonts w:ascii="MarkFace" w:hAnsi="MarkFace"/><w:b/>"#,
            "Alpha",
        ),
    );
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(
        line.baseline_tw.get(),
        940,
        "the marker's own face metrics join the line box"
    );
    assert!(
        !line.runs.is_empty(),
        "the marker run leads the line (the T16c prefix)"
    );
    let fonts = &composed.document.fonts;
    let marker = &line.runs[0];
    assert!(
        fonts[marker.font].name.contains("MarkFace"),
        "the marker shapes on the mark's family (got {})",
        fonts[marker.font].name
    );
    assert_eq!(marker.size_pt, 11.0, "the size comes from the chain");
    let text = &line.runs[1];
    assert!(
        fonts[text.font].name.contains("Probe"),
        "the text run keeps its own face (got {})",
        fonts[text.font].name
    );
}

#[test]
fn the_marker_inherits_the_mark_size() {
    // The L1-013 shape: the pPr/rPr declares sz 44 (22 pt), the
    // bullet level carries no sz - the marker "•" shapes on the
    // chain family at 22 pt, its ascent (352) leading the line:
    // 720 + 352 = 1072.
    let dir = TempDir::new("marker-chain-size");
    let composed = compose(
        &dir,
        &numbered(18, r#"<w:sz w:val="44"/><w:szCs w:val="44"/>"#, "Beta"),
    );
    let line = &composed.document.pages[0].lines[0];
    assert_eq!(
        line.baseline_tw.get(),
        1072,
        "the marker's 22 pt ascent leads the line box"
    );
    let marker = &line.runs[0];
    assert_eq!(marker.size_pt, 22.0, "the marker size is the mark's");
    let fonts = &composed.document.fonts;
    assert!(
        fonts[marker.font].name.contains("Probe"),
        "the family still comes from the chain (got {})",
        fonts[marker.font].name
    );
}

#[test]
fn the_level_styles_the_marker_over_the_mark() {
    // L-MARKSTYLE (probe `TMP\\confronto\\sonde\\sonda134.py`): bold and
    // color of the level win over the paragraph mark, which fills the rest.
    let marker = |level: &str, mark: &str| {
        let dir = TempDir::new("marker-chain-level");
        dir.write("Probe.ttf", &ttf(&probe_face()));
        let bold = FaceSpec {
            subfamily: "Bold".to_string(),
            ..probe_face()
        };
        dir.write("ProbeBold.ttf", &ttf(&bold));
        let level = format!(r#"<w:lvlText w:val="%1."/><w:rPr>{level}</w:rPr>"#);
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&numbered(17, mark, "Alpha"))
            .with_styles(&styles())
            .with_numbering(&numbering().replace(r#"<w:lvlText w:val="%1."/>"#, &level));
        let docx = dir.write("input.docx", &docx_bytes(&spec));
        let composed = Engine::new(&EngineOptions {
            fonts: font_config(&dir),
        })
        .expect("the hermetic engine builds")
        .compose(&docx)
        .expect("the fixture composes");
        let run = &composed.document.pages[0].lines[0].runs[0];
        let ink = [run.color.r, run.color.g, run.color.b].map(|v| (v * 255.0).round() as u8);
        (composed.document.fonts[run.font].name.contains("Bold"), ink)
    };
    let red = r#"<w:color w:val="FF0000"/>"#;
    let blue = r#"<w:color w:val="0000FF"/>"#;
    let auto = r#"<w:color w:val="auto"/>"#;
    assert_eq!(marker(red, blue), (false, [255, 0, 0]));
    assert_eq!(marker("", blue), (false, [0, 0, 255]));
    assert_eq!(marker(auto, blue), (false, [0, 0, 0]));
    assert_eq!(marker("<w:b/>", blue), (true, [0, 0, 255]));
    assert_eq!(marker(r#"<w:b w:val="0"/>"#, "<w:b/>"), (false, [0, 0, 0]));
}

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

//! L1 tests of the level-declared numbering tab stop (law
//! L-NUMTAB-STOP, DOCX-NEW diag-130, probes `TMP\diag-130\probe\`):
//! a level `w:pPr/w:tabs/w:tab w:val="num" w:pos="720"` over a level
//! filo of 864 puts the text after a short marker at the stop 720
//! (measured x108,1), not at the default grid (x115,3). A marker
//! whose pen passes the stop falls back to the grid law unchanged.

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn marker_face() -> FaceSpec {
    let mut face = FaceSpec::probe();
    for digit in "123456789".chars() {
        face = face.with_glyph(digit, 500);
    }
    face.with_glyph('.', 250)
}

fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="60">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:tabs><w:tab w:val="num" w:pos="720"/></w:tabs>"#,
            r#"<w:ind w:left="864" w:hanging="504"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="60"><w:abstractNumId w:val="60"/></w:num>"#,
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

fn numbered(text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="60"/></w:numPr></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        text,
    )
}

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

fn first_line_geometry(composed: &engine::Composed) -> (i32, i32) {
    let line = &composed.document.pages[0].lines[0];
    assert!(
        line.runs.len() >= 2,
        "marker + text runs expected: {:?}",
        line.runs.len()
    );
    (line.runs[0].x_tw.get(), line.runs[1].x_tw.get())
}

#[test]
fn short_marker_lands_on_the_level_num_stop() {
    // Law L-NUMTAB-STOP (probe Q5/R-s1200, measured): the marker "1."
    // ends well before the stop 720 (< filo 864): the text lands on
    // the stop 720 (+ T22g bias 2 + margin 720 = 1442), not on the
    // default grid 1440+2.
    let dir = TempDir::new("numtab-stop-short");
    let composed = compose(&dir, numbered("alpha"));
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the fixture converts: {composed:?}"
    );
    assert_eq!(first_line_geometry(&composed), (1082, 1442));
}

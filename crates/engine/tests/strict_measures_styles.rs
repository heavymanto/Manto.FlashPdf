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

//! L1 pin of the L-UMASURE extension to the styles and numbering
//! parts (DOCX-NEW causa 7): the strict-OOXML documents write their
//! universal measures (`8pt`, `12.95pt`, `36pt`) in `word/styles.xml`
//! and `word/numbering.xml` too - the docDefaults spacing, the
//! `w:tblCellMar` sides (with the strict `w:start` synonym) and the
//! numbering level geometry. The whole chain reads the shared
//! `mantoconvert_units::Twips::parse_measure` (verified end-to-end
//! on the real L5-77; this pins the law hermetically).

mod support;

use engine::{Engine, EngineOptions, FallbackDecision};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

fn styles() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:pPrDefault><w:pPr>"#,
            r#"<w:spacing w:after="8pt" w:line="12.95pt" w:lineRule="auto"/>"#,
            r#"</w:pPr></w:pPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

fn numbering() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0"?><w:numbering xmlns:w="{}">"#,
            r#"<w:abstractNum w:abstractNumId="40">"#,
            r#"<w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/>"#,
            r#"<w:lvlText w:val="%1."/>"#,
            r#"<w:pPr><w:ind w:start="36pt" w:hanging="18pt"/></w:pPr></w:lvl>"#,
            r#"</w:abstractNum>"#,
            r#"<w:num w:numId="41"><w:abstractNumId w:val="40"/></w:num>"#,
            r#"</w:numbering>"#,
        ),
        support::W_NS
    )
}

#[test]
fn strict_measures_flow_through_styles_and_numbering() {
    // docDefaults after = 8pt (160 tw) and line 12.95pt auto (259
    // tw -> 259/240 = 1.07917); the numbering level boxes at
    // start/left 36pt (720 tw) with an 18pt (360 tw) hanging: the
    // first line of a numbered paragraph carries the marker at
    // 720 - 360 = 360 tw over the section margin (720) + the T22g
    // bias (2) = 722, the content at 1442. The document converts:
    // the suffixed styles and numbering are no parse error and no
    // honest reason.
    let dir = TempDir::new("strict-measures-styles");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = concat!(
        r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="41"/></w:numPr></w:pPr>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
        r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
        r#"<w:t>Corpo</w:t></w:r></w:p>"#,
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles())
        .with_numbering(&numbering())
        .with_extra_body(body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the strict styles compose");
    assert_eq!(
        composed.decision,
        FallbackDecision::Convert,
        "the suffixed styles and numbering carry no reason: {composed:?}"
    );
    let page = &composed.document.pages[0];
    let line = &page.lines[0];
    // The docDefaults line 12.95pt auto = Multiple(1.0792): the
    // multiple scales the ADVANCE between lines (R-02), the first
    // line still anchors at the ascent - the baseline is the plain
    // 720 + 176 = 896. (Fixture correction at RED: the first draft
    // expected the multiple to push the first baseline down; the
    // law keeps the first line at the top.)
    assert_eq!(
        line.baseline_tw.get(),
        896,
        "the first line anchors at the ascent"
    );
    // The numbered first line: the level boxes at start/left 36pt
    // (720 tw over the margin = 1440), the marker in the 18pt
    // (360 tw) hanging zone below it (the T16 law: x0 - hanging,
    // the T22g +2 bias), the content at the level left.
    assert_eq!(line.runs.len(), 2, "the marker and the text");
    assert_eq!(
        line.runs[0].x_tw.get(),
        1082,
        "the marker at left - hanging"
    );
    assert_eq!(
        line.runs[1].x_tw.get(),
        1442,
        "the content at the level left"
    );
}

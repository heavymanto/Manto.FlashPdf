// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3,
// as published by the Free Software Foundation.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-DIAG-166: the merged-budget acceptance of a graft reads the POST's
//! FIRST line, not the whole post. A justified paragraph whose inline
//! zone is followed by a post that WRAPS keeps the post's first line on
//! the zone's line when that line fits the merged budget - as LibreOffice
//! does (L6-240 p2: «...marginalized. Estimators» stays on one line).
//! The wrapped remainder re-breaks naturally.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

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

#[test]
fn the_post_first_line_fits_the_merged_budget_and_the_rest_wraps() {
    // Scenario A of the L6-240 probe: a justified paragraph, a pre, an
    // inline zone, then a post long enough to wrap onto a second line.
    // The first post line fits the merged budget (pre spaces count), so
    // it stays on the zone's line; the remainder wraps naturally.
    let dir = TempDir::new("graft-first-line-budget");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    dir.write("LiberationSerif-Italic.ttf", &ttf(&FaceSpec::math_italic()));
    dir.write("LiberationSerif.ttf", &ttf(&FaceSpec::math_regular()));
    let post = "B ".repeat(60);
    let body = format!(
        concat!(
            r#"<w:p><w:pPr><w:jc w:val="both"/></w:pPr>"#,
            r#"<w:r><w:t xml:space="preserve">A A A A A A A A A A</w:t></w:r>"#,
            r#"<m:oMath><m:r><m:t>a</m:t></m:r></m:oMath>"#,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
        ),
        post
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&body)
        .with_styles(&styles())
        .with_settings(&settings_compat15())
        .with_sectpr(concat!(
            r#"<w:sectPr><w:pgSz w:w="3440" w:h="16838"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ));
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    assert!(
        page.lines.len() >= 2,
        "the post wraps: {}",
        page.lines.len()
    );
    assert_eq!(page.lines[0].math.len(), 1, "the zone rides the first line");
    assert!(
        page.lines[0].math[0].graft.is_some(),
        "the zone is grafted onto the post's first line"
    );
}

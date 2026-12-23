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

//! L1 test of the two-line 28 pt title followed by a body paragraph that
//! opens with a bare `w:br` (L-SSIM-002, the re-hunt of L1-002 page 1).
//! The title and the body run in a face with Arial's real vertical
//! metrics (hhea 1854/-434/67 over 2048 units), so the title's line
//! descent and the body's line ascent are the real ones.
//!
//! Golden master (LibreOffice): the first body line sits 29,85 pt below
//! the second title line. Our engine measured 31,00 pt on the real
//! document, a 1,15 pt excess that drags the rest of page 1 down.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const PAGE_W: i32 = 5000;

fn arial_metrics_face() -> FaceSpec {
    {
        let mut f = FaceSpec::probe();
        f.hhea = (1854, -434, 67);
        f.units_per_em = 2048;
        f
    }
}

const RPR_TITLE: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="56"/><w:szCs w:val="56"/></w:rPr>"#
);

const RPR_BODY: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="24"/><w:szCs w:val="24"/></w:rPr>"#
);

fn title_and_body() -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:spacing w:before="0" w:line="240" w:lineRule="auto"/>{t}</w:pPr>"#,
            r#"<w:r>{t}<w:br/></w:r><w:r>{t}<w:t>Checklist first</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/><w:spacing w:before="0" w:line="240" w:lineRule="auto"/>{t}</w:pPr>"#,
            r#"<w:r>{t}<w:br/></w:r><w:r>{t}<w:t>Checklist second line</w:t></w:r></w:p>"#,
            r#"<w:p><w:pPr><w:spacing w:after="300" w:line="240" w:lineRule="auto"/>{b}</w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/></w:rPr><w:br/></w:r><w:r>{b}<w:t xml:space="preserve">aaaaaa</w:t></w:r></w:p>"#,
        ),
        t = RPR_TITLE,
        b = RPR_BODY,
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

fn compose(dir: &TempDir, body: &str) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&arial_metrics_face()));
    let mut spec = DocxSpec::a4(&[])
        .with_extra_body(body)
        .with_styles(&styles());
    spec.page = (PAGE_W, 16838);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn title_to_body_distance_matches_the_golden() {
    let dir = TempDir::new("title-arial");
    let composed = compose(&dir, &title_and_body());
    let lines = &composed.document.pages[0].lines;

    let title2 = lines[lines.len() - 3].baseline_tw.get();
    let body = lines[lines.len() - 1].baseline_tw.get();
    // Golden (LibreOffice): 29,85 pt = 597 tw.
    assert_eq!(body - title2, 597);
}

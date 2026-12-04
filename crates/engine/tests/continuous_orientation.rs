// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! N2-4 law L-WT7 (the L5-108 regression, probe `sonda_landscape.py`):
//! a continuous section whose page FORMAT differs from the previous
//! section's - a `w:pgSz` change, the landscape rotations of the
//! direzione-testo documents - BREAKS the page in the golden master.
//! The engine degrades the break kind to next-page there; the layout
//! never sees a page-format change on a continuous flow.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const RPR: &str = concat!(
    r#"<w:rPr><w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
    r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#
);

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

/// Section A: portrait, closed inline by a continuous sectPr of the
/// same format (inert on section A). Section B: landscape, the final
/// sectPr carries continuous - the passage A->B changes the page
/// format.
fn spec() -> DocxSpec {
    let sect_a = concat!(
        r#"<w:sectPr><w:type w:val="continuous"/>"#,
        r#"<w:pgSz w:w="11906" w:h="16838"/>"#,
        r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
        r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
    );
    let body = format!(
        concat!(
            r#"<w:p><w:pPr>{}</w:pPr></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">uno</w:t></w:r></w:p>"#,
            r#"<w:p><w:r>{}<w:t xml:space="preserve">due</w:t></w:r></w:p>"#,
        ),
        sect_a, RPR, RPR
    );
    DocxSpec::a4(&["zero"])
        .with_styles(&styles())
        .with_extra_body(&body)
        .with_sectpr(concat!(
            r#"<w:sectPr><w:type w:val="continuous"/>"#,
            r#"<w:pgSz w:w="16838" w:h="11906" w:orient="landscape"/>"#,
            r#"<w:pgMar w:top="720" w:right="720" w:bottom="720" w:left="720""#,
            r#" w:header="360" w:footer="360" w:gutter="0"/></w:sectPr>"#,
        ))
}

fn compose(dir: &TempDir, spec: &DocxSpec) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn a_continuous_page_format_change_breaks_the_page() {
    // L-WT7: the landscape rotation breaks the continuous flow -
    // the document must carry two pages, not one.
    let dir = TempDir::new("continuous-landscape");
    let composed = compose(&dir, &spec());
    assert_eq!(
        composed.document.pages.len(),
        2,
        "a page-format change breaks the continuous flow (L5-108)"
    );
}

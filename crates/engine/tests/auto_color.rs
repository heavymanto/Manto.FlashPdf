// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-AUTOCOLOR (R-36): `w:color w:val="auto"` written on a run clears the
//! colour of its styles. Evidence: about thirty documents of the G3 corpus
//! (`TMP\\confronto\\sonde\\auto_diretto.py`).

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// The red channel of a run with `rpr` in a paragraph of the red style.
fn red(rpr: &str) -> f64 {
    let dir = TempDir::new("auto-color");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:styleId="Red"><w:name w:val="Red"/>"#,
            r#"<w:rPr><w:color w:val="FF0000"/></w:rPr></w:style>"#,
            r#"<w:style w:type="character" w:styleId="Link"><w:name w:val="Link"/>"#,
            r#"<w:rPr><w:color w:val="FF0000"/></w:rPr></w:style></w:styles>"#
        ),
        support::W_NS
    );
    let body = format!(
        r#"<w:p><w:pPr><w:pStyle w:val="Red"/></w:pPr><w:r><w:rPr>{rpr}</w:rPr><w:t>AB</w:t></w:r></w:p>"#
    );
    let spec = DocxSpec::a4(&[])
        .with_styles(&styles)
        .with_extra_body(&body);
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    composed.document.pages[0].lines[0].runs[0].color.r
}

#[test]
fn a_direct_auto_clears_the_colour_of_the_styles() {
    let auto = r#"<w:color w:val="auto"/>"#;
    assert_eq!(red(""), 1.0);
    assert_eq!(red(auto), 0.0);
    assert_eq!(red(&format!(r#"<w:rStyle w:val="Link"/>{auto}"#)), 0.0);
}

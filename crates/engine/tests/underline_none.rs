// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L-UNONE (R-01 D8): `w:u w:val="none"` switches off the underline a
//! style declares, on the run and on a derived style alike.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

/// Whether a run with `rpr` comes out underlined.
fn underlined(rpr: &str) -> bool {
    let dir = TempDir::new("underline-none");
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let body = format!(r#"<w:p><w:r><w:rPr>{rpr}</w:rPr><w:t>AB</w:t></w:r></w:p>"#);
    let styles = format!(
        concat!(
            r#"<w:styles xmlns:w="{}"><w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/><w:sz w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="character" w:styleId="Line"><w:name w:val="Line"/>"#,
            r#"<w:rPr><w:u w:val="single"/></w:rPr></w:style>"#,
            r#"<w:style w:type="character" w:styleId="Plain"><w:name w:val="Plain"/>"#,
            r#"<w:basedOn w:val="Line"/><w:rPr><w:u w:val="none"/></w:rPr></w:style>"#,
            r#"</w:styles>"#
        ),
        support::W_NS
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
    composed.document.pages[0].lines[0].runs[0].underline
}

#[test]
fn a_style_underlines_its_run() {
    assert!(underlined(r#"<w:rStyle w:val="Line"/>"#));
}

#[test]
fn the_run_switches_the_style_off() {
    assert!(!underlined(
        r#"<w:rStyle w:val="Line"/><w:u w:val="none"/>"#
    ));
}

#[test]
fn a_derived_style_switches_its_base_off() {
    assert!(!underlined(r#"<w:rStyle w:val="Plain"/>"#));
}

#[test]
fn a_run_underlines_over_a_style_that_does_not() {
    assert!(underlined(
        r#"<w:rStyle w:val="Plain"/><w:u w:val="single"/>"#
    ));
}

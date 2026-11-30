// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3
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

//! L1 end-to-end tests of the emergency run defaults (campaign
//! DOCX-NEW, causa 1 "DOCDEFAULTS-COMPOSE", law L-DEF): when the
//! resolved run carries no font size the engine composes at 10 pt;
//! when it carries no font family the engine falls back to the theme
//! minor latin. Before the law both cases were `EngineError::Incoherent`
//! refusals ("a resolved run carries no font family/size (docDefaults,
//! R-01)") and eleven real documents of the corpus did not convert.
//!
//! Black-box evidence of the passo 0 (TMP/docx-new/passo0-docdefaults.txt,
//! passo0-sizes.txt): nine documents carry docDefaults with rFonts but
//! no `w:sz` - the LibreOffice goldens render their body at 10.0 pt
//! (the dominant `Tf` size of five measured goldens, e.g. 810 of 868
//! operators on L2-25); two documents carry `w:sz` but no rFonts - the
//! goldens render the theme minor latin (L4-135: Calibri, the theme's
//! minor font).
//!
//! The probe face advances 0.5 em per letter (5.5 pt at 11 pt), so the
//! first glyph's advance pins both the resolved family and the size.

mod support;

use engine::{Engine, EngineOptions};
use support::{docx_bytes, font_config, write_probe_font, DocxSpec, TempDir};

/// docDefaults with the probe family but NO size (the nine-document
/// shape).
fn styles_no_size() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:rFonts w:ascii="Probe" w:hAnsi="Probe"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// docDefaults with a size but NO family (the two-document shape).
fn styles_no_family() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:styles xmlns:w="{}">"#,
            r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/>"#,
            r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
            r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
            r#"<w:name w:val="Normal"/></w:style>"#,
            r#"</w:styles>"#,
        ),
        support::W_NS
    )
}

/// A theme whose minor latin is the probe family (the L4-135 shape:
/// the family comes from the theme when docDefaults has none).
fn theme_minor_probe() -> String {
    concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" name="Probe">"#,
        r#"<a:themeElements><a:fontScheme name="Probe">"#,
        r#"<a:majorFont><a:latin typeface="Probe"/></a:majorFont>"#,
        r#"<a:minorFont><a:latin typeface="Probe"/></a:minorFont>"#,
        r#"</a:fontScheme></a:themeElements></a:theme>"#,
    )
    .to_string()
}

/// A paragraph of one bare run: no direct rPr, everything comes from
/// the cascade.
fn bare_paragraph(text: &str) -> String {
    format!(r#"<w:p><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}

/// Composes `spec` and returns (size_pt, first advance) of the first
/// run of the first line.
fn first_run(dir: &TempDir, spec: &DocxSpec) -> (f64, f64) {
    let docx = dir.write("input.docx", &docx_bytes(spec));
    let options = EngineOptions {
        fonts: font_config(dir),
    };
    let engine = Engine::new(&options).expect("the hermetic engine builds");
    let composed = engine.compose(&docx).expect("the fixture composes");
    let page = &composed.document.pages[0];
    let run = &page.lines[0].runs[0];
    (run.size_pt, run.glyphs[0].advance_pt)
}

#[test]
fn missing_size_composes_at_ten_pt() {
    let dir = TempDir::new("ldef-no-size");
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&bare_paragraph("AB"))
        .with_styles(&styles_no_size());
    let (size_pt, advance) = first_run(&dir, &spec);
    // The L-DEF size law: 10 pt (the LO-measured default), probe
    // letters advance half an em.
    assert!((size_pt - 10.0).abs() < 1e-9, "size {size_pt} != 10");
    assert!((advance - 5.0).abs() < 1e-9, "advance {advance} != 5.0");
}

#[test]
fn missing_family_falls_back_to_theme_minor() {
    let dir = TempDir::new("ldef-no-family");
    write_probe_font(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&bare_paragraph("AB"))
        .with_styles(&styles_no_family())
        .with_theme(&theme_minor_probe());
    let (size_pt, advance) = first_run(&dir, &spec);
    // The size still comes from docDefaults (11 pt); the family is
    // the theme minor latin (the probe face: 5.5 pt letters).
    assert!((size_pt - 11.0).abs() < 1e-9, "size {size_pt} != 11");
    assert!((advance - 5.5).abs() < 1e-9, "advance {advance} != 5.5");
}

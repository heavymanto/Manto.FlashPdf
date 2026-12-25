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
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf, write_probe_font};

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

/// The family index and the size of a bare run under `defaults`, next to a
/// run in Calibri and one in Times New Roman, both real faces here.
fn defaults(defaults: &str) -> (&'static str, f64) {
    bare_run(Some(defaults))
}

/// The same; `None` leaves the styles part out.
fn bare_run(defaults: Option<&str>) -> (&'static str, f64) {
    let dir = TempDir::new("ldef-absent");
    write_probe_font(&dir);
    for (file, family) in [("c.ttf", "Calibri"), ("t.ttf", "Times New Roman")] {
        dir.write(
            file,
            &ttf(&FaceSpec {
                family: family.to_string(),
                ..FaceSpec::probe()
            }),
        );
    }
    let styles = defaults.map(|defaults| {
        format!(
            concat!(
                r#"<w:styles xmlns:w="{}">{}<w:style w:type="paragraph" w:default="1""#,
                r#" w:styleId="Normal"><w:name w:val="Normal"/></w:style></w:styles>"#
            ),
            support::W_NS,
            defaults
        )
    });
    let named = |family: &str| {
        format!(
            r#"<w:p><w:r><w:rPr><w:rFonts w:ascii="{family}"/></w:rPr><w:t>A</w:t></w:r></w:p>"#
        )
    };
    let body = bare_paragraph("A") + &named("Calibri") + &named("Times New Roman");
    let spec = DocxSpec {
        styles_xml: styles,
        ..DocxSpec::a4(&[])
    }
    .with_extra_body(&body)
    .with_theme(&theme_minor_probe());
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let composed = Engine::new(&EngineOptions {
        fonts: font_config(&dir),
    })
    .expect("the hermetic engine builds")
    .compose(&docx)
    .expect("the fixture composes");
    let lines = &composed.document.pages[0].lines;
    let (bare, calibri, times) = (&lines[0].runs[0], &lines[1].runs[0], &lines[2].runs[0]);
    let family = match bare.font {
        font if font == calibri.font => "Calibri",
        font if font == times.font => "Times New Roman",
        _ => "other",
    };
    (family, bare.size_pt)
}

#[test]
fn a_document_without_run_defaults_starts_from_calibri_eleven() {
    // L-NODEFAULTS (R-04): no `w:rPrDefault` at all is not an empty one,
    // and the theme names neither. Probes `sonda153.py`, `sonda154.py`.
    for absent in [
        "",
        "<w:docDefaults/>",
        "<w:docDefaults><w:pPrDefault/></w:docDefaults>",
    ] {
        assert_eq!(defaults(absent), ("Calibri", 11.0), "{absent}");
    }
    for empty in ["<w:rPrDefault/>", "<w:rPrDefault><w:rPr/></w:rPrDefault>"] {
        let declared = format!("<w:docDefaults>{empty}</w:docDefaults>");
        assert_eq!(defaults(&declared), ("Times New Roman", 10.0), "{empty}");
    }
}

#[test]
fn a_document_without_a_styles_part_starts_from_calibri_eleven() {
    // L-NODEFAULTS (R-04). Probe `nostile.py`.
    assert_eq!(bare_run(None), ("Calibri", 11.0));
}

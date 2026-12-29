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
// You should have received a copy of the GNU
// Affero General Public License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! G3 L-FONTTABLE taglia (b) end to end (12 Dec 2026, verbale
//! `TMP\g3\wt-fonttable\verbale.md` §6): the document font context
//! the engine builds before the composition - the fontTable voices,
//! the theme-reached families and the style-chain inheritance - and
//! the store's structural law consulting it. The context lives on
//! the composition thread (the L-BIGSTACK dedicated thread) for the
//! whole compose, so the engine's `store.select` calls inside
//! `compose.rs` see it without any signature change (the in-flight
//! HF-FOOTER-IMG delivery owns that file).
//!
//! RED stage: runtime - the engine sets no context today, so every
//! missing family of the fixtures falls to LastResort (the Probe
//! face) and the assertions fail for the intended reason.

mod support;

use engine::{Engine, EngineOptions};
use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const W_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// One regular probe face of `family` (the engine support's FaceSpec
/// has no `new` - the probe shape with the family swapped).
fn family_face(family: &str) -> Vec<u8> {
    ttf(&FaceSpec {
        family: family.to_string(),
        ..FaceSpec::probe()
    })
}

/// The render font names of the composed document, in first-use
/// order.
fn font_names(composed: &engine::Composed) -> Vec<&str> {
    composed
        .document
        .fonts
        .iter()
        .map(|font| font.name.as_str())
        .collect()
}

/// One paragraph asking for the family (the run carries the rFonts).
fn family_paragraph(family: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="{family}" w:hAnsi="{family}"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">testo</w:t></w:r></w:p>"#,
        ),
        family = family,
    )
}
/// A plain paragraph without rFonts (the theme/docDefaults path).
fn plain_paragraph() -> &'static str {
    r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr><w:r><w:rPr><w:sz w:val="22"/></w:rPr><w:t xml:space="preserve">testo</w:t></w:r></w:p>"#
}

/// The fixture park: the probe face (today's LastResort would read
/// it) plus the class-map families the laws address.
fn park(dir: &TempDir) {
    dir.write("a-probe.ttf", &ttf(&FaceSpec::probe()));
    for (n, family) in [
        "Liberation Sans",
        "Liberation Serif",
        "Bodoni MT Black",
        "Lucida Sans",
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!("b-{:03}.ttf", n + 2);
        dir.write(&name, &family_face(family));
    }
}

fn compose(dir: &TempDir, spec: DocxSpec) -> engine::Composed {
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

fn font_table(entries: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            r#"<w:fonts xmlns:w="{}">{}</w:fonts>"#,
        ),
        W_NS, entries,
    )
}

fn voice_entry(name: &str, family: &str) -> String {
    format!(r#"<w:font w:name="{name}"><w:family w:val="{family}"/></w:font>"#)
}

/// The plain swiss class: a missing family with a swiss voice
/// renders from Liberation Sans, not the LastResort probe.
#[test]
fn missing_family_with_swiss_voice_renders_the_class_family() {
    let dir = TempDir::new("ftctx-swiss");
    park(&dir);
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&family_paragraph("Zzz Sans"))
        .with_font_table(&font_table(&voice_entry("Zzz Sans", "swiss")));
    let composed = compose(&dir, spec);
    let names = font_names(&composed);
    assert!(
        names.iter().any(|name| name.contains("LiberationSans")),
        "the swiss voice reads Liberation Sans, got {names:?}"
    );
    assert!(
        !names.iter().any(|name| name.contains("Probe")),
        "the LastResort probe face is not used, got {names:?}"
    );
}

/// The auto voice inherits the chain: the run asks for the missing
/// family inside a Normal paragraph whose style chain declares a
/// literal swiss-voiced family (the L4-091 NTA shape).
#[test]
fn the_auto_voice_inherits_the_chain_through_the_engine() {
    let dir = TempDir::new("ftctx-chain");
    park(&dir);
    let styles = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:rPrDefault><w:rPr/></w:rPrDefault></w:docDefaults>"#,
        r#"<w:style w:type="paragraph" w:default="1" w:styleId="Normal">"#,
        r#"<w:name w:val="Normal"/><w:rPr><w:rFonts w:ascii="Lucida Sans"/></w:rPr></w:style>"#,
        r#"</w:styles>"#,
    );
    let paragraph = concat!(
        r#"<w:p><w:pPr><w:pStyle w:val="Normal"/>"#,
        r#"<w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
        r#"<w:r><w:rPr><w:rFonts w:ascii="Zzz Nta"/>"#,
        r#"<w:sz w:val="22"/></w:rPr><w:t>testo</w:t></w:r></w:p>"#,
    )
    .to_string();
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&paragraph)
        .with_styles(styles)
        .with_font_table(&font_table(&format!(
            "{}{}",
            voice_entry("Zzz Nta", "auto"),
            voice_entry("Lucida Sans", "swiss"),
        )));
    let composed = compose(&dir, spec);
    let names = font_names(&composed);
    assert!(
        names.iter().any(|name| name.contains("LiberationSans")),
        "the auto voice inherits the swiss chain (Lucida Sans), got {names:?}"
    );
}

/// The theme path bypasses to the serif default: docDefaults carries
/// `asciiTheme=minorHAnsi`, the theme minor is a MISSING family with
/// a swiss voice - the body renders Liberation Serif (the ft_theme
/// probe / the papers' ADV1-B shape).
#[test]
fn the_theme_path_keeps_the_serif_default() {
    let dir = TempDir::new("ftctx-theme");
    park(&dir);
    let styles = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
        r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
        r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
        r#"</w:styles>"#,
    );
    let theme = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
        r#"<a:themeElements><a:fontScheme name="T">"#,
        r#"<a:majorFont><a:latin typeface="Probe"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>"#,
        r#"<a:minorFont><a:latin typeface="Zzz Missing"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont>"#,
        r#"</a:fontScheme></a:themeElements></a:theme>"#,
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(plain_paragraph())
        .with_styles(styles)
        .with_theme(theme)
        .with_font_table(&font_table(&voice_entry("Zzz Missing", "swiss")));
    let composed = compose(&dir, spec);
    let names = font_names(&composed);
    assert!(
        names.iter().any(|name| name.contains("LiberationSerif")),
        "the theme path reads the serif default whatever the voice, got {names:?}"
    );
    assert!(
        !names.iter().any(|name| name.contains("LiberationSans")),
        "the swiss voice does not apply on the theme path, got {names:?}"
    );
}

/// The direct Aptos request reads the class: the theme minor is an
/// installed family (not Aptos), the run carries a literal
/// `w:ascii="Aptos"` with a swiss voice - Liberation Sans (the
/// L5-189/L5-201 golden), not the theme-only flat row.
#[test]
fn the_direct_aptos_request_reads_the_class() {
    let dir = TempDir::new("ftctx-aptos");
    park(&dir);
    let styles = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
        r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
        r#"</w:rPr></w:rPrDefault></w:docDefaults>"#,
        r#"</w:styles>"#,
    );
    let theme = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
        r#"<a:themeElements><a:fontScheme name="T">"#,
        r#"<a:majorFont><a:latin typeface="Probe"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>"#,
        r#"<a:minorFont><a:latin typeface="Probe"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont>"#,
        r#"</a:fontScheme></a:themeElements></a:theme>"#,
    );
    let spec = DocxSpec::a4(&[])
        .with_extra_body(&family_paragraph("Aptos"))
        .with_styles(styles)
        .with_theme(theme)
        .with_font_table(&font_table(&voice_entry("Aptos", "swiss")));
    let composed = compose(&dir, spec);
    let names = font_names(&composed);
    assert!(
        names.iter().any(|name| name.contains("LiberationSans")),
        "the direct Aptos request reads the swiss class (L5-189/L5-201), got {names:?}"
    );
    assert!(
        !names.iter().any(|name| name.contains("LiberationSerif")),
        "the theme-only ADV1-B row stays off on the direct path, got {names:?}"
    );
}

/// L-NAMEDFONT (R-10, `sonda549.py`): in one document the theme reads the
/// serif default and a run that names the family reads its class.
#[test]
fn a_named_family_reads_its_class_beside_the_theme() {
    let styles = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">"#,
        r#"<w:docDefaults><w:rPrDefault><w:rPr>"#,
        r#"<w:rFonts w:asciiTheme="minorHAnsi" w:hAnsiTheme="minorHAnsi"/>"#,
        r#"</w:rPr></w:rPrDefault></w:docDefaults></w:styles>"#,
    );
    let theme = concat!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
        r#"<a:theme xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main">"#,
        r#"<a:themeElements><a:fontScheme name="T">"#,
        r#"<a:majorFont><a:latin typeface="Aptos Display"/><a:ea typeface=""/><a:cs typeface=""/></a:majorFont>"#,
        r#"<a:minorFont><a:latin typeface="Aptos"/><a:ea typeface=""/><a:cs typeface=""/></a:minorFont>"#,
        r#"</a:fontScheme></a:themeElements></a:theme>"#,
    );
    let names = |installed: bool| {
        let dir = TempDir::new("ftctx-named");
        park(&dir);
        if installed {
            dir.write("c-aptos.ttf", &family_face("Aptos"));
        }
        let body = plain_paragraph().to_string() + &family_paragraph("Aptos");
        let spec = DocxSpec::a4(&[])
            .with_extra_body(&body)
            .with_styles(styles)
            .with_theme(theme)
            .with_font_table(&font_table(&voice_entry("Aptos", "swiss")));
        let composed = compose(&dir, spec);
        font_names(&composed)
            .iter()
            .map(|name| name.split('-').next().unwrap_or_default().to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(names(false), ["LiberationSerif", "LiberationSans"]);
    assert_eq!(names(true), ["Aptos"]);
}

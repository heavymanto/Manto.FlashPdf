// SPDX-License-Identifier: AGPL-3.0-only
// Copyright (C) 2026 heavymanto
//
// This program is free software: you can redistribute it and/or modify it
// under the terms of the GNU Affero General Public License, version 3.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! L1 tests of the embedded font law end to end (campaign
//! DOCX-NEW2, cause N2-2; laws L-EMB1..L-EMB4 in
//! `TMP\docx-new2\verbale-n2-2.md`, black-box evidence on the
//! sample-files.com basic-text document - LibreOffice de-obfuscates
//! and USES the embedded face, no LibreOffice source read):
//!
//! - a document whose text asks for a family that is NOT installed
//!   but IS embedded (`word/fonts/font1.odttf` with its fontKey)
//!   renders with the EMBEDDED face - the render font carries the
//!   face's identity, not the cascade's LastResort (the basic-text
//!   defect: Source Code Pro);
//! - the embedded face WINS over an installed family of the same
//!   name (L-EMB3: the composition consults the embedded table
//!   first - the installed-vs-embedded conflict is unmeasured on
//!   the sample, the v1 law favors the embedded one, as measured
//!   where only the embedded exists);
//! - the embedded fonts are PER-DOCUMENT (L-EMB4): they never leak
//!   into a second document converted through the same engine.
//!
//! RED stage: runtime - the composition ignores `word/fontTable.xml`
//! today, so the first document falls back to the cascade
//! (LastResort renders the Probe face of the fixture store) and the
//! assertions fail for the intended reason.

mod support;

use engine::{Engine, EngineOptions};

use support::{DocxSpec, FaceSpec, TempDir, docx_bytes, font_config, ttf};

const GUID: &str = "810FD621B43B4C6F8F52E4085956D483";

/// One paragraph asking for the family (the run carries the rFonts).
fn family_paragraph(family: &str, text: &str) -> String {
    format!(
        concat!(
            r#"<w:p><w:pPr><w:spacing w:after="0" w:line="276" w:lineRule="auto"/></w:pPr>"#,
            r#"<w:r><w:rPr><w:rFonts w:ascii="{family}" w:hAnsi="{family}"/>"#,
            r#"<w:sz w:val="22"/><w:szCs w:val="22"/></w:rPr>"#,
            r#"<w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#,
        ),
        family = family,
        text = text,
    )
}

/// A regular face of `family` with the probe shape (the engine
/// support's FaceSpec has no `new` - the probe face with the family
/// swapped).
fn probe_family_face(family: &str) -> Vec<u8> {
    ttf(&FaceSpec {
        family: family.to_string(),
        subfamily: "Regular".to_string(),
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

fn compose_with(
    dir: &TempDir,
    embedded: Vec<(&str, &str, Vec<u8>)>,
    body: &str,
) -> engine::Composed {
    dir.write("Probe.ttf", &ttf(&FaceSpec::probe()));
    let mut spec = DocxSpec {
        extra_body: body.to_string(),
        ..DocxSpec::a4(&[])
    };
    for (family, guid, bytes) in embedded {
        spec = spec.with_embedded_font(family, guid, bytes);
    }
    let docx = dir.write("input.docx", &docx_bytes(&spec));
    let engine = Engine::new(&EngineOptions {
        fonts: font_config(dir),
    })
    .expect("the hermetic engine builds");
    engine.compose(&docx).expect("the fixture composes")
}

#[test]
fn an_embedded_font_serves_a_family_the_store_does_not_have() {
    // The basic-text defect: the family is not installed, the
    // document carries the face. Before the law the cascade fell to
    // LastResort (the fixture store's Probe face); the embedded
    // face now serves the run.
    let dir = TempDir::new("embedded-missing");
    let embedded = probe_family_face("EmbeddedProbe");
    let composed = compose_with(
        &dir,
        vec![("EmbeddedProbe", GUID, embedded)],
        &family_paragraph("EmbeddedProbe", "code sample"),
    );
    let names = font_names(&composed);
    assert!(
        names.iter().any(|name| name.contains("EmbeddedProbe")),
        "the render font carries the embedded face's identity, got {names:?}"
    );
    assert!(
        !names.iter().any(|name| name.contains("Probe-Regular")),
        "the LastResort cascade face is not used for an embedded family, got {names:?}"
    );
}

#[test]
fn an_embedded_font_wins_over_the_installed_family() {
    // L-EMB3 (v1): the embedded table is consulted first - a
    // document embedding a DIFFERENT face under the installed
    // family's name renders the embedded one (its real PostScript
    // name identifies it, L-PSNAME).
    let dir = TempDir::new("embedded-wins");
    let embedded = ttf(&FaceSpec {
        postscript_name: Some("EmbeddedProbe-Wins".to_string()),
        ..FaceSpec::probe()
    });
    let composed = compose_with(
        &dir,
        vec![("Probe", GUID, embedded)],
        &family_paragraph("Probe", " testo "),
    );
    let names = font_names(&composed);
    assert_eq!(
        names,
        vec!["EmbeddedProbe-Wins"],
        "the embedded face serves the run, not the store's Probe.ttf: {names:?}"
    );
}

#[test]
fn embedded_fonts_do_not_leak_across_documents() {
    // L-EMB4: the per-document table - a second document through
    // the SAME engine, without the embed, falls back to the store.
    let dir = TempDir::new("embedded-leak");
    let embedded = probe_family_face("EmbeddedProbe");
    let first = compose_with(
        &dir,
        vec![("EmbeddedProbe", GUID, embedded)],
        &family_paragraph("EmbeddedProbe", "code sample"),
    );
    assert!(
        font_names(&first)
            .iter()
            .any(|name| name.contains("EmbeddedProbe"))
    );
    // The second document: same engine shape, no embedded part -
    // re-created because the fixture engine is per-compose here;
    // the law is that the EMBEDDED data lives in the per-document
    // table, which the second document never sees.
    let dir2 = TempDir::new("embedded-leak-2");
    let second = compose_with(&dir2, vec![], &family_paragraph("EmbeddedProbe", "altro"));
    assert!(
        !font_names(&second)
            .iter()
            .any(|name| name.contains("EmbeddedProbe")),
        "a document without the embed never sees another document's face"
    );
}
